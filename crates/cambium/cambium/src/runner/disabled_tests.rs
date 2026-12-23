use super::*;
use crate::{
    AnyView, ExpandEvent, GenetAppRunner, HoverPhase, PointerPhase, StepEvent, TextCommand,
    TextInput, el, focusable, lens, on_click, on_expand, on_hover, on_key, on_pointer, on_step,
    on_value, on_wheel, text_field,
};

#[derive(Default)]
struct App {
    /// The element that is off, and how it says so.
    off: Option<(&'static str, &'static str)>,
    heard: Vec<&'static str>,
    text: TextInput,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Logic = fn(&App) -> Child;
type Runner = GenetAppRunner<App, Logic, Child>;

fn hears(name: &'static str) -> impl Fn(&mut App) + Copy {
    move |app| app.heard.push(name)
}

/// A pane that takes everything, around a group with one control that does too, then a field.
fn page(app: &App) -> Child {
    let off = |id| {
        app.off
            .filter(|(off, _)| *off == id)
            .map(|(_, attribute)| attribute)
    };
    let mut inner = el("div", el("span", "label").attr("id", "inside"))
        .attr("id", "control")
        .attr("role", "button");
    if let Some(attribute) = off("control") {
        inner = inner.attr(attribute, "true");
    }
    let inner = on_click(inner, move |app: &mut App, _| hears("control click")(app));
    let inner = on_pointer(inner, move |app: &mut App, _| hears("control pointer")(app));
    let inner = on_wheel(inner, move |app: &mut App, _| hears("control wheel")(app));
    let inner = on_hover(inner, move |app: &mut App, _| hears("control hover")(app));
    let inner = on_value(inner, move |app: &mut App, _| hears("control value")(app));
    let inner = on_step(inner, move |app: &mut App, _| hears("control step")(app));
    let inner = on_expand(inner, move |app: &mut App, _| hears("control expand")(app));
    let mut group = el("div", focusable(inner)).attr("id", "group");
    if let Some(attribute) = off("group") {
        group = group.attr(attribute, "true");
    }
    let field = lens(
        |text: &mut TextInput| text_field(text),
        |app: &mut App| &mut app.text,
    );
    let pane = el("div", (group, field)).attr("id", "pane");
    let pane = on_click(pane, move |app: &mut App, _| hears("pane click")(app));
    let pane = on_pointer(pane, move |app: &mut App, _| hears("pane pointer")(app));
    let pane = on_wheel(pane, move |app: &mut App, _| hears("pane wheel")(app));
    Box::new(on_key(pane, move |app: &mut App, _| hears("pane key")(app)))
}

fn find(dom: &ScriptedDom, node: NodeId, id: &str) -> Option<NodeId> {
    if attr(dom, node, "id") == Some(id) {
        return Some(node);
    }
    dom.dom_children(node)
        .find_map(|child| find(dom, child, id))
}

const OFF: [Option<(&str, &str)>; 3] = [
    None,
    Some(("control", DISABLED_ATTRIBUTE)),
    Some(("group", DISABLED_ATTRIBUTE)),
];

fn open(off: Option<(&'static str, &'static str)>) -> (Runner, NodeId, NodeId) {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let app = App {
        off,
        ..App::default()
    };
    let runner = Runner::new(dom.clone(), page, app);
    let at = |id| find(&dom.borrow(), runner.root(), id).unwrap();
    let (control, inside) = (at("control"), at("inside"));
    (runner, control, inside)
}

fn heard(runner: &mut Runner, act: impl FnOnce(&mut Runner)) -> Vec<&'static str> {
    act(runner);
    let mut heard = Vec::new();
    runner.update(|app| heard = std::mem::take(&mut app.heard));
    heard
}

