use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, NodeKind};

use crate::{
    DomHandle, GenetAppRunner, GenetCtx, GenetElement, Key, KeyEvent, PointerClick, View, el,
    on_click, on_key,
};

struct Log {
    events: Vec<String>,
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

fn click_phase_view(_s: &Log) -> impl View<Log, (), GenetCtx, Element = GenetElement> + use<> {
    on_click(
        el::<_, Log, ()>(
            "div",
            on_click(el::<_, Log, ()>("button", "+"), |s: &mut Log, _ev| {
                s.events.push("bubble-child".to_string());
            }),
        ),
        |s: &mut Log, _ev| s.events.push("capture-parent".to_string()),
    )
    .capture(true)
}

#[test]
fn click_capture_parent_fires_before_bubble_child() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        click_phase_view,
        Log { events: Vec::new() },
    );
    let root = runner.root();

    let button = {
        let d = dom.borrow();
        find_element_by_name(&d, root, "button").expect("a <button>")
    };

    runner.dispatch_click(button, PointerClick::at((0.0, 0.0)));

    assert_eq!(
        runner.state().events,
        vec!["capture-parent".to_string(), "bubble-child".to_string()],
        "capture ancestor fires before the bubble target (capture → target → bubble)"
    );
}

fn stacked_click_view(_s: &Log) -> impl View<Log, (), GenetCtx, Element = GenetElement> + use<> {
    on_click(
        on_click(el::<_, Log, ()>("button", "+"), |s: &mut Log, _ev| {
            s.events.push("inner".to_string());
        }),
        |s: &mut Log, _ev| s.events.push("outer".to_string()),
    )
}

#[test]
fn stacked_click_listeners_all_fire() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        stacked_click_view,
        Log { events: Vec::new() },
    );
    let button = {
        let d = dom.borrow();
        find_element_by_name(&d, runner.root(), "button").expect("a <button>")
    };

    runner.dispatch_click(button, PointerClick::at((0.0, 0.0)));

    assert_eq!(
        runner.state().events,
        vec!["inner".to_string(), "outer".to_string()],
        "both stacked click listeners fire in registration order; neither clobbers the other",
    );
}

fn key_phase_view(_s: &Log) -> impl View<Log, (), GenetCtx, Element = GenetElement> + use<> {
    on_key(
        el::<_, Log, ()>(
            "div",
            on_key(el::<_, Log, ()>("span", "x"), |s: &mut Log, _ev| {
                s.events.push("bubble-child".to_string());
            }),
        ),
        |s: &mut Log, _ev| s.events.push("capture-parent".to_string()),
    )
    .capture(true)
}

#[test]
fn key_capture_parent_fires_before_bubble_child() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner =
        GenetAppRunner::<_, _, _, ()>::new(dom.clone(), key_phase_view, Log { events: Vec::new() });
    let root = runner.root();

    let span = {
        let d = dom.borrow();
        find_element_by_name(&d, root, "span").expect("a <span>")
    };

    runner.set_focus(Some(span));
    runner.dispatch_key(ch("a"));

    assert_eq!(
        runner.state().events,
        vec!["capture-parent".to_string(), "bubble-child".to_string()],
        "capture key ancestor fires before the bubble focused node"
    );
}

fn default_is_bubble_view(
    _s: &Log,
) -> impl View<Log, (), GenetCtx, Element = GenetElement> + use<> {
    on_click(
        el::<_, Log, ()>(
            "section",
            on_click(el::<_, Log, ()>("button", "+"), |s: &mut Log, _ev| {
                s.events.push("default-child".to_string());
            }),
        ),
        |s: &mut Log, _ev| s.events.push("capture-grandparent".to_string()),
    )
    .capture(true)
}

#[test]
fn default_on_click_only_fires_in_bubble_pass() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        default_is_bubble_view,
        Log { events: Vec::new() },
    );
    let root = runner.root();

    let button = {
        let d = dom.borrow();
        find_element_by_name(&d, root, "button").expect("a <button>")
    };

    runner.dispatch_click(button, PointerClick::at((0.0, 0.0)));

    assert_eq!(
        runner.state().events,
        vec![
            "capture-grandparent".to_string(),
            "default-child".to_string()
        ],
        "a default (no `.capture()`) listener fires only in the bubble pass, \
             after the capture ancestor"
    );
}

fn capture_only_ancestor_view(
    _s: &Log,
) -> impl View<Log, (), GenetCtx, Element = GenetElement> + use<> {
    on_click(
        el::<_, Log, ()>("div", el::<_, Log, ()>("button", "+")),
        |s: &mut Log, _ev| s.events.push("capture-ancestor".to_string()),
    )
    .capture(true)
}

