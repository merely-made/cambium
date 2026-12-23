//! Reads and edits a field through AccessKit's own consumer, as each platform adapter does.
use super::routing_tests::{Published, Windowless};
use super::*;
use accesskit::{ScrollHint, TextSelection};
use accesskit_consumer::{
    NodeRef, TextPosition as Position, TextRange as Range, Tree, TreeChangeHandler as ChangeHandler,
};
use cambium::{AnyView, GenetCtx, GenetElement, TextCommand, TextInput};
use cambium_rootstock::{
    A11yDispatch, CaretAffinity, CaretPosition, CaretSelection, FocusedTextSlot, Host, HostHooks,
    HostOptions, HostState, HostWake, Runner,
};
use genet_winit_host::A11yActionRequest;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

type Child = Box<dyn AnyView<TextInput, (), GenetCtx, GenetElement>>;
type Logic = fn(&TextInput) -> Child;

const SHEET: &str = "body, div { margin: 0; }
    [role=textbox] { position: absolute; left: 10px; top: 30px; width: 200px; height: 200px;
        padding: 0; border-width: 0; overflow: auto; white-space: pre-wrap;
        font-family: monospace; font-size: 16px; line-height: 20px; }";
const LINE: f64 = 20.0;

fn page(field: &TextInput) -> Child {
    Box::new(cambium::el("div", cambium::textarea(field)))
}

struct Unheard;

impl ChangeHandler for Unheard {
    fn node_added(&mut self, _: &NodeRef) {}
    fn node_updated(&mut self, _: &NodeRef, _: &NodeRef) {}
    fn focus_moved(&mut self, _: Option<&NodeRef>, _: Option<&NodeRef>) {}
    fn node_removed(&mut self, _: &NodeRef) {}
}

struct Reader {
    host: Host<TextInput, Logic, Child>,
    native: Rc<RefCell<Published>>,
    tree: Tree,
}

impl Reader {
    fn open(text: &str) -> Self {
        let native = Published::new();
        let mut s = HostState::new();
        let dom = Rc::new(RefCell::new(genet_scripted_dom::ScriptedDom::new()));
        s.shared.sheet = SHEET.into();
        s.runner = Some(Runner::new(dom, page as Logic, TextInput::new(text)));
        s.a11y = Some(Box::new(Windowless(native.clone())));
        let hooks = HostHooks {
            focused_text: Box::new(|runner: &Runner<TextInput, Logic, Child>| {
                let node = runner.focus()?;
                Some(FocusedTextSlot {
                    node,
                    get: Box::new(|field| field),
                    get_mut: Box::new(|field| field),
                })
            }),
            ..HostHooks::inert()
        };
        let wake = HostWake::new(s.wake_pending.clone(), Arc::new(|| {}));
        let mut host = Host::new(HostOptions::default(), None, hooks, s, wake);
        host.set_surface_size(400.0, 300.0);
        host.relayout(400.0, 300.0);
        let runner = host.s.runner.as_mut().unwrap();
        let field = runner.focusables()[0];
        runner.set_focus(Some(field));
        host.relayout(400.0, 300.0);
        host.sync_a11y();
        let mut updates = std::mem::take(&mut native.borrow_mut().updates).into_iter();
        let mut tree = Tree::new(updates.next().expect("a first tree"), true);
        updates.for_each(|update| tree.update_and_process_changes(update, &mut Unheard));
        Self { host, native, tree }
    }

    /// Publishes what changed, gives it to the reader and returns the size of each update.
    fn catch_up(&mut self) -> Vec<usize> {
        self.host.relayout(400.0, 300.0);
        self.host.sync_a11y();
        let updates = std::mem::take(&mut self.native.borrow_mut().updates);
        let sizes = updates.iter().map(|update| update.nodes.len()).collect();
        for update in updates {
            self.tree.update_and_process_changes(update, &mut Unheard);
        }
        sizes
    }

