use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;

use super::*;
use crate::{DomHandle, GenetAppRunner, HoverPhase, Key, PointerPhase};

struct State {
    size: (u32, u32),
    events: Vec<ResizeHandleEvent>,
}

fn view(state: &State) -> impl View<State, (), GenetCtx, Element = GenetElement> + use<> {
    resize_handle(
        state.size,
        ResizeBounds::new(360, 240, 960, 720).with_step(20),
        "Resize graph",
        |state: &mut State, event| {
            state.size = event.size();
            state.events.push(event);
        },
    )
}

macro_rules! mounted {
    () => {{
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let size = (520, 260);
        let events = Vec::new();
        GenetAppRunner::<_, _, _, ()>::new(dom, view, State { size, events })
    }};
}

fn says(dom: &DomHandle, node: NodeId, name: &str) -> Option<String> {
    let dom = dom.borrow();
    let says = dom.attribute(node, &Default::default(), &name.into());
    says.map(str::to_owned)
}

/// The two sliders, for the width and for the height.
fn sides(dom: &DomHandle, handle: NodeId) -> [NodeId; 2] {
    let sides = dom.borrow().all_with_class(handle, "resize-handle-side");
    sides.try_into().expect("two sides")
}

/// The pointer, seen from the handle and, if a host tells it, from the area around it.
fn pointer(phase: PointerPhase, local: (f32, f32), area: Option<(f32, f32)>) -> PointerEvent {
    let area = area.map(|local| PointerArea {
        local,
        size: (1000.0, 800.0),
    });
    PointerEvent::new(phase, local, (18.0, 18.0)).with_area(area)
}

use ResizeHandleEvent::{Resize, ResizeEnd};

fn resize(width: u32, height: u32) -> ResizeHandleEvent {
    Resize { width, height }
}

fn end(width: u32, height: u32) -> ResizeHandleEvent {
    ResizeEnd { width, height }
}

#[test]
fn a_drag_resizes_and_its_release_ends_that() {
    let mut runner = mounted!();
    let handle = runner.root();
    runner.dispatch_pointer_down(handle, pointer(PointerPhase::Down, (9.0, 9.0), None));
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, (49.0, 29.0), None));
    // The handle has moved along by now, so that the release lies where the press was.
    runner.dispatch_pointer_up(pointer(PointerPhase::Up, (9.0, 9.0), None));
    assert_eq!(runner.state().events, [resize(560, 280), end(560, 280)]);
}

#[test]
fn moves_between_two_frames_count_once() {
    let mut runner = mounted!();
    let handle = runner.root();
    let at = |x, y| Some((x, y));
    runner.dispatch_pointer_down(
        handle,
        pointer(PointerPhase::Down, (9.0, 9.0), at(511.0, 251.0)),
    );
    // Seen from the handle's last frame the distance grows, and then starts again with the next.
    for (local, area) in [
        ((29.0, 9.0), at(531.0, 251.0)),
        ((49.0, 19.0), at(551.0, 261.0)),
        ((9.0, 9.0), at(551.0, 261.0)),
    ] {
        runner.dispatch_pointer_move(pointer(PointerPhase::Move, local, area));
    }
    assert_eq!(runner.state().size, (560, 270));
}

#[test]
fn two_presses_resize_as_a_drag_does() {
    let mut runner = mounted!();
    let (dom, handle) = (runner.dom(), runner.root());
    let press = |runner: &mut GenetAppRunner<_, _, _, _>, node, at| {
        runner.dispatch_pointer_down(node, pointer(PointerPhase::Down, (9.0, 9.0), Some(at)));
        runner.dispatch_pointer_up(pointer(PointerPhase::Up, (9.0, 9.0), Some(at)));
    };
    press(&mut runner, handle, (511.0, 251.0));
    assert_eq!(runner.state().events, [], "taken up, and not moved yet");
    let cover = dom.borrow().first_with_class(handle, "carry-cover");
    let cover = cover.expect("the next press comes to the handle wherever it is made");
    let area = PointerArea {
        local: (541.0, 251.0),
        size: (1000.0, 800.0),
    };
    runner.dispatch_hover(
        handle,
        HoverEvent::new(HoverPhase::Move, (9.0, 9.0), (18.0, 18.0)).with_area(Some(area)),
    );
    assert_eq!(runner.state().events, [resize(550, 260)]);
    press(&mut runner, cover, (611.0, 271.0));
    assert_eq!(
        runner.state().events,
        [resize(550, 260), resize(620, 280), end(620, 280)]
    );
    assert_eq!(dom.borrow().first_with_class(handle, "carry-cover"), None);
}

