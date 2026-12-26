use std::{cell::RefCell, rc::Rc};

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LayoutDomMut};

use super::*;
use crate::{
    AnyView, DomHandle, GenetAppRunner, Key, KeyEvent, NamedKey, PointerButton, PointerEvent,
    PointerPhase, ValueEvent,
};

type SliderView = Box<dyn AnyView<Slider, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<Slider, fn(&Slider) -> SliderView, SliderView, ()>;

fn mounted(slider: Slider) -> (Runner, NodeId) {
    fn view(state: &Slider) -> SliderView {
        Box::new(super::slider(state))
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let runner = Runner::new(dom, view, slider);
    let track = runner.root();
    (runner, track)
}

/// The slider in a part of the window that reads from right to left.
fn mounted_from_the_right(slider: Slider) -> (Runner, NodeId) {
    let (runner, track) = mounted(slider);
    let dom = runner.dom();
    dom.borrow_mut()
        .set_attribute(track, crate::attr_qual("dir"), "rtl");
    (runner, track)
}

fn says(runner: &Runner, node: NodeId, name: &str) -> Option<String> {
    let dom = runner.dom();
    let dom = dom.borrow();
    let says = dom.attribute(node, &Default::default(), &name.into());
    says.map(str::to_owned)
}

fn pointer(phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    PointerEvent::new(phase, (x, y), (100.0, 10.0))
}

#[test]
fn keys_do_what_the_slider_pattern_says() {
    use NamedKey::*;
    let volume = Slider::between(0.0, 11.0, 5.0).with_steps(1.0, 3.0);
    let zoom = Slider::between(0.5, 3.0, 1.0).with_steps(0.1, 0.5);
    let upright = volume.clone().with_orientation(Orientation::Vertical);
    for (slider, keys, value) in [
        (&volume, &[ArrowRight, ArrowUp][..], 7.0),
        (&volume, &[ArrowLeft, ArrowDown, ArrowDown], 2.0),
        (&volume, &[PageUp], 8.0),
        (&volume, &[PageDown, PageDown], 0.0),
        (&volume, &[End], 11.0),
        (&volume, &[Home], 0.0),
        (&zoom, &[ArrowUp, ArrowUp, ArrowUp], 1.3),
        (&upright, &[ArrowUp, ArrowRight, ArrowDown], 6.0),
    ] {
        let (mut runner, track) = mounted(slider.clone());
        runner.set_focus(Some(track));
        for key in keys {
            let event = KeyEvent::new(Key::Named(*key));
            runner.dispatch_key(event.clone());
            assert!(event.prop.default_prevented(), "{key:?} is the slider's");
        }
        assert_eq!(runner.state().value, value, "{keys:?}");
    }
    for (key, value) in [(ArrowRight, 4.0), (ArrowLeft, 6.0), (ArrowUp, 6.0)] {
        let (mut runner, track) = mounted_from_the_right(volume.clone());
        runner.set_focus(Some(track));
        runner.dispatch_key(KeyEvent::new(Key::Named(key)));
        assert_eq!(runner.state().value, value, "{key:?}, from the right");
    }
}

#[test]
fn it_says_what_the_slider_pattern_asks_for() {
    let names = [(0.0, "Quiet".to_owned()), (5.0, "Loud".to_owned())];
    for (slider, now, text) in [
        (Slider::new(0.35), "0.35", "35%"),
        (Slider::between(-10.0, 30.0, 12.5), "12.5", "12.5"),
        (
            Slider::between(8.0, 72.0, 12.0).with_text(ValueText::Unit(" pt".into())),
            "12",
            "12 pt",
        ),
        (
            Slider::between(0.0, 10.0, 6.0).with_text(ValueText::Names(names.to_vec())),
            "6",
            "Loud",
        ),
        // Whatever an app puts there, the slider stays within its bounds.
        (
            Slider {
                value: 7.0,
                ..Slider::new(0.0)
            },
            "1",
            "100%",
        ),
    ] {
        let slider = slider.with_label("Level");
        let bounds = [slider.min, slider.max].map(|bound| Some(bound.to_string()));
        let (runner, track) = mounted(slider);
        let says = |name| says(&runner, track, name);
        assert_eq!(says("role").as_deref(), Some("slider"));
        assert_eq!(says("aria-label").as_deref(), Some("Level"));
        assert_eq!(says("aria-orientation").as_deref(), Some("horizontal"));
        assert_eq!([says("aria-valuemin"), says("aria-valuemax")], bounds);
        assert_eq!(says("aria-valuenow").as_deref(), Some(now));
        assert_eq!(says("aria-valuetext").as_deref(), Some(text));
        assert_eq!(says("tabindex").as_deref(), Some("0"));
        assert_eq!(says("aria-disabled"), None);
    }
}

#[test]
fn a_drag_sets_the_value_along_the_track() {
    let across = Slider::new(0.5);
    let upright = across.clone().with_orientation(Orientation::Vertical);
    let snapping = across.clone().with_steps(0.25, 0.5).snapping();
    for ((mut runner, track), place, values) in [
        (
            mounted(across.clone()),
            "inset-inline-start: 80%;",
            [0.3, 0.8],
        ),
        (
            mounted_from_the_right(across),
            "inset-inline-start: 20%;",
            [0.7, 0.2],
        ),
        (mounted(upright), "bottom: 10%;", [0.8, 0.1]),
        (
            mounted(snapping),
            "inset-inline-start: 75%;",
            [0.25, 0.75],
        ),
    ] {
        runner.dispatch_pointer_down(track, pointer(PointerPhase::Down, 30.0, 2.0));
        assert_eq!(runner.state().value, values[0]);
        runner.dispatch_pointer_move(pointer(PointerPhase::Move, 80.0, 9.0));
        runner.dispatch_pointer_up(pointer(PointerPhase::Up, 80.0, 9.0));
        assert_eq!(runner.state().value, values[1]);
        let thumb = runner
            .dom()
            .borrow()
            .first_with_class(track, "slider-thumb");
        let style = says(&runner, thumb.expect("a thumb"), "style").unwrap_or_default();
        assert!(style.ends_with(place), "{style} should end with {place}");
    }
}

#[test]
fn a_drag_that_is_called_off_goes_back() {
    let (mut runner, track) = mounted(Slider::new(0.5));
    for by_key in [false, true] {
        runner.set_focus(Some(track));
        runner.dispatch_pointer_down(track, pointer(PointerPhase::Down, 30.0, 0.0));
        runner.dispatch_pointer_move(pointer(PointerPhase::Move, 90.0, 0.0));
        assert_eq!(runner.state().value, 0.9);
        if by_key {
            runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape)));
            runner.dispatch_pointer_move(pointer(PointerPhase::Move, 70.0, 0.0));
            runner.dispatch_pointer_up(pointer(PointerPhase::Up, 70.0, 0.0));
        } else {
            runner.dispatch_pointer_up(pointer(PointerPhase::Cancel, 90.0, 0.0));
        }
        assert_eq!(runner.state().value, 0.5);
    }
    let escape = KeyEvent::new(Key::Named(NamedKey::Escape));
    runner.dispatch_key(escape.clone());
    assert!(
        !escape.prop.default_prevented(),
        "without a drag, Escape is not the slider's"
    );
    let middle = pointer(PointerPhase::Down, 30.0, 0.0).with_button(PointerButton::Auxiliary);
    runner.dispatch_pointer_down(track, middle);
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, 90.0, 0.0));
    assert_eq!(runner.state().value, 0.5, "only the main button drags");
}

