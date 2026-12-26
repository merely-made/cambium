//! What the host does with the pointer, the wheel and requests from outside while a dialog is
//! open, and how content that shows on hover comes and goes with the time.
use super::*;
use crate::{
    A11yAction, A11yDispatch, A11yRejection, A11yRequest, HostPointer, HostTree as _, IdlePolicy,
};
use cambium::scope_navigation::{ScopeCommand, ScopeControls, ScopeDirection, scope_controls};
use cambium::{
    AnyView, FocusScope, GenetCtx, GenetElement, HoverContent, HoverDelays, button, el,
    focus_scope, on_hover_content,
};
use layout_dom_api::LayoutDom as _;
use std::{cell::RefCell, rc::Rc, sync::Arc};

const SHEET: &str = "main { position: relative; width: 300px; height: 200px } \
     main > * { position: absolute; left: 0; width: 100px } \
     button { display: block; width: 100px; height: 20px; padding: 0; border: 0 } \
     button:hover { height: 24px } [role=tooltip] { height: 16px } \
     #list { top: 60px; height: 40px; overflow-y: auto } #list p { height: 400px; margin: 0 } \
     [role=dialog] { top: 120px; height: 40px }";

#[derive(Default)]
struct App {
    saved: u32,
    tip: bool,
    asking: bool,
    /// The list has gone, and the button with the tip stands in its place.
    moved: bool,
    hint: Option<ScopeDirection>,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Logic = fn(&App) -> Child;
type TestHost = Host<App, Logic, Child>;

fn view(app: &App) -> Child {
    let tip = app.tip.then(|| {
        el("div", "Keeps a copy")
            .attr("role", "tooltip")
            .attr("id", "tip")
    });
    let save = button("Save", |app: &mut App, _| app.saved += 1).attr("id", "save");
    let save = on_hover_content(
        el("div", (save, tip)).attr("style", if app.moved { "top: 60px" } else { "top: 0" }),
        |app: &mut App, content: HoverContent| app.tip = content.shown,
    );
    let list = (!app.moved).then(|| el("div", el("p", "Long")).attr("id", "list"));
    let ask = button("Delete", |app: &mut App, _| app.asking = true).attr("id", "ask");
    let ask = el("div", ask).attr("style", "top: 160px");
    let dialog = app.asking.then(|| {
        let close = button("Close", |app: &mut App, _| app.asking = false).attr("id", "close");
        let dialog = el("div", close).attr("role", "dialog").attr("id", "dialog");
        focus_scope(dialog.attr("aria-label", "Sure?"), FocusScope::modal())
    });
    Box::new(el("main", (save, list, ask, dialog)))
}

/// A control of Cambium's own with a hint, looking as it does in an app.
fn trail(app: &App) -> Child {
    let controls = ScopeControls::<String> {
        up: Some("The set around it".into()),
        hint: app.hint,
        ..Default::default()
    };
    let hear = |app: &mut App, command: ScopeCommand<()>| {
        if let ScopeCommand::Hint(hint) = command {
            app.hint = hint;
        }
    };
    Box::new(el("main", scope_controls(controls, hear)))
}

fn open() -> TestHost {
    open_with(view, SHEET)
}

fn open_with(view: Logic, sheet: &str) -> TestHost {
    let mut state: crate::HostState<App, Logic, Child> = crate::HostState::new();
    state.shared.sheet = sheet.into();
    state.runner = Some(crate::Runner::new(
        Rc::new(RefCell::new(crate::ScriptedDom::new())),
        view,
        App::default(),
    ));
    let wake = crate::HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let hooks = crate::HostHooks::inert();
    let mut host = Host::new(crate::HostOptions::default(), None, hooks, state, wake);
    host.relayout(300.0, 200.0);
    host
}

impl TestHost {
    fn app(&self) -> &App {
        self.s.runner.as_ref().unwrap().state()
    }

    fn change(&mut self, change: impl FnOnce(&mut App)) {
        self.s.runner.as_mut().unwrap().update(change);
        self.frame();
    }

    fn frame(&mut self) {
        self.relayout(300.0, 200.0);
        if self.focus_style_is_stale() {
            self.hover();
        }
    }

    fn find(&self, id: &str) -> Option<NodeId> {
        let runner = self.s.runner.as_ref()?;
        let dom = runner.dom();
        let dom = dom.borrow();
        let window = crate::WindowDom::new(&dom, runner.mount());
        window
            .members()
            .map(crate::window_dom::WindowMember::node)
            .find(|node| window.attribute(*node, &Default::default(), &"id".into()) == Some(id))
    }

    fn height(&self, id: &str) -> f32 {
        self.place(self.find(id).unwrap())[3]
    }

