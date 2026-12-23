use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;

use super::*;
use crate::{
    AnyView, CaretPosition, CaretSelection, DispatchOutcome, DomHandle, GenetAppRunner, Key,
    KeyEvent, NamedKey, PointerClick, TextCommand, TextInput, attr_qual, el, on_click, on_key,
    text_field, textarea,
};

type AnyV<S> = Box<dyn AnyView<S, (), GenetCtx, GenetElement>>;
type Runner<S> = GenetAppRunner<S, fn(&S) -> AnyV<S>, AnyV<S>, ()>;

fn runner<S: 'static>(view: fn(&S) -> AnyV<S>, state: S) -> Runner<S> {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    GenetAppRunner::new(dom, view, state)
}

fn attribute(dom: &DomHandle, node: NodeId, name: &str) -> Option<String> {
    let name = attr_qual(name);
    dom.borrow()
        .attribute(node, &name.ns, &name.local)
        .map(str::to_owned)
}

fn child(dom: &DomHandle, node: NodeId, index: usize) -> NodeId {
    dom.borrow().dom_children(node).nth(index).unwrap()
}

#[derive(Default)]
struct Log {
    seen: Vec<String>,
    tag: bool,
    hidden: Option<&'static str>,
}

fn operations(state: &Log) -> AnyV<Log> {
    let mut inner = el::<_, Log, ()>("div", ()).attr("class", format!("n{}", state.seen.len()));
    if let Some(name) = state.hidden {
        inner = inner.attr(name, "true");
    }
    let stepped = on_step(inner, |s: &mut Log, step: StepEvent| {
        s.seen.push(format!("{step:?}"))
    });
    let child: AnyV<Log> = if state.tag {
        Box::new(on_expand(
            on_step(el::<_, Log, ()>("section", ()), |s: &mut Log, _| {
                s.seen.push("other".into())
            }),
            |s: &mut Log, wanted: ExpandEvent| s.seen.push(format!("open {}", wanted.expanded)),
        ))
    } else {
        Box::new(stepped)
    };
    Box::new(on_context_menu(
        el::<_, Log, ()>("div", (child, el::<_, Log, ()>("p", ()))),
        |s: &mut Log, menu: ContextMenuEvent| s.seen.push(format!("menu {:?}", menu.local)),
    ))
}

#[test]
fn an_operation_reaches_only_a_node_that_takes_it() {
    let mut app = runner(operations, Log::default());
    let (dom, root) = (app.dom(), app.root());
    let node = child(&dom, root, 0);
    app.dispatch_operation(node, StepEvent::Increment);
    assert_eq!(app.outcome(), DispatchOutcome::Handled);
    app.dispatch_operation(node, StepEvent::Decrement);
    assert_eq!(app.state().seen, ["Increment", "Decrement"]);

    app.dispatch_operation(root, StepEvent::Increment);
    assert_eq!(app.outcome(), DispatchOutcome::Unhandled);
    app.dispatch_operation(node, ExpandEvent { expanded: true });
    assert_eq!(app.outcome(), DispatchOutcome::Unhandled);
    assert_eq!(app.state().seen.len(), 2);
}

#[test]
fn the_offered_operation_is_marked_through_rebuilds_and_replacement() {
    let mut app = runner(operations, Log::default());
    let (dom, root) = (app.dom(), app.root());
    let marks = |node: NodeId| {
        [
            OperationKind::Step,
            OperationKind::Expand,
            OperationKind::ContextMenu,
        ]
        .map(|kind| attribute(&dom, node, kind.attribute()).is_some())
    };
    let node = child(&dom, root, 0);
    assert_eq!(marks(root), [false, false, true]);
    assert_eq!(marks(node), [true, false, false]);
    app.dispatch_operation(node, StepEvent::Increment);
    assert_eq!(attribute(&dom, node, "class").as_deref(), Some("n1"));
    assert_eq!(marks(node), [true, false, false]);

    app.update(|state| state.tag = true);
    let replaced = child(&dom, root, 0);
    assert_ne!(replaced, node);
    assert_eq!(marks(replaced), [true, true, false]);
    assert!(!app.takes_operation(node, OperationKind::Step));
    app.dispatch_operation(replaced, ExpandEvent { expanded: true });
    app.dispatch_operation(replaced, StepEvent::Increment);
    assert_eq!(app.state().seen, ["Increment", "open true", "other"]);
}