    fn field(&self) -> NodeRef<'_> {
        self.tree.state().focus().expect("the field has focus")
    }

    fn app(&self) -> &TextInput {
        self.host.s.runner.as_ref().unwrap().state()
    }

    fn edit(&mut self, command: TextCommand) -> Vec<usize> {
        let runner = self.host.s.runner.as_mut().unwrap();
        runner.update(|field| {
            field.apply(command);
        });
        self.catch_up()
    }

    fn ask(
        &mut self,
        target_node: A11yNodeId,
        action: Action,
        data: ActionData,
    ) -> Vec<A11yDispatch> {
        self.native.borrow_mut().queue.push(A11yActionRequest {
            action,
            data: Some(data),
            target_tree: accesskit::TreeId::ROOT,
            target_node,
        });
        let said = self.host.drain_a11y_actions();
        self.catch_up();
        said
    }

    fn select(&mut self, selection: TextSelection) -> Vec<A11yDispatch> {
        let field = self.native.borrow().tree().focus;
        let data = ActionData::SetTextSelection(selection);
        self.ask(field, Action::SetTextSelection, data)
    }
}

fn lines<'a>(field: &'a NodeRef<'a>) -> Vec<Range<'a>> {
    (0..)
        .map_while(|line| field.line_range_from_index(line))
        .take_while(|line| line.start().is_document_start() || !line.start().is_document_end())
        .collect()
}

/// Every stretch between one position and the next, from the start of the field to its end.
fn walk<'a>(field: &NodeRef<'a>, next: impl Fn(&Position<'a>) -> Position<'a>) -> Vec<Range<'a>> {
    let mut at = field.document_start();
    let mut stretches = Vec::new();
    while !at.is_document_end() {
        let end = next(&at);
        let mut stretch = at.to_degenerate_range();
        stretch.set_end(end);
        stretches.push(stretch);
        at = end;
    }
    stretches
}

fn texts(ranges: &[Range]) -> Vec<String> {
    ranges.iter().map(Range::text).collect()
}

fn caret(byte: usize, affinity: CaretAffinity) -> TextCommand {
    let at = CaretPosition { byte, affinity };
    TextCommand::SetSelection(CaretSelection {
        anchor: at,
        focus: at,
    })
}

const MIXED: &str = "caf\u{e9} e\u{301}x\n\u{1f469}\u{200d}\u{1f4bb} \u{4f60}\u{597d}\n\n\
    \u{5d0}\u{5d1}\u{5d2} end";

#[test]
fn text_is_read_by_character_word_and_line() {
    let reader = Reader::open(MIXED);
    let field = reader.field();
    let characters = walk(&field, Position::forward_to_character_end);
    assert_eq!(
        texts(&characters),
        [
            "c",
            "a",
            "f",
            "\u{e9}",
            " ",
            "e\u{301}",
            "x",
            "\n",
            "\u{1f469}\u{200d}\u{1f4bb}",
            " ",
            "\u{4f60}",
            "\u{597d}",
            "\n",
            "\n",
            "\u{5d0}",
            "\u{5d1}",
            "\u{5d2}",
            " ",
            "e",
            "n",
            "d",
        ]
    );
    let words = walk(&field, Position::forward_to_word_start);
    assert_eq!(
        texts(&words),
        [
            "caf\u{e9} ",
            "e\u{301}x\n",
            "\u{1f469}\u{200d}\u{1f4bb} ",
            "\u{4f60}",
            "\u{597d}\n",
            "\n",
            "\u{5d0}\u{5d1}\u{5d2} ",
            "end",
        ]
    );
    assert_eq!(
        texts(&lines(&field)),
        [
            "caf\u{e9} e\u{301}x\n",
            "\u{1f469}\u{200d}\u{1f4bb} \u{4f60}\u{597d}\n",
            "\n",
            "\u{5d0}\u{5d1}\u{5d2} end",
        ]
    );
}