    fn place(&self, node: NodeId) -> [f32; 4] {
        let runner = self.s.runner.as_ref().unwrap();
        let dom = runner.dom();
        let dom = dom.borrow();
        let window = crate::WindowDom::new(&dom, runner.mount());
        let layout = self.s.layout.as_ref().unwrap();
        layout.painted_rect(&window, node).unwrap().into()
    }

    /// Puts the pointer on the first element of a class.
    fn point_at(&mut self, class: &str) {
        let runner = self.s.runner.as_ref().unwrap();
        let node = runner.dom().borrow().all_with_class(runner.mount(), class)[0];
        let [x, y, width, height] = self.place(node);
        self.pointer_moved(x + width / 2.0, y + height / 2.0);
    }

    fn scrolled(&self) -> f32 {
        let layout = self.s.layout.as_ref().unwrap();
        let list = self.find("list").unwrap();
        layout.element_scroll().get(&list).map_or(0.0, |(_, y)| *y)
    }

    /// The names in the tree that assistive technology gets, and whether each is modal.
    fn read(&self) -> Vec<(String, bool)> {
        let runner = self.s.runner.as_ref().unwrap();
        let dom = runner.dom();
        let dom = dom.borrow();
        let window = crate::WindowDom::new(&dom, runner.mount());
        let layout = self.s.layout.as_ref().unwrap();
        let focus = runner.focus().map(|node| window.opaque_id(node));
        let shared = &self.s.shared;
        let tree =
            crate::project_semantics(&window, layout, &shared.leaves, &shared.producers, focus);
        let named =
            |(_, node): &(_, accesskit::Node)| Some((node.label()?.to_owned(), node.is_modal()));
        tree.tree.nodes.iter().filter_map(named).collect()
    }
}

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

#[test]
fn what_lies_behind_a_dialog_hears_nothing() {
    let mut host = open();
    host.pointer_moved(10.0, 10.0);
    host.press();
    host.release();
    assert_eq!((host.app().saved, host.height("save")), (1, 24.0));
    host.pointer_moved(10.0, 70.0);
    host.wheel(0.0, 30.0);
    assert_eq!(host.scrolled(), 30.0);

    host.pointer_moved(10.0, 10.0);
    host.change(|app| app.asking = true);
    assert_eq!(
        host.height("save"),
        20.0,
        "it looks at rest, with the pointer still on it"
    );
    host.press();
    host.release();
    assert_eq!(host.app().saved, 1);
    let outcome = host.s.runner.as_ref().unwrap().outcome();
    assert_eq!(outcome, cambium::DispatchOutcome::Refused);
    host.pointer_moved(10.0, 70.0);
    host.wheel(0.0, 30.0);
    assert_eq!(host.scrolled(), 30.0);
    host.pointer_moved(10.0, 130.0);
    host.wheel(0.0, 30.0);
    assert_eq!((host.scrolled(), host.height("close")), (30.0, 24.0));

    host.press();
    host.release();
    host.frame();
    assert!(!host.app().asking);
    host.pointer_moved(10.0, 70.0);
    host.wheel(0.0, 30.0);
    assert_eq!(host.scrolled(), 60.0);
}

#[test]
fn the_window_does_not_scroll_under_a_dialog() {
    let mut host = open();
    host.s.shared.sheet.push_str("main { height: 900px }");
    host.s.shared.sheet_generation += 1;
    host.frame();
    let scrolled = |host: &TestHost| host.s.layout.as_ref().unwrap().viewport_scroll().1;
    host.pointer_moved(200.0, 10.0);
    host.wheel(0.0, 40.0);
    assert_eq!(scrolled(&host), 40.0);
    host.change(|app| app.asking = true);
    host.wheel(0.0, 40.0);
    assert_eq!(scrolled(&host), 40.0);
}

#[test]
fn only_an_open_dialog_is_read_out() {
    let mut host = open();
    let names = |host: &TestHost| -> Vec<String> {
        host.read().into_iter().map(|(name, _)| name).collect()
    };
    let all = names(&host);
    assert_eq!(all, ["Save", "Long", "Delete"]);
    host.change(|app| app.asking = true);
    assert_eq!(
        host.read(),
        [("Close".to_owned(), false), ("Sure?".to_owned(), true)]
    );
    host.change(|app| app.asking = false);
    assert_eq!(names(&host), all);
}

#[test]
fn a_request_for_what_has_gone_behind_a_dialog_is_refused() {
    let mut host = open();
    let [save, ask] = ["save", "ask"].map(|id| host.find(id).unwrap());
    let said = host.apply_a11y_requests(&[
        A11yRequest::node(A11yAction::Click, ask),
        A11yRequest::node(A11yAction::Click, save),
        A11yRequest::node(A11yAction::Focus, save),
    ]);
    let absent = A11yDispatch::Rejected(A11yRejection::TargetAbsent);
    assert_eq!(said, [A11yDispatch::Handled, absent, absent]);
    assert_eq!(host.app().saved, 0);
}

#[test]
fn a_tip_waits_for_the_pointer_to_rest() {
    let mut host = open();
    let start = Instant::now();
    assert_eq!(
        host.run_wakes(start),
        None,
        "nobody has moved the pointer yet"
    );
    host.pointer_moved(10.0, 10.0);
    assert_eq!(host.run_wakes(start), Some(ms(500)));
    assert_eq!(host.run_wakes(start + ms(499)), Some(ms(1)));
    assert!(!host.app().tip);
    assert_eq!(host.run_wakes(start + ms(500)), None);
    assert!(host.app().tip);

    host.frame();
    host.pointer_moved(10.0, 28.0);
    assert_eq!(
        host.run_wakes(start + ms(900)),
        None,
        "it stays while the pointer is on the tip"
    );
    host.pointer_moved(200.0, 150.0);
    assert_eq!(host.run_wakes(start + ms(1000)), Some(ms(300)));
    host.run_wakes(start + ms(1300));
    assert!(!host.app().tip);
}

#[test]
fn the_pointer_can_go_onto_a_hint_and_stay_there() {
    let mut host = open_with(trail, cambium::SHELL_CSS);
    let start = Instant::now();
    host.point_at("scope-up");
    host.run_wakes(start);
    host.run_wakes(start + ms(500));
    assert_eq!(host.app().hint, Some(ScopeDirection::Up));

    host.frame();
    host.point_at("scope-tooltip");
    assert_eq!(host.run_wakes(start + ms(900)), None);
    assert_eq!(host.app().hint, Some(ScopeDirection::Up));
}

#[test]
fn a_tip_goes_when_the_pointer_leaves_the_window() {
    let mut host = open();
    let start = Instant::now();
    host.pointer_moved(10.0, 10.0);
    host.run_wakes(start);
    host.run_wakes(start + ms(500));
    host.frame();
    assert_eq!((host.app().tip, host.height("save")), (true, 24.0));

    host.pointer_left();
    assert_eq!(
        host.height("save"),
        20.0,
        "nothing looks as if the pointer were on it"
    );
    assert_eq!(host.run_wakes(start + ms(600)), Some(ms(300)));
    host.frame();
    assert_eq!(host.run_wakes(start + ms(900)), None);
    assert!(!host.app().tip);
    host.click();
    assert_eq!(host.app().saved, 0, "a press without a place hits nothing");
}

#[test]
fn a_press_that_a_dialog_came_over_clicks_nothing() {
    let mut host = open();
    host.pointer_moved(10.0, 10.0);
    host.press();
    host.change(|app| app.asking = true);
    host.release();
    assert_eq!(host.app().saved, 0);
    let outcome = host.s.runner.as_ref().unwrap().outcome();
    assert_eq!(outcome, cambium::DispatchOutcome::Refused);
}

#[test]
fn a_script_presses_while_the_persons_pointer_is_elsewhere() {
    let mut host = open();
    let start = Instant::now();
    host.pointer_moved(200.0, 150.0);
    host.pointer_left();
    let press = [
        HostPointer::Press(10.0, 10.0),
        HostPointer::Release(10.0, 10.0),
    ];
    host.s.pending_pointer.extend(press);
    host.drain_pointer();
    assert_eq!(host.app().saved, 1);
    assert_eq!(host.run_wakes(start), None, "no tip comes for it");
}

#[test]
fn what_comes_under_a_resting_pointer_shows_its_tip() {
    let mut host = open();
    let start = Instant::now();
    host.pointer_moved(10.0, 70.0);
    assert_eq!(host.run_wakes(start), None);
    host.change(|app| app.moved = true);
    assert_eq!(host.run_wakes(start), Some(ms(500)));
    host.change(|app| app.moved = false);
    assert_eq!(
        host.run_wakes(start + ms(500)),
        None,
        "it had moved away again by then"
    );
    assert!(!host.app().tip);
}

#[test]
fn the_host_sleeps_until_a_tip_is_due() {
    let mut host = open();
    let start = Instant::now();
    assert_eq!(host.idle_policy(start), IdlePolicy::Wait);
    let delays = HoverDelays {
        show: ms(40),
        hide: ms(0),
        ..HoverDelays::default()
    };
    host.s.runner.as_mut().unwrap().set_hover_delays(delays);
    host.pointer_moved(10.0, 10.0);
    assert_eq!(host.idle_policy(start), IdlePolicy::WakeAfter(ms(40)));
    let fading = IdlePolicy::Animate(ms(33));
    assert_eq!(IdlePolicy::WakeAfter(ms(40)).sooner(fading), fading);
    assert_eq!(
        fading.sooner(IdlePolicy::WakeAfter(ms(5))),
        IdlePolicy::Animate(ms(5))
    );
    assert_eq!(host.idle_policy(start + ms(40)), IdlePolicy::Wait);
    assert!(host.app().tip);
}
