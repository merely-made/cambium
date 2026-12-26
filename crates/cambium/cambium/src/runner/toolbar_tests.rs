use super::*;
use crate::{
    AnyView, DomHandle, Key, Modifiers, clickable, el, focusable, on_key, passed_over_by_tab,
    toolbar,
};

type Slot = Box<dyn AnyView<Bar, (), GenetCtx, GenetElement>>;

#[derive(Default)]
struct Bar {
    off: Vec<&'static str>,
    gone: Vec<&'static str>,
    vertical: bool,
    used: usize,
}

/// Something that is only ever pressed.
fn pressed(bar: &Bar, id: &'static str, role: Option<&'static str>) -> Slot {
    let mut control = el("button", id).attr("id", id);
    if let Some(role) = role {
        control = control.attr("role", role);
    }
    if bar.off.contains(&id) {
        control = control.attr("disabled", "");
    }
    Box::new(clickable(control, |bar: &mut Bar, _| bar.used += 1))
}

/// Something with a use for the arrow keys.
fn field(id: &'static str, role: &'static str) -> Slot {
    let field = el::<_, Bar, ()>("div", id)
        .attr("id", id)
        .attr("role", role);
    Box::new(on_key(field, |_: &mut Bar, event: KeyEvent| {
        if matches!(event.key, Key::Named(NamedKey::ArrowRight)) {
            event.prevent_default();
        }
    }))
}

fn view(bar: &Bar) -> Slot {
    let radio = |id: &'static str, index: &'static str| -> Slot {
        let radio = el::<_, Bar, ()>("div", id)
            .attr("id", id)
            .attr("role", "radio");
        Box::new(focusable(radio.attr("tabindex", index)))
    };
    let mut controls: Vec<(&str, Slot)> = vec![
        ("cut", pressed(bar, "cut", None)),
        (
            "group",
            Box::new(el("span", vec![pressed(bar, "copy", None)])),
        ),
        ("size", field("size", "textbox")),
        (
            "sides",
            Box::new(
                el("div", (radio("left", "-1"), radio("right", "0"))).attr("role", "radiogroup"),
            ),
        ),
        ("wrap", pressed(bar, "wrap", Some("checkbox"))),
        (
            "more",
            Box::new(el("div", vec![pressed(bar, "inside", None)]).attr("role", "dialog")),
        ),
        ("help", pressed(bar, "help", Some("link"))),
    ];
    controls.retain(|(id, _)| !bar.gone.contains(id));
    let controls: Vec<_> = controls.into_iter().map(|(_, control)| control).collect();
    let mut row = toolbar(
        "Text",
        crate::Keyed::new(controls.into_iter().enumerate().collect()),
    );
    if bar.vertical {
        row = row.attr("aria-orientation", "vertical");
    }
    Box::new(el(
        "div",
        vec![
            pressed(bar, "before", None),
            Box::new(row),
            pressed(bar, "after", None),
        ],
    ))
}

type Runner = crate::GenetAppRunner<Bar, fn(&Bar) -> Slot, Slot, ()>;

fn runner(bar: Bar) -> Runner {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    Runner::new(dom, view, bar)
}

fn id(runner: &Runner, node: NodeId) -> String {
    attr(&runner.dom().borrow(), node, "id")
        .unwrap_or_default()
        .to_owned()
}

fn stops(runner: &Runner) -> String {
    let stops = runner.tab_stops();
    stops
        .iter()
        .map(|node| id(runner, *node))
        .collect::<Vec<_>>()
        .join(" ")
}

fn go_to(runner: &mut Runner, wanted: &str) {
    let all = runner.focusables();
    let node = all.into_iter().find(|node| id(runner, *node) == wanted);
    runner.set_focus(node);
}

fn focus(runner: &Runner) -> String {
    runner
        .focus()
        .map_or(String::new(), |node| id(runner, node))
}

fn press(runner: &mut Runner, keys: &str) {
    for name in keys.split_whitespace() {
        let key = match name {
            "Left" => NamedKey::ArrowLeft,
            "Right" => NamedKey::ArrowRight,
            "Up" => NamedKey::ArrowUp,
            "Down" => NamedKey::ArrowDown,
            "Home" => NamedKey::Home,
            "End" => NamedKey::End,
            "Tab" => NamedKey::Tab,
            other => panic!("no key {other}"),
        };
        runner.dispatch_key(KeyEvent::new(Key::Named(key)));
    }
}