#[test]
fn every_character_has_a_box_on_its_line() {
    let reader = Reader::open(MIXED);
    let field = reader.field();
    let mut line = 0;
    let mut before: Option<(usize, bool, accesskit::Rect)> = None;
    for character in walk(&field, Position::forward_to_character_end) {
        let text = character.text();
        if text == "\n" {
            line += 1;
            continue;
        }
        let boxes = character.bounding_boxes();
        let [found] = boxes[..] else {
            panic!("{text:?} has {boxes:?}");
        };
        let middle = (found.y0 + found.y1) / 2.0 - 30.0;
        assert_eq!((middle / LINE) as usize, line, "{text:?} at {found:?}");
        assert!(found.width() > 0.0, "{text:?} at {found:?}");
        let leftwards = "\u{5d0}\u{5d1}\u{5d2}".contains(&text);
        if let Some((on, went_left, last)) = before
            && (on, went_left) == (line, leftwards)
        {
            let (edge, next) = if leftwards {
                (last.x0, found.x1)
            } else {
                (last.x1, found.x0)
            };
            assert!(
                (edge - next).abs() < 0.5,
                "{text:?} at {found:?} after {last:?}"
            );
        }
        before = Some((line, leftwards, found));
    }
    assert_eq!(line, 3);
}

#[test]
fn a_wrapped_line_reads_as_the_lines_it_is_painted_on() {
    let text = "one two three four five six seven eight\nnine";
    let mut reader = Reader::open(text);
    let lines = texts(&lines(&reader.field()));
    assert!(lines.len() > 2, "{lines:?}");
    assert_eq!(lines.concat(), text);
    assert!(lines[0].ends_with(' ') && lines[0].len() < 30, "{lines:?}");
    let paragraphs = walk(&reader.field(), Position::forward_to_paragraph_start);
    assert_eq!(texts(&paragraphs).len(), 2);

    let wrap = lines[0].len();
    for (affinity, line) in [(CaretAffinity::Downstream, 1), (CaretAffinity::Upstream, 0)] {
        reader.edit(caret(wrap, affinity));
        let field = reader.field();
        let focus = field.text_selection_focus().expect("a caret");
        assert_eq!(focus.to_line_index(), line, "{affinity:?}");
        let selection = *field.data().text_selection().unwrap();
        assert_eq!(reader.select(selection), [A11yDispatch::Unchanged]);
    }
}

#[test]
fn a_selection_from_outside_moves_the_caret_and_replacing_it_is_one_undo_step() {
    let mut reader = Reader::open(MIXED);
    let words = walk(&reader.field(), Position::forward_to_word_start);
    let (emoji, last) = (words[2].to_text_selection(), words[7].to_text_selection());
    assert_eq!(reader.select(emoji), [A11yDispatch::Handled]);
    let chosen = reader.app().caret_selection();
    let start = MIXED.find('\u{1f469}').unwrap();
    assert_eq!((chosen.anchor.byte, chosen.focus.byte), (start, start + 12));
    let shown = reader.field().text_selection().expect("a selection").text();
    assert_eq!(shown, "\u{1f469}\u{200d}\u{1f4bb} ");

    assert_eq!(reader.select(last), [A11yDispatch::Handled]);
    let field = reader.native.borrow().tree().focus;
    let said = reader.ask(
        field,
        Action::ReplaceSelectedText,
        ActionData::Value("fin".into()),
    );
    assert_eq!(said, [A11yDispatch::Handled]);
    assert_eq!(
        reader.field().document_range().text(),
        MIXED.replace("end", "fin")
    );
    reader.edit(TextCommand::Undo);
    assert_eq!(reader.field().document_range().text(), MIXED);
}

#[test]
fn a_selection_in_text_that_is_gone_is_dropped() {
    let mut reader = Reader::open("one\ntwo\nthree");
    let old = lines(&reader.field())[2].to_text_selection();
    reader.edit(TextCommand::ReplaceAll("four".into()));
    let before = reader.app().caret_selection();
    assert_eq!(reader.select(old), []);
    assert_eq!(reader.app().caret_selection(), before);
}