#[test]
fn capture_only_ancestor_fires_on_descendant_click() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        capture_only_ancestor_view,
        Log { events: Vec::new() },
    );
    let root = runner.root();

    let button = {
        let d = dom.borrow();
        find_element_by_name(&d, root, "button").expect("a <button>")
    };
    assert_ne!(button, root, "button is a descendant of the capture div");

    runner.dispatch_click(button, PointerClick::at((0.0, 0.0)));

    assert_eq!(
        runner.state().events,
        vec!["capture-ancestor".to_string()],
        "a capture-only ancestor fires when a handler-less descendant is clicked"
    );
}

fn single_capture_target_view(
    _s: &Log,
) -> impl View<Log, (), GenetCtx, Element = GenetElement> + use<> {
    on_click(el::<_, Log, ()>("button", "+"), |s: &mut Log, _ev| {
        s.events.push("fired".to_string());
    })
    .capture(true)
}

#[test]
fn target_listener_fires_in_exactly_one_phase() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        single_capture_target_view,
        Log { events: Vec::new() },
    );
    let button = runner.root();

    runner.dispatch_click(button, PointerClick::at((0.0, 0.0)));

    assert_eq!(
        runner.state().events,
        vec!["fired".to_string()],
        "a capture listener on the target itself fires once, not in both passes"
    );
}

fn click_stop_view(_s: &Log) -> impl View<Log, (), GenetCtx, Element = GenetElement> + use<> {
    on_click(
        el::<_, Log, ()>(
            "div",
            on_click(
                el::<_, Log, ()>("button", "+"),
                |s: &mut Log, ev: PointerClick| {
                    s.events.push("child".to_string());
                    ev.stop_propagation();
                },
            ),
        ),
        |s: &mut Log, _ev| s.events.push("parent-SHOULD-NOT".to_string()),
    )
}

#[test]
fn stop_propagation_halts_the_bubble_walk() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        click_stop_view,
        Log { events: Vec::new() },
    );
    let root = runner.root();
    let button = {
        let d = dom.borrow();
        find_element_by_name(&d, root, "button").expect("a <button>")
    };

    runner.dispatch_click(button, PointerClick::at((0.0, 0.0)));

    assert_eq!(
        runner.state().events,
        vec!["child".to_string()],
        "stop_propagation on the target halts the bubble to the parent"
    );
}

fn click_prevent_view(_s: &Log) -> impl View<Log, (), GenetCtx, Element = GenetElement> + use<> {
    on_click(
        el::<_, Log, ()>("button", "+"),
        |s: &mut Log, ev: PointerClick| {
            s.events.push("fired".to_string());
            ev.prevent_default();
        },
    )
}

#[test]
fn prevent_default_is_visible_to_the_caller() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        click_prevent_view,
        Log { events: Vec::new() },
    );
    let button = runner.root();

    let ev = PointerClick::at((0.0, 0.0));
    let prop = ev.prop.clone();
    assert!(!prop.default_prevented(), "not canceled before dispatch");

    runner.dispatch_click(button, ev);

    assert_eq!(runner.state().events, vec!["fired".to_string()]);
    assert!(
        prop.default_prevented(),
        "the handler's prevent_default is visible through the shared cell after dispatch"
    );
}

fn click_plain_view(_s: &Log) -> impl View<Log, (), GenetCtx, Element = GenetElement> + use<> {
    on_click(
        el::<_, Log, ()>("button", "+"),
        |s: &mut Log, _ev: PointerClick| {
            s.events.push("fired".to_string());
        },
    )
}

#[test]
fn runner_reports_default_prevented_after_dispatch() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        click_prevent_view,
        Log { events: Vec::new() },
    );
    let button = runner.root();
    assert!(!runner.default_prevented(), "false before any dispatch");

    runner.dispatch_click(button, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.state().events, vec!["fired".to_string()]);
    assert!(
        runner.default_prevented(),
        "the handler's prevent_default is visible via the runner accessor"
    );
}

#[test]
fn runner_default_prevented_is_false_without_prevent() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        click_plain_view,
        Log { events: Vec::new() },
    );
    let button = runner.root();
    runner.dispatch_click(button, PointerClick::at((0.0, 0.0)));
    assert_eq!(
        runner.state().events,
        vec!["fired".to_string()],
        "handler ran"
    );
    assert!(
        !runner.default_prevented(),
        "no prevent_default → the host's default action proceeds"
    );
}