#[test]
fn requests_set_a_value_within_the_bounds() {
    let (mut runner, track) = mounted(Slider::new(0.5));
    for (asked, value) in [(0.37, 0.37), (-1.0, 0.0), (2.0, 1.0)] {
        runner.dispatch_value(track, ValueEvent { value: asked });
        assert_eq!(runner.state().value, value);
    }
    for refused in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        runner.dispatch_value(track, ValueEvent { value: refused });
        assert_eq!(runner.state().value, 1.0);
    }
}

#[test]
fn a_slider_that_is_off_hears_nothing() {
    let nowhere = Slider::between(3.0, 3.0, 3.0);
    for slider in [Slider::new(0.5).disabled(true), nowhere] {
        let value = slider.value;
        let (mut runner, track) = mounted(slider);
        runner.dispatch_pointer_down(track, pointer(PointerPhase::Down, 90.0, 0.0));
        runner.set_focus(Some(track));
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::End)));
        runner.dispatch_value(track, ValueEvent { value: 1.0 });
        assert_eq!(runner.state().value, value);
        assert_eq!(runner.tab_stops(), []);
        assert_eq!(
            says(&runner, track, "aria-disabled").as_deref(),
            Some("true")
        );
        assert_eq!(says(&runner, track, "tabindex"), None);
    }
}
