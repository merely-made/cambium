use std::{cell::RefCell, rc::Rc};

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;

use super::*;
use crate::{
    AnyView, DomHandle, GenetAppRunner, Key, KeyEvent, NamedKey, PointerButton, PointerEvent,
    PointerPhase, ValueEvent,
};

struct State {
    props: RangeScrubber,
    events: Vec<RangeScrubberEvent>,
}

type StateView = Box<dyn AnyView<State, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<State, fn(&State) -> StateView, StateView, ()>;

fn mounted(props: RangeScrubber) -> Runner {
    fn view(state: &State) -> StateView {
        Box::new(range_scrubber(
            state.props.clone(),
            |state: &mut State, event| {
                state.props.value = event.value();
                state.events.push(event);
            },
        ))
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let events = Vec::new();
    Runner::new(dom, view, State { props, events })
}

fn strength() -> RangeScrubber {
    RangeScrubber::new(2.0, 11.0, 2.0).with_steps(2.0, 4.0)
}

fn with_class(runner: &Runner, class: &str) -> Vec<NodeId> {
    let dom = runner.dom();
    let dom = dom.borrow();
    dom.all_with_class(runner.root(), class)
}

fn control(runner: &Runner) -> NodeId {
    with_class(runner, "range-scrubber-control")[0]
}

fn says(runner: &Runner, node: NodeId, name: &str) -> Option<String> {
    let dom = runner.dom();
    let dom = dom.borrow();
    let says = dom.attribute(node, &Default::default(), &name.into());
    says.map(str::to_owned)
}

fn pointer(phase: PointerPhase, x: f32) -> PointerEvent {
    PointerEvent::new(phase, (x, 0.0), (100.0, 10.0)).with_button(PointerButton::Primary)
}

#[test]
fn a_number_is_fitted_to_the_steps_and_the_exact_ends() {
    let props = strength();
    for (asked, value) in [(-4.0, 2.0), (3.1, 4.0), (10.1, 10.0), (99.0, 11.0)] {
        assert_eq!(props.reconcile(asked), Some(value));
    }
    assert_eq!(props.reconcile(f64::INFINITY), None);
    assert_eq!(props.reconcile(f64::NAN), None);
    for invalid in [
        RangeScrubber::new(8.0, 2.0, 3.0),
        RangeScrubber::new(0.0, 9.0, 3.0).with_steps(f64::NAN, 1.0),
    ] {
        assert!(invalid.is_disabled());
        assert_eq!(invalid.reconcile(3.0), None);
    }
}

#[test]
fn a_drag_previews_and_its_release_commits() {
    use RangeScrubberEvent::*;
    let mut runner = mounted(strength());
    let track = control(&runner);
    runner.dispatch_pointer_down(track, pointer(PointerPhase::Down, 50.0));
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, 70.0));
    runner.dispatch_pointer_up(pointer(PointerPhase::Up, 100.0));
    assert_eq!(
        runner.state().events,
        [Preview(6.0), Preview(8.0), Commit(11.0)]
    );

    runner.dispatch_pointer_down(track, pointer(PointerPhase::Down, 50.0));
    runner.dispatch_pointer_up(pointer(PointerPhase::Cancel, 50.0));
    let events = &runner.state().events[3..];
    assert_eq!(events, [Preview(6.0), Preview(11.0)], "a cancel goes back");
}

#[test]
fn keys_and_requests_commit() {
    use NamedKey::*;
    let mut runner = mounted(strength());
    let track = control(&runner);
    runner.set_focus(Some(track));
    for (key, value) in [
        (End, 11.0),
        (ArrowLeft, 10.0),
        (PageDown, 6.0),
        (PageUp, 10.0),
        (ArrowUp, 11.0),
        (Home, 2.0),
    ] {
        runner.dispatch_key(KeyEvent::new(Key::Named(key)));
        let last = runner.state().events.last();
        assert_eq!(last, Some(&RangeScrubberEvent::Commit(value)), "{key:?}");
    }
    let heard = runner.state().events.len();
    runner.dispatch_value(track, ValueEvent { value: 3.1 });
    runner.dispatch_value(track, ValueEvent { value: f64::NAN });
    assert_eq!(
        runner.state().events[heard..],
        [RangeScrubberEvent::Commit(4.0)]
    );
}

