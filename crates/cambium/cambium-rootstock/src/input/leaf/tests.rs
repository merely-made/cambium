use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use cambium::{
    AnyView, GenetCtx, GenetElement, LeafSignal, PointerButton, custom_leaf, el, focusable,
    on_click, on_leaf, on_pointer,
};
use genet_scripted_dom::ScriptedDom;
use sprigging::{
    CancelReason, Leaf, LeafAction, LeafEvent, LeafInput, LeafPhase, PaintCx, Size, SizeHint,
};

use crate::{
    A11yAction, A11yDispatch, A11yRejection, A11yRequest, Host, HostHooks, HostOptions, HostState,
    HostWake, Key, KeyPress, NamedKey, Runner,
};

const DIAL: u64 = 7;
type Heard = (LeafPhase, Option<u32>);
type Built = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Make = fn(&App) -> Built;
type Shown = Host<App, Make, Built>;
type Log = Rc<RefCell<Vec<(LeafPhase, LeafInput)>>>;

#[derive(Default)]
struct App {
    heard: Vec<Heard>,
    clicks: u32,
    presses: u32,
    gone: bool,
    off: Option<&'static str>,
}

struct Dial {
    log: Log,
    takes: bool,
    count: u32,
    unbalanced: bool,
}

impl Leaf for Dial {
    fn measure(&mut self, _known: SizeHint, _available: SizeHint) -> Size {
        Size {
            width: 80.0,
            height: 40.0,
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if self.unbalanced {
            cx.pop_clip();
        }
    }

    fn event(&mut self, event: &LeafEvent) -> Option<LeafAction> {
        self.log
            .borrow_mut()
            .push((event.phase, event.input.clone()));
        if !self.takes {
            return None;
        }
        if event.phase == LeafPhase::Begin {
            event.request_capture();
            return None;
        }
        self.count += 1;
        Some(LeafAction::new(self.count))
    }

    fn accessibility(&self, node: &mut accesskit::Node) {
        node.set_role(accesskit::Role::Slider);
        node.add_action(accesskit::Action::Increment);
        node.add_action(accesskit::Action::Decrement);
    }

    fn paint_dirty(&self) -> bool {
        false
    }
}

fn view(app: &App) -> Built {
    if app.gone {
        return Box::new(el::<_, App, ()>("main", "gone"));
    }
    let leaf = on_leaf(
        focusable(custom_leaf::<App, ()>(DIAL, 80, 40)),
        |app: &mut App, signal: LeafSignal| {
            app.heard.push((signal.phase, signal.get().copied()));
        },
    );
    let mut held = el("div", leaf).attr("style", "display:block; width:80px; height:40px;");
    if let Some(name) = app.off {
        held = held.attr(name, "true");
    }
    Box::new(el(
        "main",
        on_pointer(
            on_click(held, |app: &mut App, _| app.clicks += 1),
            |app: &mut App, _| app.presses += 1,
        ),
    ))
}

fn dial(log: &Log, takes: bool) -> Box<dyn Leaf> {
    Box::new(Dial {
        log: log.clone(),
        takes,
        count: 0,
        unbalanced: false,
    })
}

fn host(make: Make, takes: bool) -> (Shown, Log) {
    let log = Log::default();
    let mut held: HostState<App, Make, Built> = HostState::new();
    held.shared.sheet = "main { display:block; }".into();
    held.shared.leaves.insert(DIAL, dial(&log, takes));
    held.runner = Some(Runner::new(
        Rc::new(RefCell::new(ScriptedDom::new())),
        make,
        App::default(),
    ));
    let wake = HostWake::new(held.wake_pending.clone(), Arc::new(|| {}));
    let mut host = Host::new(HostOptions::default(), None, HostHooks::inert(), held, wake);
    host.relayout(400.0, 300.0);
    (host, log)
}

fn phases(log: &Log) -> Vec<LeafPhase> {
    log.borrow_mut().drain(..).map(|(phase, _)| phase).collect()
}

fn heard(host: &mut Shown) -> Vec<Heard> {
    let mut heard = Vec::new();
    let runner = host.s.runner.as_mut().unwrap();
    runner.update(|app| heard = std::mem::take(&mut app.heard));
    heard
}

fn change(host: &mut Shown, change: impl FnOnce(&mut App)) {
    host.s.runner.as_mut().unwrap().update(change);
    host.relayout(400.0, 300.0);
}

fn press(host: &mut Shown) {
    host.pointer_moved(10.0, 20.0);
    host.press();
}

#[test]
fn a_drag_is_one_interaction_from_press_to_release() {
    use LeafPhase::{Begin, Commit, Update};
    let (mut host, log) = host(view, true);
    press(&mut host);
    host.pointer_moved(30.0, 25.0);
    host.pointer_moved(200.0, 290.0);
    host.pointer_press(PointerButton::Secondary);
    host.release_button(PointerButton::Secondary);
    host.release();
    let last = log.borrow().last().cloned().unwrap().1;
    let LeafInput::Pointer { local, .. } = last else {
        panic!("a release has a place");
    };
    assert_eq!(local, (200.0, 290.0), "outside the leaf, still its own");
    assert_eq!(phases(&log), [Begin, Update, Update, Commit]);
    assert_eq!(
        heard(&mut host),
        [(Update, Some(1)), (Update, Some(2)), (Commit, Some(3))]
    );
    host.pointer_moved(12.0, 20.0);
    host.release();
    assert!(phases(&log).is_empty() && heard(&mut host).is_empty());
    let app = host.s.runner.as_ref().unwrap().state();
    assert_eq!((app.clicks, app.presses), (0, 0));
    assert!(host.s.runner.as_ref().unwrap().focus().is_some());
}

#[test]
fn a_leaf_that_lets_a_press_go_leaves_it_to_the_element() {
    let (mut host, log) = host(view, false);
    press(&mut host);
    host.pointer_moved(30.0, 25.0);
    host.release();
    assert_eq!(phases(&log), [LeafPhase::Begin]);
    let app = host.s.runner.as_ref().unwrap().state();
    assert_eq!(app.clicks, 1);
    assert!(app.presses >= 2);
}

#[test]
fn a_leaf_nobody_listens_to_hears_nothing() {
    fn quiet(_: &App) -> Built {
        Box::new(el("main", custom_leaf::<App, ()>(DIAL, 80, 40)))
    }
    let (mut host, log) = host(quiet, true);
    press(&mut host);
    host.release();
    host.wheel(0.0, 10.0);
    assert!(phases(&log).is_empty());
}

#[test]
fn losing_the_pointer_or_escape_cancels_once() {
    type Lose = fn(&mut Shown);
    let ways: [(Lose, CancelReason); 2] = [
        (|host| host.cancel_pointer(), CancelReason::CaptureLost),
        (
            |host| host.key(&KeyPress::new(Key::Named(NamedKey::Escape))),
            CancelReason::Escape,
        ),
    ];
    for (lose, reason) in ways {
        let (mut host, log) = host(view, true);
        press(&mut host);
        host.pointer_moved(30.0, 25.0);
        phases(&log);
        heard(&mut host);
        let id = host.s.pointer_id;
        assert!(host.holds_pointer(id) && !host.holds_pointer(id + 1));
        lose(&mut host);
        assert!(!host.holds_pointer(id));
        assert_eq!(phases(&log), [LeafPhase::Cancel(reason)]);
        assert_eq!(heard(&mut host), [(LeafPhase::Cancel(reason), Some(2))]);
        host.pointer_moved(40.0, 25.0);
        host.release();
        host.cancel_pointer();
        assert!(phases(&log).is_empty() && heard(&mut host).is_empty());
    }
}

#[test]
fn a_replaced_leaf_gets_none_of_the_old_gesture() {
    let (mut host, old) = host(view, true);
    press(&mut host);
    host.pointer_moved(30.0, 25.0);
    phases(&old);
    heard(&mut host);
    let new = Log::default();
    host.s.shared.leaves.insert(DIAL, dial(&new, true));
    host.pointer_moved(40.0, 25.0);
    let cancelled = LeafPhase::Cancel(CancelReason::Replaced);
    assert_eq!(heard(&mut host), [(cancelled, None)]);
    host.pointer_moved(50.0, 25.0);
    host.release();
    assert!(phases(&old).is_empty() && phases(&new).is_empty());
    assert!(heard(&mut host).is_empty());
}

#[test]
fn a_leaf_taken_away_or_blocked_is_told_once() {
    type Take = fn(&mut App);
    let ways: [(Take, CancelReason, bool); 3] = [
        (|app| app.gone = true, CancelReason::Replaced, false),
        (|app| app.off = Some("inert"), CancelReason::Blocked, true),
        (
            |app| app.off = Some("aria-disabled"),
            CancelReason::Blocked,
            true,
        ),
    ];
    for (take, reason, hears) in ways {
        let (mut host, log) = host(view, true);
        press(&mut host);
        host.pointer_moved(30.0, 25.0);
        phases(&log);
        heard(&mut host);
        change(&mut host, take);
        host.pointer_moved(40.0, 25.0);
        host.release();
        assert_eq!(phases(&log), [LeafPhase::Cancel(reason)]);
        let told = [(LeafPhase::Cancel(reason), Some(2))];
        assert_eq!(heard(&mut host), if hears { &told[..] } else { &[] });
        press(&mut host);
        assert!(phases(&log).is_empty(), "a blocked leaf starts nothing");
    }
}

#[test]
fn keys_and_a_reader_reach_a_focused_leaf_without_a_pointer() {
    let (mut host, log) = host(view, true);
    let node = host.s.runner.as_ref().unwrap().focusables()[0];
    host.s.runner.as_mut().unwrap().set_focus(Some(node));
    host.key(&KeyPress::new(Key::Named(NamedKey::ArrowUp)));
    let (phase, input) = log.borrow_mut().pop().unwrap();
    assert_eq!(phase, LeafPhase::Commit);
    assert!(matches!(input, LeafInput::Key { .. }));
    assert_eq!(heard(&mut host), [(LeafPhase::Commit, Some(1))]);

    let step = A11yRequest::node(A11yAction::Increment, node);
    let said = host.apply_a11y_requests(std::slice::from_ref(&step));
    assert_eq!(said, [A11yDispatch::Handled]);
    let (_, input) = log.borrow_mut().pop().unwrap();
    assert!(matches!(
        input,
        LeafInput::Semantic {
            action: accesskit::Action::Increment,
            data: None
        }
    ));
    assert_eq!(heard(&mut host), [(LeafPhase::Commit, Some(2))]);

    host.key(&KeyPress::new(Key::Named(NamedKey::Tab)));
    assert!(phases(&log).is_empty(), "Tab always leaves");
    change(&mut host, |app| app.off = Some("aria-disabled"));
    let said = host.apply_a11y_requests(&[step]);
    assert_eq!(said, [A11yDispatch::Rejected(A11yRejection::Disabled)]);
    assert!(phases(&log).is_empty());
}

#[test]
fn a_leaf_offers_steps_only_when_something_takes_them() {
    fn quiet(_: &App) -> Built {
        Box::new(el("main", focusable(custom_leaf::<App, ()>(DIAL, 80, 40))))
    }
    for (make, result) in [
        (view as Make, A11yDispatch::Handled),
        (
            quiet as Make,
            A11yDispatch::Rejected(A11yRejection::Unsupported),
        ),
    ] {
        let (mut host, _) = host(make, true);
        let node = host.s.runner.as_ref().unwrap().focusables()[0];
        let step = A11yRequest::node(A11yAction::Increment, node);
        assert_eq!(host.apply_a11y_requests(&[step]), [result]);
    }
}

#[test]
fn an_unbalanced_leaf_is_left_out_of_the_frame() {
    let (mut host, log) = host(view, true);
    let mut broken = Dial {
        log,
        takes: true,
        count: 0,
        unbalanced: true,
    };
    broken.unbalanced = true;
    host.s.shared.leaves.insert(DIAL, Box::new(broken));
    host.relayout(400.0, 300.0);
    let refused = host.s.shared.rendered.refused();
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].key, DIAL);
    assert!(refused[0].leaf.ends_with("Dial"));
    assert!(host.s.shared.rendered.get(DIAL).unwrap().is_empty());
}
