use super::*;
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::{LayoutDomMut, LocalName, Namespace, QualName};

const FONT: &str = "white-space:pre-wrap;font:16px/20px monospace;";
const FIELD: &str = "width:120px;height:100px;overflow:auto;";

struct Field {
    node: NodeId,
    text: NodeId,
    value: String,
    lines: Lines,
}

struct Page {
    dom: ScriptedDom,
    layout: OwnedLayout,
    spacer: NodeId,
    fields: Vec<Field>,
    serial: u64,
}

fn name(name: &str) -> QualName {
    QualName::new(None, Namespace::from(""), LocalName::from(name))
}

fn value() -> String {
    let mut value = "one two three four five six seven\n\u{5d0}\u{5d1}\u{5d2} abc\n\n\
        e\u{301}\u{1f469}\u{200d}\u{1f4bb}x\n"
        .to_owned();
    for line in 0..30 {
        value.push_str(&format!("line {line} and words that wrap\n"));
    }
    value
}

impl Page {
    fn new(values: &[&str], style: &str) -> Self {
        let mut dom = ScriptedDom::new();
        let root = dom.create_element(name("div"));
        dom.append_child(dom.document(), root);
        let mut child = |style: &str| {
            let node = dom.create_element(name("div"));
            dom.set_attribute(node, name("style"), style);
            dom.append_child(root, node);
            node
        };
        let spacer = child("height:10px");
        let nodes: Vec<_> = values
            .iter()
            .map(|_| child(&format!("{FONT}{style}")))
            .collect();
        let fields = nodes.into_iter().zip(values).map(|(node, value)| {
            let text = dom.create_text(value);
            dom.append_child(node, text);
            Field {
                node,
                text,
                value: (*value).to_owned(),
                lines: Lines::default(),
            }
        });
        let fields = fields.collect();
        dom.drain_mutations(&mut Vec::new());
        let layout = OwnedLayout::new(&dom, &[""], 400.0, 300.0, &[], &Default::default());
        Self {
            dom,
            layout,
            spacer,
            fields,
            serial: 0,
        }
    }

    fn rebuild(&mut self) {
        let mut mutations = Vec::new();
        self.dom.drain_mutations(&mut mutations);
        self.layout
            .rebuild(&self.dom, 400.0, 300.0, &mutations, true);
    }

    fn edit(&mut self, value: String) {
        self.dom.set_text(self.fields[0].text, &value);
        self.fields[0].value = value;
        self.rebuild();
    }

    fn scroll(&mut self, y: f32) {
        let scroll = HashMap::from([(self.fields[0].node, (0.0, y))]);
        self.layout.set_element_scroll(&self.dom, scroll);
    }

    /// Returns how many parts of the first field have to be sent again.
    fn measure(&mut self) -> usize {
        for field in &mut self.fields {
            field.lines.set(&field.value, || {
                self.serial += 1;
                self.serial
            });
        }
        let mut painted: Vec<_> = self
            .fields
            .iter()
            .map(|field| {
                let seen = Seen::of(&self.dom, &self.layout, field.node).expect("on the screen");
                Painted::new(&self.dom, &self.layout, field.node, &field.value, seen)
            })
            .collect();
        let shown = painted.iter_mut().filter_map(Option::as_mut);
        Painted::find_letters(&self.layout, shown.collect());
        for (field, painted) in self.fields.iter_mut().zip(painted) {
            if let Some(painted) = painted {
                painted.measure(&mut field.lines);
            }
        }
        let parts = self.fields[0].lines.parts_mut();
        parts
            .filter_map(|(_, part)| std::mem::take(&mut part.stale).then_some(()))
            .count()
    }

    fn shapes(&mut self, field: usize) -> Vec<(usize, Vec<Shape>)> {
        let parts = self.fields[field].lines.parts_mut();
        parts
            .map(|(start, part)| (start, part.shapes.clone()))
            .filter(|(_, shapes)| !shapes.is_empty())
            .collect()
    }

    fn fresh(&mut self) -> Vec<(usize, Vec<Shape>)> {
        let kept = std::mem::take(&mut self.fields[0].lines);
        self.measure();
        let fresh = self.shapes(0);
        self.fields[0].lines = kept;
        fresh
    }

    /// Checks every letter's box against the box a selection of it paints.
    fn check(&mut self, field: usize) {
        let shapes = self.shapes(field);
        let field = &mut self.fields[field];
        let text = LaidText::of(&self.dom, field.node);
        let seen = Seen::of(&self.dom, &self.layout, field.node).unwrap();
        let close = |a: f32, b: f32| (a - b).abs() < 0.1;
        for (start, shapes) in shapes {
            let part = field.lines.parts_mut().find(|(at, _)| *at == start);
            let lengths = &part.unwrap().1.lengths;
            let mut end = start;
            for (nth, length) in lengths.iter().enumerate() {
                let bytes = end..end + usize::from(*length);
                end = bytes.end;
                let shape = shapes.iter().find(|shape| shape.chars.contains(&nth));
                let shape = shape.expect("every character is in a shape");
                let at = nth - shape.chars.start;
                let (position, width) = (shape.positions[at], shape.widths[at]);
                let boxes = self
                    .layout
                    .text_plane()
                    .text_boxes(&text, bytes.clone())
                    .unwrap();
                let Some(expected) = boxes.into_iter().reduce(union) else {
                    assert_eq!(width, 0.0, "{bytes:?}");
                    continue;
                };
                let expected = seen.local(expected);
                let left = if shape.rtl {
                    shape.rect.x + shape.rect.width - position - width
                } else {
                    shape.rect.x + position
                };
                assert!(
                    close(left, expected.x)
                        && close(width, expected.width)
                        && close(shape.rect.y, expected.y)
                        && close(shape.rect.height, expected.height),
                    "{bytes:?}: {expected:?} in {shape:?}"
                );
            }
        }
    }
}

