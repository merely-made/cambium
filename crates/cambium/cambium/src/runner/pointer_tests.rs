use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::{AnyView, FocusScope, GenetAppRunner, button, el, focus_scope, on_click};

#[derive(Default)]
struct App {
    heard: Vec<&'static str>,
    asking: bool,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<App, fn(&App) -> Child, Child>;

fn control(name: &'static str) -> crate::El<&'static str, App, ()> {
    el("button", name).attr("id", name).attr("tabindex", "0")
}

/// Two buttons and one that is off, all in a pane that hears clicks too, and at times a dialog.
fn page(app: &App) -> Child {
    let named = |name| button(name, move |app: &mut App, _| app.heard.push(name)).attr("id", name);
    let off = control("off").attr("disabled", "");
    let off = on_click(off, |app: &mut App, _| app.heard.push("off"));
    let words = el("p", "words").attr("id", "words");
    let pane = el("div", (named("one"), named("two"), off, words)).attr("id", "pane");
    let pane = on_click(pane, |app: &mut App, _| app.heard.push("pane"));
    let dialog = app
        .asking
        .then(|| focus_scope(el("div", named("yes")), FocusScope::modal()));
    Box::new(el("main", (pane, dialog)))
}

fn open() -> Runner {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    Runner::new(dom, page, App::default())
}

fn find(runner: &Runner, id: &str) -> NodeId {
    fn search(dom: &ScriptedDom, node: NodeId, id: &str) -> Option<NodeId> {
        if attr(dom, node, "id") == Some(id) {
            return Some(node);
        }
        dom.dom_children(node)
            .find_map(|node| search(dom, node, id))
    }
    search(&runner.dom().borrow(), runner.root(), id).unwrap()
}

fn click() -> PointerClick {
    PointerClick::at((0.0, 0.0))
}

#[test]
fn a_press_moves_the_focus_and_clicks_nothing() {
    let mut runner = open();
    let one = find(&runner, "one");
    runner.dispatch_press(one);
    assert_eq!(runner.focus(), Some(one));
    assert!(runner.state().heard.is_empty());

    runner.dispatch_press(find(&runner, "words"));
    assert_eq!(runner.focus(), None, "nothing there takes the focus");
}

#[test]
fn the_click_after_a_press_leaves_the_focus_alone() {
    let mut runner = open();
    let one = find(&runner, "one");
    runner.dispatch_press(one);
    runner.dispatch_click_after_press(find(&runner, "two"), click());
    assert_eq!(runner.state().heard, ["two", "pane"]);
    assert_eq!(runner.outcome(), DispatchOutcome::Handled);
    assert_eq!(runner.focus(), Some(one));
}

#[test]
fn only_what_is_in_use_would_hear_a_click() {
    let mut runner = open();
    let [one, off, words, pane] = ["one", "off", "words", "pane"].map(|id| find(&runner, id));
    assert_eq!(runner.click_target(one), Some(one));
    assert_eq!(runner.click_target(words), Some(pane));
    assert_eq!(runner.click_target(off), None);

    runner.update(|app| app.asking = true);
    let yes = find(&runner, "yes");
    assert_eq!(runner.click_target(one), None, "it lies behind a dialog");
    assert_eq!(runner.click_target(yes), Some(yes));
    runner.dispatch_press(one);
    assert_eq!(runner.outcome(), DispatchOutcome::Refused);
    assert_eq!(runner.focus(), Some(yes));
}
