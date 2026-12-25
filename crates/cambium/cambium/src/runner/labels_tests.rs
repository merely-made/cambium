use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::{AnyView, FocusScope, GenetAppRunner, TextInput, button, el, focus_scope, lens};
use crate::{on_click, text_field};

#[derive(Default)]
struct App {
    name: TextInput,
    agreed: bool,
    off: bool,
    asking: bool,
    heard: usize,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<App, fn(&App) -> Child, Child>;

fn words(id: &'static str) -> crate::El<&'static str, App, ()> {
    el("span", id).attr("id", id)
}

/// A label around a field, one for a box to tick, one for nothing, and a part of the box, all in
/// a pane that hears clicks too. At times a dialog, with a label for what is behind it.
fn page(app: &App) -> Child {
    let field = lens(
        |name: &mut TextInput| text_field(name),
        |app: &mut App| &mut app.name,
    );
    let tick = button("I agree", |app: &mut App, _| app.agreed = !app.agreed).attr("id", "tick");
    let tick = if app.off {
        tick.attr(DISABLED_ATTRIBUTE, "")
    } else {
        tick
    };
    let children = (
        el("label", (words("around"), field)),
        tick,
        el("label", words("beside")).attr("for", "tick"),
        el("label", words("empty")),
        words("part").attr(FOCUS_FOR_ATTRIBUTE, "tick"),
    );
    let pane = on_click(el("div", children), |app: &mut App, _| app.heard += 1);
    let dialog = app.asking.then(|| {
        let label = el("label", words("asks")).attr("for", "tick");
        focus_scope(el("div", label).attr("id", "dialog"), FocusScope::modal())
    });
    Box::new(el("main", (pane, dialog)))
}

fn open(app: App) -> Runner {
    Runner::new(Rc::new(RefCell::new(ScriptedDom::new())), page, app)
}

fn find(runner: &Runner, name: &str, value: &str) -> NodeId {
    fn search(dom: &ScriptedDom, node: NodeId, name: &str, value: &str) -> Option<NodeId> {
        if attr(dom, node, name) == Some(value) {
            return Some(node);
        }
        dom.dom_children(node)
            .find_map(|node| search(dom, node, name, value))
    }
    search(&runner.dom().borrow(), runner.root(), name, value).unwrap()
}

fn click(runner: &mut Runner, id: &str) {
    let node = find(runner, "id", id);
    runner.dispatch_click(node, PointerClick::at((0.0, 0.0)));
}

#[test]
fn a_press_on_a_label_focuses_its_control() {
    let mut runner = open(App::default());
    let field = find(&runner, "role", "textbox");
    let tick = find(&runner, "id", "tick");
    for (id, focused) in [
        ("around", Some(field)),
        ("beside", Some(tick)),
        ("part", Some(tick)),
        ("empty", None),
    ] {
        runner.set_focus(None);
        let node = find(&runner, "id", id);
        runner.note_press(node);
        assert_eq!(runner.focus(), focused, "{id}");
    }
    assert!(!runner.state().agreed, "no click yet");
}

#[test]
fn a_click_on_a_label_is_one_click_on_its_control() {
    let mut runner = open(App::default());
    click(&mut runner, "beside");
    assert_eq!((runner.state().agreed, runner.state().heard), (true, 1));
    // A part only leaves the focus to it.
    click(&mut runner, "part");
    assert_eq!((runner.state().agreed, runner.state().heard), (true, 2));
}

#[test]
fn a_label_for_something_out_of_use_does_nothing() {
    let mut runner = open(App {
        off: true,
        ..App::default()
    });
    click(&mut runner, "beside");
    assert_eq!((runner.focus(), runner.state().agreed), (None, false));

    let mut runner = open(App {
        asking: true,
        ..App::default()
    });
    click(&mut runner, "asks");
    assert_eq!(runner.focus(), Some(find(&runner, "id", "dialog")));
    assert!(!runner.state().agreed);
}
