use super::*;
use cambium::{AnyView, FocusScope, GenetCtx, GenetElement, button, el, focus_scope};
use cambium_rootstock::{Hook, Host, HostHooks, HostOptions, HostState, HostWake, Runner};
use genet_scripted_dom::ScriptedDom;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

#[test]
fn a_click_behind_a_dialog_is_refused_and_says_so() {
    type V = Box<dyn AnyView<u32, (), GenetCtx, GenetElement>>;
    fn view(_: &u32) -> V {
        let save = button("Save", |saved: &mut u32, _| *saved += 1);
        let close = button("Close", |saved: &mut u32, _| *saved += 10);
        Box::new(el(
            "main",
            (
                save.attr("class", "save"),
                focus_scope(el("div", close), FocusScope::modal()),
            ),
        ))
    }
    struct Saving;
    impl Product for Saving {
        type State = u32;
        type Logic = fn(&u32) -> V;
        type View = V;
        const KIND: &'static str = "dialog-test";
        const SURFACE: &'static str = "local";
        const LOG_PREFIX: &'static str = "dialog-test";
        fn sheet(&self) -> &str {
            "button { display: block; width: 80px; height: 30px; }"
        }
        fn snapshot(&self, _: &Ctx<'_, Self>, _: usize, _: f32) -> ProbeSnapshot {
            ProbeSnapshot::default()
        }
    }
    let lane = Lane::new(Saving, None, None, None, Rc::new(Cell::new(0)));
    let lane = Rc::new(RefCell::new(lane));
    let mut state: HostState<u32, fn(&u32) -> V, V> = HostState::new();
    state.shared.sheet = lane.borrow().product.sheet().into();
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    state.runner = Some(Runner::new(dom, view as fn(&u32) -> V, 0));
    let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let mut hooks = HostHooks::inert();
    let driving = lane.clone();
    hooks.after_frame = Box::new(move |ctx| {
        let mut lane = driving.borrow_mut();
        let mut probe = Probe {
            ctx,
            lane: &mut lane,
        };
        for save in [
            Selector::class("save"),
            Selector::role("button").containing("Save"),
        ] {
            assert!(probe.resolve(&save).is_none());
            assert_eq!(probe.click_target(&save), Some(false));
        }
        let close = Selector::role("button").containing("Close");
        assert_eq!(probe.click_target(&close), Some(true));
    });
    let mut host = Host::new(HostOptions::default(), None, hooks, state, wake);
    host.set_surface_size(200.0, 200.0);
    host.relayout(200.0, 200.0);
    host.with_ctx(Hook::AfterFrame);
    assert_eq!(*host.s.runner.as_ref().unwrap().state(), 10);
    let lane = lane.borrow();
    let misses = lane.misses.borrow();
    assert_eq!(misses.len(), 2);
    let says = |miss: &String| miss.ends_with("while a dialog is open");
    assert!(misses.iter().all(says), "{misses:?}");
}