#[test]
fn an_edit_or_a_caret_move_sends_only_what_changed() {
    let lines: Vec<_> = (0..200).map(|line| format!("line {line}")).collect();
    let mut reader = Reader::open(&lines.join("\n"));
    // An edit drops the places of text that is no longer near the screen, here the last lines.
    reader.edit(caret(0, CaretAffinity::Downstream));
    reader.edit(TextCommand::Insert("a ".into()));
    assert_eq!(reader.edit(caret(3, CaretAffinity::Downstream)), [1]);
    assert_eq!(reader.edit(TextCommand::Insert("x".into())), [2]);
    assert_eq!(reader.catch_up(), Vec::<usize>::new());
    let text = reader.app().text().to_owned();
    assert_eq!(reader.field().document_range().text(), text);
}

#[test]
fn scrolling_to_a_range_shows_its_line() {
    let text: Vec<_> = (0..60).map(|line| format!("line {line}")).collect();
    let mut reader = Reader::open(&text.join("\n"));
    let shown = |reader: &Reader, line: usize| {
        let boxes = lines(&reader.field())[line].bounding_boxes();
        boxes
            .first()
            .is_some_and(|line| line.y0 >= 29.5 && line.y1 <= 230.5)
    };
    reader.edit(caret(0, CaretAffinity::Downstream));
    assert!(shown(&reader, 0) && !shown(&reader, 40));
    for (line, hint) in [(40, ScrollHint::BottomEdge), (12, ScrollHint::TopEdge)] {
        let run = lines(&reader.field())[line].to_text_selection().anchor.node;
        let said = reader.ask(run, Action::ScrollIntoView, ActionData::ScrollHint(hint));
        assert_eq!(said, [A11yDispatch::Handled]);
        assert!(shown(&reader, line), "line {line}");
    }
    let first = lines(&reader.field())[12].bounding_boxes()[0];
    assert!(
        (first.y0 - 30.0).abs() < 4.0,
        "line 12 is at the top, at {first:?}"
    );
}

#[test]
#[ignore = "prints timings; run it with --ignored --nocapture"]
fn timings_with_long_text() {
    fn time(reader: &mut Reader, what: &str, change: impl FnOnce(&mut TextInput)) {
        let runner = reader.host.s.runner.as_mut().unwrap();
        runner.update(change);
        let start = std::time::Instant::now();
        reader.host.relayout(400.0, 300.0);
        let laid_out = start.elapsed();
        let start = std::time::Instant::now();
        reader.host.sync_a11y();
        let published = start.elapsed();
        let updates = std::mem::take(&mut reader.native.borrow_mut().updates);
        let nodes: usize = updates.iter().map(|update| update.nodes.len()).sum();
        println!("  {what}: layout {laid_out:.2?}, {nodes} nodes in {published:.2?}");
    }
    let put = |byte: usize| {
        move |field: &mut TextInput| {
            field.apply(caret(byte, CaretAffinity::Downstream));
        }
    };
    let letter = |field: &mut TextInput| {
        field.apply(TextCommand::Insert("x".into()));
    };
    for count in [10, 100, 1_000, 5_000, 10_000] {
        let text: Vec<_> = (0..count)
            .map(|n| format!("line {n} of the text"))
            .collect();
        let text = text.join("\n");
        let start = std::time::Instant::now();
        let mut reader = Reader::open(&text);
        println!(
            "{count} lines, {} bytes: opened in {:.2?}",
            text.len(),
            start.elapsed()
        );
        time(&mut reader, "caret to the start", put(0));
        time(&mut reader, "caret one on", put(1));
        time(&mut reader, "a letter", letter);
        time(&mut reader, "another", letter);
        time(&mut reader, "caret to the middle", put(text.len() / 2));
        time(&mut reader, "a letter there", letter);
    }
}
