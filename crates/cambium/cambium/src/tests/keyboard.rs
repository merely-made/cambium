use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, NodeKind};

use crate::{
    DomHandle, El, FocusExit, GenetAppRunner, GenetCtx, GenetElement, Key, KeyEvent, Modifiers,
    NamedKey, OnClick, OnKey, PointerClick, View, el, focusable, on_click, on_key,
};

struct Editor {
    text: String,
}

struct Clicks {
    count: u32,
}

fn edit(s: &mut Editor, ev: KeyEvent) {
    match ev.key {
        Key::Character(c) => s.text.push_str(&c),
        Key::Named(NamedKey::Backspace) => {
            s.text.pop();
        },
        Key::Named(_) | Key::Composition(_) => {},
    }
}

fn find_element_by_name(dom: &ScriptedDom, node: NodeId, name: &str) -> Option<NodeId> {
    if dom.kind(node) == NodeKind::Element
        && dom
            .element_name(node)
            .is_some_and(|q| AsRef::<str>::as_ref(&q.local) == name)
    {
        return Some(node);
    }
    dom.dom_children(node)
        .find_map(|c| find_element_by_name(dom, c, name))
}

fn ch(s: &str) -> KeyEvent {
    KeyEvent::new(Key::Character(s.to_string()))
}

fn named(k: NamedKey) -> KeyEvent {
    KeyEvent::new(Key::Named(k))
}

fn tab(shift: bool) -> KeyEvent {
    KeyEvent::with_mods(
        Key::Named(NamedKey::Tab),
        Modifiers {
            shift,
            ..Default::default()
        },
    )
}

#[test]
fn passive_ancestor_key_listener_is_not_a_tab_stop() {
    #[derive(Default)]
    struct State {
        dismissed: bool,
    }

    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |_: &State| {
            on_key(
                el::<_, State, ()>(
                    "section",
                    focusable(on_click(
                        el::<_, State, ()>("button", "inside"),
                        |_state: &mut State, _| {},
                    )),
                ),
                |state: &mut State, event: KeyEvent| {
                    if matches!(event.key, Key::Named(NamedKey::Escape)) {
                        state.dismissed = true;
                    }
                },
            )
            .focusable(false)
        },
        State::default(),
    );
    let root = runner.root();
    let button = find_element_by_name(&dom.borrow(), root, "button").expect("button");

    runner.dispatch_key(tab(false));
    assert_eq!(
        runner.focus(),
        Some(button),
        "the ancestor is skipped by Tab"
    );
    runner.dispatch_key(named(NamedKey::Escape));
    assert!(runner.state().dismissed, "Escape bubbled to the ancestor");
}

type FocusView = El<
    (
        OnKey<El<&'static str, Editor, ()>, Editor, (), fn(&mut Editor, KeyEvent)>,
        El<&'static str, Editor, ()>,
    ),
    Editor,
    (),
>;

fn focus_view(_s: &Editor) -> FocusView {
    let handler: fn(&mut Editor, KeyEvent) = edit;
    el::<_, Editor, ()>(
        "div",
        (
            on_key(el::<_, Editor, ()>("input", ""), handler),
            el::<_, Editor, ()>("span", "x"),
        ),
    )
}

#[test]
fn typed_keys_reach_focused_element() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        focus_view,
        Editor {
            text: String::new(),
        },
    );
    let root = runner.root();

    let input = {
        let d = dom.borrow();
        find_element_by_name(&d, root, "input").expect("an <input> must exist")
    };

    runner.set_focus(Some(input));
    assert_eq!(runner.focus(), Some(input));

    runner.dispatch_key(ch("h"));
    runner.dispatch_key(ch("i"));
    assert_eq!(
        runner.state().text,
        "hi",
        "typed chars append to the buffer"
    );

    runner.dispatch_key(named(NamedKey::Backspace));
    assert_eq!(runner.state().text, "h", "Backspace deletes the last char");
}

#[test]
fn no_focus_is_a_noop() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        focus_view,
        Editor {
            text: String::new(),
        },
    );

    assert_eq!(runner.focus(), None, "nothing focused initially");
    let out = runner.dispatch_key(ch("h"));
    assert!(out.is_empty(), "no focus → empty action vec");
    assert_eq!(runner.state().text, "", "no focus → state unchanged");

    runner.set_focus(None);
    let out = runner.dispatch_key(ch("z"));
    assert!(out.is_empty());
    assert_eq!(runner.state().text, "");
}