#[test]
fn toolbar_pattern_keys() {
    // Where the focus starts, keys, and where they lead.
    let table = [
        ("cut", "Right", "copy"),
        // What uses the arrow keys itself is reached with Tab.
        ("cut", "Right Right", "wrap"),
        ("cut", "Right Right Right", "help"),
        ("cut", "Right Right Right Right", "cut"),
        ("cut", "Left", "help"),
        ("cut", "End", "help"),
        ("help", "Home", "cut"),
        ("cut", "Down", "cut"),
        ("size", "Right", "size"),
        ("size", "Left", "size"),
        ("right", "Right", "right"),
        ("inside", "Right", "inside"),
        ("before", "Right", "before"),
        ("before", "Tab", "cut"),
        ("cut", "Tab", "size"),
        ("copy", "Tab", "size"),
        ("copy", "Tab Tab", "right"),
        ("copy", "Tab Tab Tab", "inside"),
        ("copy", "Tab Tab Tab Tab", "after"),
    ];
    for (from, keys, to) in table {
        let mut runner = runner(Bar::default());
        go_to(&mut runner, from);
        assert_eq!(focus(&runner), from);
        press(&mut runner, keys);
        assert_eq!(focus(&runner), to, "{from}: {keys}");
    }
}

#[test]
fn tab_comes_back_to_the_control_that_was_used_last() {
    let mut runner = runner(Bar::default());
    assert_eq!(stops(&runner), "before cut size right inside after");
    go_to(&mut runner, "cut");
    press(&mut runner, "Right Right");
    assert_eq!(stops(&runner), "before size right wrap inside after");
    go_to(&mut runner, "after");
    assert_eq!(stops(&runner), "before size right wrap inside after");

    let copy = runner
        .focusables()
        .into_iter()
        .find(|node| id(&runner, *node) == "copy");
    runner.dispatch_click(copy.expect("copy"), crate::PointerClick::at((1.0, 1.0)));
    assert_eq!(focus(&runner), "copy");
    assert_eq!(stops(&runner), "before copy size right inside after");
    // Turned off while it isn't used, it leaves the stop to the first.
    go_to(&mut runner, "after");
    runner.update(|bar| bar.off = vec!["copy"]);
    assert_eq!(stops(&runner), "before cut size right inside after");
}

#[test]
fn the_keys_go_on_from_a_control_that_was_turned_off_under_the_focus() {
    let mut runner = runner(Bar::default());
    go_to(&mut runner, "copy");
    runner.update(|bar| bar.off = vec!["copy", "wrap"]);
    assert_eq!(focus(&runner), "copy");
    press(&mut runner, "Right");
    assert_eq!(focus(&runner), "help");
    press(&mut runner, "Left");
    assert_eq!(focus(&runner), "cut");
}

#[test]
fn a_control_that_goes_leaves_the_focus_in_the_toolbar() {
    let mut runner = runner(Bar::default());
    go_to(&mut runner, "wrap");
    runner.update(|bar| bar.gone = vec!["wrap"]);
    assert_eq!(focus(&runner), "cut");
}

#[test]
fn an_upright_toolbar_goes_by_up_and_down() {
    let mut runner = runner(Bar {
        vertical: true,
        ..Bar::default()
    });
    go_to(&mut runner, "cut");
    press(&mut runner, "Right");
    assert_eq!(focus(&runner), "cut");
    press(&mut runner, "Down Down");
    assert_eq!(focus(&runner), "wrap");
    press(&mut runner, "Up");
    assert_eq!(focus(&runner), "copy");
}

#[test]
fn a_shortcut_with_an_arrow_key_is_left_alone() {
    let mut runner = runner(Bar::default());
    go_to(&mut runner, "cut");
    let mods = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    runner.dispatch_key(KeyEvent::with_mods(Key::Named(NamedKey::ArrowRight), mods));
    assert_eq!(focus(&runner), "cut");
    assert_eq!(runner.outcome(), DispatchOutcome::Unhandled);
}

#[test]
fn what_tab_passes_over_in_a_toolbar() {
    let mut runner = runner(Bar::default());
    go_to(&mut runner, "wrap");
    let dom = runner.dom();
    let dom = dom.borrow();
    let mut over = passed_over_by_tab(&dom, runner.root(), runner.focus());
    over.extend(runner.tab_stops());
    over.sort_unstable_by_key(|node| node.raw());
    over.dedup();
    let mut all = runner.focusables();
    all.sort_unstable_by_key(|node| node.raw());
    assert_eq!(over, all, "each control is either a stop or passed over");
    assert_eq!(
        passed_over_by_tab(&dom, runner.root(), None).len(),
        4,
        "left, cut, copy and help"
    );
}

#[test]
fn the_arrow_keys_go_through_a_button_group_and_each_button_is_a_tab_stop() {
    fn dialog(bar: &Bar) -> Slot {
        let buttons = ["cut", "copy", "help"].map(|id| pressed(bar, id, None));
        Box::new(crate::button_group(
            "Text",
            buttons.into_iter().collect::<Vec<_>>(),
        ))
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = Runner::new(dom, dialog, Bar::default());
    assert_eq!(stops(&runner), "cut copy help");
    for (from, keys, to) in [
        ("cut", "Right", "copy"),
        ("cut", "Tab", "copy"),
        ("cut", "Left", "help"),
        ("copy", "Right Right", "cut"),
        ("cut", "End", "help"),
    ] {
        go_to(&mut runner, from);
        press(&mut runner, keys);
        assert_eq!(focus(&runner), to, "{from}: {keys}");
    }
    assert_eq!(stops(&runner), "cut copy help", "wherever the focus was");
}