#[test]
fn hidden_and_inert_nodes_take_no_operation() {
    for name in ["hidden", "inert", "aria-hidden"] {
        let mut app = runner(operations, Log::default());
        let node = child(&app.dom(), app.root(), 0);
        app.update(|state| state.hidden = Some(name));
        app.dispatch_operation(node, StepEvent::Increment);
        assert_eq!(app.outcome(), DispatchOutcome::Unhandled, "{name}");
        assert!(app.state().seen.is_empty(), "{name}");
    }
}

#[test]
fn a_context_menu_belongs_to_the_nearest_node_that_has_one() {
    let mut app = runner(operations, Log::default());
    let root = app.root();
    let paragraph = child(&app.dom(), root, 1);
    let owner = app.operation_target(paragraph, OperationKind::ContextMenu);
    assert_eq!(owner, Some(root));
    app.dispatch_operation(
        root,
        ContextMenuEvent {
            local: (3.0, 4.0),
            ..ContextMenuEvent::default()
        },
    );
    assert_eq!(app.state().seen, ["menu (3.0, 4.0)"]);
}

fn two_buttons(_: &Log) -> AnyV<Log> {
    let button = |name: &'static str| {
        on_click(
            el::<_, Log, ()>("button", name).attr("role", "button"),
            move |s: &mut Log, _| s.seen.push(name.into()),
        )
    };
    Box::new(el::<_, Log, ()>(
        "div",
        (
            crate::focusable(button("held")),
            button("loose"),
            el::<_, Log, ()>("p", ()),
        ),
    ))
}

#[test]
fn an_activation_keeps_focus_where_a_pointer_click_would_drop_it() {
    let mut app = runner(two_buttons, Log::default());
    let (dom, root) = (app.dom(), app.root());
    let (held, loose, plain) = (
        child(&dom, root, 0),
        child(&dom, root, 1),
        child(&dom, root, 2),
    );
    app.set_focus(Some(held));
    app.dispatch_activation(loose, PointerClick::at((0.0, 0.0)));
    assert_eq!(app.outcome(), DispatchOutcome::Handled);
    assert_eq!(app.focus(), Some(held));
    app.dispatch_activation(plain, PointerClick::at((0.0, 0.0)));
    assert_eq!(app.outcome(), DispatchOutcome::Unhandled);
    assert_eq!(app.focus(), Some(held));
    assert_eq!(app.state().seen, ["loose"]);

    app.dispatch_click(loose, PointerClick::at((0.0, 0.0)));
    assert_eq!(app.focus(), None);
}

#[test]
fn a_key_reports_the_handler_the_button_or_the_focus_move_it_reached() {
    let mut app = runner(two_buttons, Log::default());
    let held = child(&app.dom(), app.root(), 0);
    let press = |key| KeyEvent::new(Key::Named(key));
    app.dispatch_key(press(NamedKey::Enter));
    assert_eq!(
        app.outcome(),
        DispatchOutcome::Unhandled,
        "nothing is focused"
    );
    app.dispatch_key(press(NamedKey::Tab));
    assert_eq!(
        (app.focus(), app.outcome()),
        (Some(held), DispatchOutcome::Handled)
    );
    app.dispatch_key(press(NamedKey::Enter));
    assert_eq!(app.outcome(), DispatchOutcome::Handled);
    assert_eq!(app.state().seen, ["held"]);
    app.dispatch_key(press(NamedKey::F10));
    assert_eq!(app.outcome(), DispatchOutcome::Unhandled);
}