#[test]
fn letters_lie_where_they_are_selected_up_to_a_screen_away() {
    let value = value();
    let mut page = Page::new(&[&value, "another field"], FIELD);
    page.measure();
    page.check(0);
    page.check(1);
    let shapes = page.shapes(0);
    let bottom = shapes.last().unwrap().1.last().unwrap().rect.y;
    assert!((160.0..=240.0).contains(&bottom), "{bottom}");
    let rtl: Vec<_> = shapes[1].1.iter().map(|shape| shape.rtl).collect();
    assert_eq!(rtl, [true, false], "the Hebrew word, then the rest");
    assert_eq!(page.shapes(1).len(), 1);
}

#[test]
fn a_field_that_scrolls_measures_what_comes_near_and_drops_the_rest() {
    let value = value();
    let mut page = Page::new(&[&value], FIELD);
    let all = page.fields[0].value.matches('\n').count() + 1;
    assert_eq!(page.measure(), all);
    assert_eq!(page.measure(), 0);
    let top = page.shapes(0);
    page.scroll(500.0);
    assert!((top.len()..30).contains(&page.measure()));
    page.check(0);
    let middle = page.shapes(0);
    assert_eq!(middle, page.fresh());
    assert!(middle[0].0 > top.last().unwrap().0);
    page.scroll(0.0);
    page.measure();
    assert_eq!(page.shapes(0), top);
}

type Edit = (fn(&str) -> String, std::ops::RangeInclusive<usize>);

#[test]
fn an_edit_sends_again_only_what_it_moved() {
    let value = value();
    let mut page = Page::new(&[&value], FIELD);
    page.measure();
    let edits: [Edit; 4] = [
        (|value| value.replacen("abc", "abd", 1), 1..=1),
        (|value| value.replacen("abd", "ab", 1), 1..=1),
        (|value| value.replacen("\n\n", "\n\n\n", 1), 3..=12),
        (|value| format!("\u{5d3}{value}"), 1..=12),
    ];
    for (nth, (edit, sent)) in edits.into_iter().enumerate() {
        page.edit(edit(&page.fields[0].value));
        let count = page.measure();
        assert!(sent.contains(&count), "edit {nth} sent {count}");
        page.check(0);
        assert_eq!(page.shapes(0), page.fresh());
    }
}

#[test]
fn text_that_moves_with_its_field_stays_as_it_was() {
    let mut page = Page::new(&["one two\n\nthree"], "width:300px;");
    page.measure();
    for height in ["33.3px", "7.77px", "100.1px"] {
        let style = format!("height:{height}");
        page.dom.set_attribute(page.spacer, name("style"), &style);
        page.rebuild();
        assert_eq!(page.measure(), 0, "{height}");
    }
}

#[test]
fn a_blank_line_stands_where_a_caret_does() {
    for value in ["", "\n", "\n\nab\n\n\ncd\n\n", "ab\n", "\n\n\n"] {
        for style in [
            "width:300px;padding:7px;",
            "width:300px;padding:2px;direction:rtl;",
        ] {
            let mut page = Page::new(&[value], style);
            page.measure();
            let shapes = page.shapes(0);
            assert_eq!(shapes.len(), value.matches('\n').count() + 1, "{value:?}");
            let node = page.fields[0].node;
            let text = LaidText::of(&page.dom, node);
            let seen = Seen::of(&page.dom, &page.layout, node).unwrap();
            for (start, shapes) in shapes {
                if value[start..].starts_with(|c: char| c.is_alphabetic()) {
                    continue;
                }
                let caret = page
                    .layout
                    .text_plane()
                    .caret_box(node, &text, start, false)
                    .unwrap();
                let caret = seen.local(caret);
                let [Shape { rect, rtl, .. }] = shapes[..] else {
                    panic!("one shape for {start} in {value:?}");
                };
                let place = |rect: TextRect| (rect.x, rect.y, rect.height);
                assert_eq!(place(rect), place(caret), "{start} in {value:?}");
                assert_eq!(rtl, style.contains("rtl"));
            }
        }
    }
}

#[test]
fn text_shown_another_way_has_no_places() {
    let mut page = Page::new(&["ab cd"], "width:300px;text-transform:uppercase");
    page.measure();
    assert!(page.shapes(0).is_empty());
}