#[test]
fn a_disabled_control_hears_nothing_and_a_click_on_it_is_lost() {
    let press = |phase| PointerEvent::new(phase, (0.0, 0.0), (1.0, 1.0));
    for off in OFF {
        let (mut runner, _, inside) = open(off);
        let on = off.is_none();
        let clicked = heard(&mut runner, |runner| {
            runner.dispatch_click(inside, PointerClick::at((0.0, 0.0)));
        });
        let expected: &[_] = if on {
            &["control click", "pane click"]
        } else {
            &[]
        };
        assert_eq!(clicked, expected, "{off:?}");
        let pressed = heard(&mut runner, |runner| {
            runner.dispatch_pointer_down(inside, press(PointerPhase::Down));
            runner.dispatch_pointer_up(press(PointerPhase::Up));
        });
        let taker = if on {
            "control pointer"
        } else {
            "pane pointer"
        };
        assert_eq!(pressed, [taker, taker], "{off:?}");
        let turned = heard(&mut runner, |runner| {
            runner.dispatch_wheel(inside, WheelEvent::new((0.0, 1.0), (0.0, 0.0), (1.0, 1.0)));
        });
        assert_eq!(
            turned,
            [if on { "control wheel" } else { "pane wheel" }],
            "{off:?}"
        );
        let hovered = heard(&mut runner, |runner| {
            runner.dispatch_hover(
                inside,
                HoverEvent::new(HoverPhase::Enter, (0.0, 0.0), (1.0, 1.0)),
            );
        });
        assert_eq!(hovered, ["control hover"], "a tip can say why, {off:?}");
    }
}

#[test]
fn a_disabled_control_takes_no_request() {
    for off in OFF {
        let (mut runner, control, _) = open(off);
        let asked = heard(&mut runner, |runner| {
            runner.dispatch_value(control, ValueEvent { value: 0.5 });
            runner.dispatch_operation(control, StepEvent::Increment);
            runner.dispatch_operation(control, ExpandEvent { expanded: true });
        });
        let all = ["control value", "control step", "control expand"];
        assert_eq!(asked, if off.is_none() { &all[..] } else { &[] }, "{off:?}");
    }
}

#[test]
fn a_press_on_a_disabled_control_leaves_the_focus_alone() {
    let (mut runner, control, inside) = open(OFF[1]);
    let field = *runner.focusables().last().unwrap();
    runner.set_focus(Some(field));
    runner.dispatch_click(inside, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.focus(), Some(field));
    assert!(!runner.focusables().contains(&control));

    let (mut runner, control, inside) = open(None);
    runner.dispatch_click(inside, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.focus(), Some(control));
}

#[test]
fn a_control_turned_off_while_focused_keeps_its_place_and_ignores_keys() {
    let (mut runner, control, _) = open(None);
    let enter = || KeyEvent::new(Key::Named(NamedKey::Enter));
    let tab = || KeyEvent::new(Key::Named(NamedKey::Tab));
    runner.set_focus(Some(control));
    let pressed = heard(&mut runner, |runner| {
        runner.dispatch_key(enter());
    });
    assert_eq!(pressed, ["pane key", "control click", "pane click"]);

    runner.update(|app| app.off = OFF[1]);
    assert_eq!(runner.focus(), Some(control));
    let pressed = heard(&mut runner, |runner| {
        runner.dispatch_key(enter());
    });
    assert_eq!(pressed, ["pane key"]);
    // The pane before it listens to keys as well, so only going on from here gets to the field.
    let field = *runner.focusables().last().unwrap();
    runner.dispatch_key(tab());
    assert_eq!(runner.focus(), Some(field));
}

#[test]
fn a_control_that_only_says_it_is_disabled_can_still_explain() {
    let (mut runner, control, inside) = open(Some(("control", "aria-disabled")));
    let clicked = heard(&mut runner, |runner| {
        runner.dispatch_click(inside, PointerClick::at((0.0, 0.0)));
    });
    assert_eq!(clicked, ["control click", "pane click"]);
    assert_eq!(runner.focus(), Some(control));
}

#[test]
fn a_disabled_field_takes_no_letters_or_edits() {
    #[derive(Default)]
    struct Form(TextInput, bool);
    fn form(form: &Form) -> Box<dyn AnyView<Form, (), GenetCtx, GenetElement>> {
        let spec = crate::FieldSpec::new("Name").disabled(form.1);
        let field = lens(
            move |text: &mut TextInput| crate::text_field_with(text, &spec),
            |form: &mut Form| &mut form.0,
        );
        Box::new(el("div", field))
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let logic = form as fn(&Form) -> _;
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom, logic, Form::default());
    let field = runner.focusables()[0];
    runner.set_focus(Some(field));
    let letter = || KeyEvent::new(Key::Character("a".into()));
    runner.dispatch_key(letter());
    runner.update(|form| form.1 = true);
    runner.dispatch_key(letter());
    runner.dispatch_edit(field, TextCommand::ReplaceAll("b".into()));
    assert_eq!(runner.outcome(), DispatchOutcome::Unhandled);
    assert_eq!(runner.state().0.text(), "a");
}
