//! Where a page scrolls to when the focus moves.
use super::*;
use crate::HostTree as _;
use cambium::{
    AnyView, FocusScope, GenetCtx, GenetElement, InitialFocus, button, el, focus_scope,
    request_focus,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};

const SHEET: &str = "button { display: block; width: 100px; height: 20px; padding: 0; border: 0 } \
     #text { height: 300px }";

/// Five buttons, a text three windows tall, and five more buttons.
#[derive(Default)]
struct App {
    asked_for: Option<usize>,
    asking: bool,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Logic = fn(&App) -> Child;
type TestHost = Host<App, Logic, Child>;

fn view(app: &App) -> Child {
    let button = |at: usize| {
        let press = |app: &mut App, _: cambium::PointerClick| app.asked_for = Some(9);
        request_focus(
            button(format!("{at}"), press).attr("id", format!("at{at}")),
            app.asked_for == Some(at),
        )
    };
    let text = el("div", "Text").attr("tabindex", "0").attr("id", "text");
    let last = el("div", (5..10).map(button).collect::<Vec<_>>());
    let scope = FocusScope::modal().with_initial(InitialFocus::Requested);
    Box::new(el(
        "main",
        (
            (0..5).map(button).collect::<Vec<_>>(),
            text,
            focus_scope(last, app.asking.then_some(scope)),
        ),
    ))
}

fn open() -> TestHost {
    let mut state: crate::HostState<App, Logic, Child> = crate::HostState::new();
    state.shared.sheet = SHEET.into();
    state.runner = Some(crate::Runner::new(
        Rc::new(RefCell::new(crate::ScriptedDom::new())),
        view as Logic,
        App::default(),
    ));
    let wake = crate::HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let hooks = crate::HostHooks::inert();
    let mut host = Host::new(crate::HostOptions::default(), None, hooks, state, wake);
    host.relayout(100.0, 100.0);
    host
}

impl TestHost {
    fn change(&mut self, change: impl FnOnce(&mut App)) -> f32 {
        self.s.runner.as_mut().unwrap().update(change);
        self.scrolled()
    }

    fn scrolled(&mut self) -> f32 {
        self.relayout(100.0, 100.0);
        self.s.layout.as_ref().unwrap().viewport_scroll().1
    }

    fn place_at(&mut self, y: f32) {
        self.s
            .layout
            .as_mut()
            .unwrap()
            .set_viewport_scroll((0.0, y));
        assert_eq!(self.scrolled(), y);
    }

    fn give(&mut self, id: &str) -> f32 {
        let node = self.find(id);
        self.s.runner.as_mut().unwrap().set_focus(Some(node));
        self.scrolled()
    }

    fn find(&self, id: &str) -> NodeId {
        let runner = self.s.runner.as_ref().unwrap();
        let dom = runner.dom();
        let dom = dom.borrow();
        let window = crate::WindowDom::new(&dom, runner.mount());
        let mut nodes = window.members().map(crate::window_dom::WindowMember::node);
        let named =
            |node: &NodeId| window.attribute(*node, &Default::default(), &"id".into()) == Some(id);
        nodes.find(named).unwrap()
    }

    fn has(&self, id: &str) -> bool {
        self.s.runner.as_ref().unwrap().focus() == Some(self.find(id))
    }

    fn tab(&mut self, back: bool) -> f32 {
        let modifiers = crate::Modifiers {
            shift: back,
            ..Default::default()
        };
        self.key(&crate::KeyPress::named(crate::NamedKey::Tab).with_modifiers(modifiers));
        self.scrolled()
    }
}

#[test]
fn tab_brings_what_it_comes_to_into_view() {
    let mut host = open();
    for _ in 0..5 {
        assert_eq!(host.tab(false), 0.0);
    }
    assert!(host.has("at4"));
    host.place_at(400.0);
    assert_eq!(
        host.tab(true),
        60.0,
        "it comes in at the edge that is nearer"
    );
    host.place_at(0.0);
    assert_eq!(host.give("at7"), 360.0);
    assert_eq!(host.tab(false), 380.0);
    assert_eq!(host.tab(true), 380.0, "what is there already moves nothing");
}

#[test]
fn a_text_taller_than_the_window_stays_as_long_as_it_shows() {
    let mut host = open();
    for y in [50.0, 170.0, 350.0] {
        host.place_at(y);
        host.give("at0");
        host.place_at(y);
        assert_eq!(host.give("text"), y);
    }
    host.give("at0");
    assert_eq!(host.scrolled(), 0.0);
    assert_eq!(host.give("text"), 100.0, "its first line, as it was below");
    host.give("at9");
    host.place_at(400.0);
    assert_eq!(host.give("text"), 300.0, "its last line, as it was above");
}

#[test]
fn a_press_leaves_the_page_where_it_is() {
    let mut host = open();
    host.place_at(90.0);
    host.pointer_moved(10.0, 5.0);
    host.s.runner.as_mut().unwrap().update(|_| {});
    let target = host.find("at4");
    host.s.runner.as_mut().unwrap().note_press(target);
    assert!(host.has("at4"));
    assert_eq!(host.scrolled(), 90.0);

    host.click();
    host.release();
    assert!(host.has("at9"), "the button passes the focus on");
    assert_eq!(host.scrolled(), 400.0, "and what an app asks for is shown");
}

#[test]
fn a_dialog_shows_where_it_starts_and_closing_it_moves_nothing() {
    let mut host = open();
    host.give("at1");
    let asked = host.change(|app| {
        app.asking = true;
        app.asked_for = Some(8);
    });
    assert!(host.has("at8"));
    assert_eq!(asked, 380.0);
    assert_eq!(host.change(|app| app.asking = false), 380.0);
    assert!(host.has("at1"));
}

#[test]
fn what_an_app_scrolls_to_itself_decides() {
    let mut host = open();
    let node = host.find("at2");
    let request = crate::ScrollIntoView {
        node,
        align: crate::ScrollAlign::Start,
    };
    host.s.pending_scroll.push(request.into());
    assert_eq!(host.give("at9"), 40.0);
}