#[test]
fn escape_and_a_cancelled_drag_give_the_old_size_back() {
    let mut runner = mounted!();
    let (dom, handle) = (runner.dom(), runner.root());
    runner.set_focus(Some(sides(&dom, handle)[0]));
    for by_key in [false, true] {
        runner.dispatch_pointer_down(handle, pointer(PointerPhase::Down, (9.0, 9.0), None));
        runner.dispatch_pointer_move(pointer(PointerPhase::Move, (49.0, 29.0), None));
        if by_key {
            runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape)));
        } else {
            runner.dispatch_pointer_cancel(pointer(PointerPhase::Cancel, (49.0, 29.0), None));
        }
        runner.dispatch_pointer_move(pointer(PointerPhase::Move, (89.0, 29.0), None));
        runner.dispatch_pointer_up(pointer(PointerPhase::Up, (89.0, 29.0), None));
        assert_eq!(runner.state().events, [resize(560, 280), end(520, 260)]);
        runner.update(|state| state.events.clear());
    }
}

#[test]
fn it_ends_where_it_is_when_the_focus_leaves() {
    let mut runner = mounted!();
    let (dom, handle) = (runner.dom(), runner.root());
    let [width, height] = sides(&dom, handle);
    runner.set_focus(Some(width));
    runner.dispatch_pointer_down(handle, pointer(PointerPhase::Down, (9.0, 9.0), None));
    runner.dispatch_pointer_up(pointer(PointerPhase::Up, (9.0, 9.0), None));
    runner.set_focus(Some(height));
    assert_eq!(runner.state().events, [], "still inside");
    runner.set_focus(None);
    assert_eq!(runner.state().events, [end(520, 260)]);
}

#[test]
fn keys_resize_it_whichever_side_has_the_focus() {
    use NamedKey::*;
    for side in [0, 1] {
        for (keys, size) in [
            (&[ArrowRight, ArrowRight][..], (560, 260)),
            (&[ArrowLeft], (500, 260)),
            (&[ArrowDown], (520, 280)),
            (&[ArrowUp, ArrowUp, ArrowUp], (520, 240)),
            (&[Home], (360, 240)),
            (&[End], (960, 720)),
        ] {
            let mut runner = mounted!();
            let (dom, handle) = (runner.dom(), runner.root());
            runner.set_focus(Some(sides(&dom, handle)[side]));
            for key in keys {
                let event = KeyEvent::new(Key::Named(*key));
                runner.dispatch_key(event.clone());
                assert!(event.prop.default_prevented(), "{key:?} is the handle's");
            }
            assert_eq!(runner.state().size, size, "{keys:?}");
        }
        let mut runner = mounted!();
        let (dom, handle) = (runner.dom(), runner.root());
        runner.set_focus(Some(sides(&dom, handle)[side]));
        for key in [Enter, Escape, Tab] {
            let event = KeyEvent::new(Key::Named(key));
            runner.dispatch_key(event.clone());
            assert!(
                !event.prop.default_prevented(),
                "{key:?} is not the handle's"
            );
        }
    }
}

#[test]
fn width_and_height_are_values_of_their_own() {
    let mut runner = mounted!();
    let (dom, handle) = (runner.dom(), runner.root());
    assert_eq!(says(&dom, handle, "role").as_deref(), Some("group"));
    assert_eq!(
        says(&dom, handle, "aria-label").as_deref(),
        Some("Resize graph")
    );
    let [width, height] = sides(&dom, handle);
    for (side, name, [min, max, now], stop) in [
        (width, "Width", ["360", "960", "520"], "0"),
        (height, "Height", ["240", "720", "260"], "-1"),
    ] {
        let says = |name| says(&dom, side, name);
        assert_eq!(says("role").as_deref(), Some("slider"));
        assert_eq!(says("aria-label").as_deref(), Some(name));
        assert_eq!(says("aria-valuemin").as_deref(), Some(min));
        assert_eq!(says("aria-valuemax").as_deref(), Some(max));
        assert_eq!(says("aria-valuenow").as_deref(), Some(now));
        assert_eq!(says("aria-valuetext"), Some(format!("{now} pixels")));
        assert_eq!(says("tabindex").as_deref(), Some(stop));
    }
    assert_eq!(runner.tab_stops(), [width]);
    runner.dispatch_value(width, ValueEvent { value: 700.0 });
    runner.dispatch_value(height, ValueEvent { value: 5000.0 });
    assert_eq!(runner.state().size, (700, 720));
}

#[test]
fn reversed_bounds_still_admit_what_lies_between() {
    let bounds = ResizeBounds::new(960, 720, 360, 240);
    assert_eq!(bounds.clamp(100.0, 900.0), (360, 720));
}