fn field(state: &TextInput) -> AnyV<TextInput> {
    Box::new(text_field(state))
}

fn selection(anchor: usize, focus: usize) -> CaretSelection {
    let at = |byte| CaretPosition {
        byte,
        ..CaretPosition::default()
    };
    CaretSelection {
        anchor: at(anchor),
        focus: at(focus),
    }
}

#[test]
fn a_carried_edit_goes_through_the_field_and_is_one_undo_step() {
    let mut app = runner(field, TextInput::new("abc"));
    let node = app.root();
    app.dispatch_edit(node, TextCommand::ReplaceAll("one\r\ntwo\n".into()));
    assert_eq!(app.outcome(), DispatchOutcome::Handled);
    assert_eq!(app.state().text(), "one two");
    assert_eq!(app.focus(), None, "an edit does not move focus");
    app.dispatch_edit(node, TextCommand::ReplaceAll("one two".into()));
    assert_eq!(app.outcome(), DispatchOutcome::Unchanged);

    app.dispatch_edit(node, TextCommand::SetSelection(selection(0, 3)));
    assert_eq!(app.outcome(), DispatchOutcome::Handled);
    assert_eq!(app.state().selected_text(), "one");
    app.dispatch_edit(node, TextCommand::SetSelection(selection(0, 3)));
    app.dispatch_edit(node, TextCommand::Insert("six".into()));
    assert_eq!(app.state().text(), "six two");
    app.update(|input| {
        assert!(input.apply(TextCommand::Undo));
        assert_eq!(input.text(), "one two");
        assert!(input.apply(TextCommand::Undo));
        assert_eq!(input.text(), "abc");
        assert!(!input.can_undo());
    });
}

#[test]
fn a_field_with_several_lines_keeps_the_line_breaks() {
    fn view(state: &TextInput) -> AnyV<TextInput> {
        Box::new(textarea(state))
    }
    let mut app = runner(view, TextInput::new(""));
    app.dispatch_edit(app.root(), TextCommand::ReplaceAll("one\ntwo".into()));
    assert_eq!(app.state().text(), "one\ntwo");
}

#[test]
fn an_edit_nothing_takes_says_so_and_never_types_a_key() {
    fn view(_: &Log) -> AnyV<Log> {
        Box::new(on_key(
            el::<_, Log, ()>("div", ()),
            |s: &mut Log, event: KeyEvent| s.seen.push(format!("{:?}", event.key)),
        ))
    }
    let mut app = runner(view, Log::default());
    app.dispatch_edit(app.root(), TextCommand::Insert("secret".into()));
    assert_eq!(app.outcome(), DispatchOutcome::Unhandled);
    assert!(!app.state().seen.iter().any(|key| key.contains("secret")));
}

#[test]
fn only_the_first_field_on_the_way_out_takes_an_edit() {
    #[derive(Default)]
    struct Pair {
        inner: TextInput,
        outer: TextInput,
    }
    fn view(state: &Pair) -> AnyV<Pair> {
        let inner = on_key(
            el::<_, Pair, ()>("div", state.inner.text().to_owned()),
            |s: &mut Pair, event: KeyEvent| {
                s.inner.apply_key(&event, crate::TextFieldMode::SingleLine);
            },
        );
        Box::new(on_key(
            el::<_, Pair, ()>("div", inner),
            |s: &mut Pair, event: KeyEvent| {
                s.outer.apply_key(&event, crate::TextFieldMode::SingleLine);
            },
        ))
    }
    let mut app = runner(view, Pair::default());
    let inner = child(&app.dom(), app.root(), 0);
    app.dispatch_edit(inner, TextCommand::Insert("x".into()));
    assert_eq!(
        (app.state().inner.text(), app.state().outer.text()),
        ("x", "")
    );
    app.dispatch_edit(app.root(), TextCommand::Insert("y".into()));
    assert_eq!(
        (app.state().inner.text(), app.state().outer.text()),
        ("x", "y")
    );
}