type ClickFocusView =
    OnKey<El<El<&'static str, Editor, ()>, Editor, ()>, Editor, (), fn(&mut Editor, KeyEvent)>;

fn click_focus_view(_s: &Editor) -> ClickFocusView {
    let handler: fn(&mut Editor, KeyEvent) = edit;
    on_key(
        el::<_, Editor, ()>("div", el::<_, Editor, ()>("label", "L")),
        handler,
    )
}

#[test]
fn click_sets_and_clears_focus() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        click_focus_view,
        Editor {
            text: String::new(),
        },
    );
    let div = runner.root();

    let label = {
        let d = dom.borrow();
        find_element_by_name(&d, div, "label").expect("a <label>")
    };

    assert_eq!(runner.focus(), None);

    runner.dispatch_click(label, PointerClick::at((0.0, 0.0)));
    assert_eq!(
        runner.focus(),
        Some(div),
        "clicking inside the focusable div focuses the div"
    );

    runner.dispatch_key(ch("a"));
    assert_eq!(runner.state().text, "a", "key routes to the focused div");

    let doc = dom.borrow().document();
    runner.dispatch_click(doc, PointerClick::at((0.0, 0.0)));
    assert_eq!(
        runner.focus(),
        None,
        "clicking outside any focusable element clears focus"
    );
}

type BubbleKeyView = OnKey<
    El<
        OnClick<El<&'static str, Editor, ()>, Editor, (), fn(&mut Editor, PointerClick)>,
        Editor,
        (),
    >,
    Editor,
    (),
    fn(&mut Editor, KeyEvent),
>;

fn bubble_key_view(_s: &Editor) -> BubbleKeyView {
    let key_handler: fn(&mut Editor, KeyEvent) = edit;
    let click_noop: fn(&mut Editor, PointerClick) = |_s, _ev| {};
    on_key(
        el::<_, Editor, ()>(
            "div",
            on_click(el::<_, Editor, ()>("button", "+"), click_noop),
        ),
        key_handler,
    )
}

#[test]
fn key_bubbles_from_focused_child_to_parent_handler() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        bubble_key_view,
        Editor {
            text: String::new(),
        },
    );
    let div = runner.root();

    let button = {
        let d = dom.borrow();
        find_element_by_name(&d, div, "button").expect("a <button>")
    };
    assert_ne!(
        button, div,
        "button is a descendant of the handler-bearing div"
    );

    runner.set_focus(Some(button));
    runner.dispatch_key(ch("z"));
    assert_eq!(
        runner.state().text,
        "z",
        "key on the focused child bubbles to the parent div's handler"
    );
}

fn focusable_button_view(
    _s: &Clicks,
) -> impl View<Clicks, (), GenetCtx, Element = GenetElement> + use<> {
    focusable(on_click(
        el::<_, Clicks, ()>("button", "+"),
        |s: &mut Clicks, _ev: PointerClick| s.count += 1,
    ))
}

#[test]
fn enter_and_space_activate_a_focusable_button() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner =
        GenetAppRunner::<_, _, _, ()>::new(dom.clone(), focusable_button_view, Clicks { count: 0 });
    let button = runner.root();

    assert_eq!(runner.focus(), None);
    runner.dispatch_key(tab(false));
    assert_eq!(
        runner.focus(),
        Some(button),
        "focusable() puts the plain button in the Tab order"
    );

    runner.dispatch_key(named(NamedKey::Enter));
    assert_eq!(
        runner.state().count,
        1,
        "Enter activates the focused button"
    );
    runner.dispatch_key(named(NamedKey::Space));
    assert_eq!(
        runner.state().count,
        2,
        "Space activates the focused button"
    );

    runner.dispatch_key(ch("x"));
    assert_eq!(
        runner.state().count,
        2,
        "a character key does not activate the button"
    );
}

#[test]
fn clickable_is_focusable_and_activatable() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |_s: &Clicks| {
            crate::clickable(
                el::<_, Clicks, ()>("div", "row"),
                |s: &mut Clicks, _ev: PointerClick| s.count += 1,
            )
        },
        Clicks { count: 0 },
    );
    let row = runner.root();

    runner.dispatch_key(tab(false));
    assert_eq!(
        runner.focus(),
        Some(row),
        "clickable() puts the div in the Tab order"
    );
    runner.dispatch_key(named(NamedKey::Enter));
    assert_eq!(runner.state().count, 1, "Enter activates the clickable");
    runner.dispatch_click(row, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.state().count, 2, "a pointer click activates it too");
}

#[path = "keyboard/traversal.rs"]
mod traversal;