#[test]
fn a_pin_is_a_button_that_goes_to_its_value() {
    let pins = [(2.0, "Weak"), (7.9, "Usual"), (f64::NAN, "Nowhere")];
    let pins = pins.map(|(value, label)| RangeScrubberPin::new(value, label));
    let mut runner = mounted(strength().with_label("Strength").with_pins(pins));
    let track = control(&runner);
    assert_eq!(
        says(&runner, track, "aria-valuetext").as_deref(),
        Some("2, Weak")
    );
    let pins = with_class(&runner, "range-scrubber-pin");
    assert_eq!(pins.len(), 2, "a pin without a value is left out");
    let styles = [
        "inset-inline-start: 0%; --range-scrubber-pin: 0%;",
        "inset-inline-end: 33.333333%; --range-scrubber-pin: -33.333333%;",
    ];
    for (pin, style) in pins.iter().zip(styles) {
        assert_eq!(says(&runner, *pin, "style").as_deref(), Some(style));
    }
    assert_eq!(says(&runner, pins[1], "role").as_deref(), Some("button"));
    let group = runner
        .dom()
        .borrow()
        .parent(pins[1])
        .expect("the pins' row");
    assert_eq!(says(&runner, group, "role").as_deref(), Some("group"));
    assert_eq!(
        says(&runner, group, "aria-labelledby"),
        says(&runner, track, "id")
    );

    runner.note_press(pins[1]);
    runner.dispatch_click(pins[1], PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.state().events, [RangeScrubberEvent::Commit(8.0)]);
    assert_eq!(
        runner.focus(),
        Some(track),
        "the slider's keys go on from there"
    );
    assert_eq!(
        says(&runner, track, "aria-valuetext").as_deref(),
        Some("8, Usual")
    );
    assert_eq!(runner.tab_stops(), [track], "Tab stops at the slider alone");
}

#[test]
fn a_scrubber_that_is_off_says_why_and_hears_nothing() {
    let pin = RangeScrubberPin::new(4.0, "Four");
    let off = strength().with_pins([pin]).disabled("Unavailable");
    for (props, reason) in [
        (off, "Unavailable"),
        (
            RangeScrubber::new(8.0, 2.0, 3.0),
            "Range inputs are invalid.",
        ),
    ] {
        let mut runner = mounted(props);
        let track = control(&runner);
        runner.dispatch_pointer_down(track, pointer(PointerPhase::Down, 75.0));
        runner.set_focus(Some(track));
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::End)));
        runner.dispatch_value(track, ValueEvent { value: 9.0 });
        for pin in with_class(&runner, "range-scrubber-pin") {
            runner.dispatch_click(pin, PointerClick::at((0.0, 0.0)));
        }
        assert!(runner.state().events.is_empty());
        assert_eq!(runner.tab_stops(), []);
        assert_eq!(
            says(&runner, track, "aria-disabled").as_deref(),
            Some("true")
        );
        assert_eq!(
            says(&runner, track, "aria-description").as_deref(),
            Some(reason)
        );
    }
}

#[test]
fn a_scrubber_that_goes_off_gives_up_the_focus() {
    fn view(off: &bool) -> Box<dyn AnyView<bool, (), GenetCtx, GenetElement>> {
        let props = RangeScrubber::new(0.0, 10.0, 5.0);
        let props = if *off { props.disabled("Done") } else { props };
        Box::new(range_scrubber(props, |off: &mut bool, _| *off = true))
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom, view, false);
    let root = runner.root();
    let track = runner
        .dom()
        .borrow()
        .first_with_class(root, "range-scrubber-control");
    runner.set_focus(track);
    assert!(runner.focus().is_some());
    runner.dispatch_value(track.expect("a slider"), ValueEvent { value: 7.0 });
    assert_eq!(runner.focus(), None);
}
