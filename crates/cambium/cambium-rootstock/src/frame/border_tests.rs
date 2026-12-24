use super::*;
use crate::{CheckedCapture, HostHooks, HostOptions, HostState, HostWake, Runner, ScriptedDom};
use cambium::{AnyView, GenetCtx, GenetElement, el};
use netrender::hit_test::hit_test_topmost;
use std::{cell::RefCell, rc::Rc, sync::Arc};

type Child = Box<dyn AnyView<(), (), GenetCtx, GenetElement>>;
type Logic = fn(&()) -> Child;

fn page(_: &()) -> Child {
    Box::new(el::<_, (), ()>("div", ()).attr("class", "box"))
}

fn window(border: &str) -> Host<(), Logic, Child> {
    let mut state: HostState<(), Logic, Child> = HostState::new();
    state.shared.sheet = format!(".box {{ width:40px;height:30px;color:rgb(200, 0, 0);{border} }}");
    state.runner = Some(Runner::new(
        Rc::new(RefCell::new(ScriptedDom::new())),
        page as Logic,
        (),
    ));
    let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let mut host = Host::new(
        HostOptions::default(),
        None,
        HostHooks::inert(),
        state,
        wake,
    );
    host.relayout(100.0, 80.0);
    host
}

fn top_edge_painted(border: &str) -> [bool; 2] {
    let mut host = window(border);
    let (_, on_the_desktop) = host
        .emit_native_scene(100.0, 80.0)
        .unwrap_or_else(|refused| panic!("{border}: {refused}"))
        .expect("laid out");
    let capture = host
        .capture_portable()
        .unwrap_or_else(|refused| panic!("{border}: {refused:?}"));
    let in_a_browser = CheckedCapture::new(capture)
        .and_then(|capture| capture.translate())
        .unwrap_or_else(|refused| panic!("{border}: {refused:?}"));
    [on_the_desktop.scene, in_a_browser.scene]
        .map(|scene| hit_test_topmost(&scene, [20.0, 0.5]).is_some())
}

#[test]
fn a_border_the_renderer_cannot_draw_does_not_stop_the_window() {
    assert_eq!(top_edge_painted("border:5px none"), [false; 2]);
    for border in [
        "border:5px double",
        "border:3px ridge",
        "border:3px inset",
        "border:3px outset",
        "border-top:1px dashed",
        "border:2px dotted;border-left-width:4px",
    ] {
        assert_eq!(top_edge_painted(border), [true; 2], "{border}");
    }
}
