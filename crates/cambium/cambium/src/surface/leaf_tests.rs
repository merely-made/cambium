use std::rc::Rc;

use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;
use sprigging::{Dial, DialTurn, LeafPhase, LeafRegistry, Size};
use surface_api::{ProviderId, SourceKindId, SurfaceId, SurfaceSourceShape};

use super::*;
use crate::{Key, NamedKey, custom_leaf, el, focusable, on_leaf};

type Heard = Rc<RefCell<Vec<(LeafPhase, Option<DialTurn>)>>>;

#[derive(Default)]
struct App {
    dial: u64,
    off: bool,
    gone: bool,
    heard: Heard,
}

const SIZE: Size = Size {
    width: 100.0,
    height: 100.0,
};
const SAME: f32 = 10.0;
const OTHER_DIAL: f32 = 11.0;
const TURNED_OFF: f32 = 12.0;
const REMOVED: f32 = 13.0;

fn session() -> (Box<dyn RetainedSurfaceSession>, Heard, NodeId) {
    let app = App::default();
    let heard = app.heard.clone();
    let view = |app: &App| {
        let dial = custom_leaf::<App, ()>(app.dial, 100, 100)
            .attr("aria-disabled", if app.off { "true" } else { "false" });
        let dial = focusable(on_leaf(dial, |app: &mut App, signal: LeafSignal| {
            app.heard
                .borrow_mut()
                .push((signal.phase, signal.get().copied()));
        }));
        el::<_, App, ()>("section", (!app.gone).then_some(dial))
    };
    let mut leaves = LeafRegistry::new();
    for key in [0, 1] {
        leaves.insert(key, Box::new(Dial::new(vec![0.0, 1.0, 2.0], SIZE)) as _);
    }
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let session = RunnerSurfaceSession::new(
        SurfaceDescriptor {
            provider_id: ProviderId::from("example"),
            surface_id: SurfaceId::from("example.dial"),
            label: "Dial".into(),
            accepted_source: SurfaceSourceShape::One(SourceKindId::from("example.source")),
        },
        GenetAppRunner::new(dom.clone(), view, app),
        |_: &App| SurfaceAvailability::Available,
        |app: &mut App, viewport| {
            app.dial = u64::from(viewport.width == OTHER_DIAL);
            app.off = viewport.width == TURNED_OFF;
            app.gone = viewport.width == REMOVED;
        },
        |(): ()| Vec::new(),
    )
    .with_leaves(leaves);
    let root = session.root();
    let node = dom.borrow().dom_children(root).next().expect("the dial");
    let mut session: Box<dyn RetainedSurfaceSession> = Box::new(ContainedSession::new(session));
    show(session.as_mut(), SAME);
    (session, heard, node)
}

fn show(session: &mut dyn RetainedSurfaceSession, width: f32) {
    session.sync_viewport(SurfaceViewport {
        width,
        height: 100.0,
        scale_factor: 1.0,
    });
}

fn at(x: f32, y: f32) -> crate::LeafPlace {
    ((x, y), (100.0, 100.0))
}

fn press(session: &mut dyn RetainedSurfaceSession, node: NodeId) {
    let taken = session.dispatch_leaf(SurfaceLeafEvent::Press {
        node,
        button: PointerButton::Primary,
        modifiers: LeafModifiers::default(),
        place: at(10.0, 50.0),
    });
    assert!(taken.is_some(), "the dial takes the press");
}

fn turn(session: &mut dyn RetainedSurfaceSession) {
    session.dispatch_leaf(SurfaceLeafEvent::Move {
        modifiers: LeafModifiers::default(),
        place: Some(at(50.0, 0.0)),
    });
}

fn release(session: &mut dyn RetainedSurfaceSession) -> Option<Vec<SurfaceEffect>> {
    session.dispatch_leaf(SurfaceLeafEvent::Release {
        button: PointerButton::Primary,
        modifiers: LeafModifiers::default(),
        place: None,
    })
}

#[test]
fn a_drag_holds_the_pointer_focuses_the_leaf_and_commits_once() {
    let (mut session, heard, node) = session();
    press(session.as_mut(), node);
    assert_eq!(session.focus(), Some(node));
    assert_eq!(session.held_leaf(), Some(node));
    turn(session.as_mut());
    assert!(release(session.as_mut()).is_some());
    assert_eq!(session.held_leaf(), None);
    assert_eq!(
        *heard.borrow(),
        [
            (LeafPhase::Begin, Some(DialTurn::Held)),
            (LeafPhase::Update, Some(DialTurn::To(1))),
            (LeafPhase::Commit, Some(DialTurn::To(1))),
        ]
    );
    assert!(release(session.as_mut()).is_none(), "nothing is held now");
}

#[test]
fn a_replaced_disabled_or_removed_leaf_drops_its_drag() {
    for (width, reason) in [
        (OTHER_DIAL, CancelReason::Replaced),
        (TURNED_OFF, CancelReason::Blocked),
        (REMOVED, CancelReason::Replaced),
    ] {
        let (mut session, heard, node) = session();
        press(session.as_mut(), node);
        turn(session.as_mut());
        show(session.as_mut(), width);
        assert_eq!(session.held_leaf(), None);
        assert!(release(session.as_mut()).is_none());
        let heard = heard.borrow();
        assert!(!heard.iter().any(|(phase, _)| *phase == LeafPhase::Commit));
        if width != REMOVED {
            assert_eq!(heard.last(), Some(&(LeafPhase::Cancel(reason), None)));
        }
    }
}

#[test]
fn escape_ends_a_drag_and_other_keys_step_the_focused_leaf() {
    let (mut session, heard, node) = session();
    let key = |key| SurfaceLeafEvent::Key {
        event: KeyEvent::new(Key::Named(key)),
        size: SIZE,
    };
    assert!(session.dispatch_leaf(key(NamedKey::ArrowUp)).is_none());
    press(session.as_mut(), node);
    assert!(session.dispatch_leaf(key(NamedKey::Escape)).is_some());
    assert_eq!(
        heard.borrow().last(),
        Some(&(LeafPhase::Cancel(CancelReason::Escape), None))
    );
    assert!(session.dispatch_leaf(key(NamedKey::ArrowUp)).is_some());
    assert_eq!(
        heard.borrow().last(),
        Some(&(LeafPhase::Commit, Some(DialTurn::Up)))
    );
    assert!(session.dispatch_leaf(key(NamedKey::Escape)).is_none());
}

#[test]
fn an_assistive_request_reaches_the_leaf_without_the_focus() {
    let (mut session, heard, node) = session();
    let taken = session.dispatch_leaf(SurfaceLeafEvent::Once {
        node,
        input: LeafInput::Semantic {
            action: accesskit::Action::Decrement,
            data: None,
        },
        size: SIZE,
    });
    assert!(taken.is_some());
    assert_eq!(session.focus(), None);
    assert_eq!(*heard.borrow(), [(LeafPhase::Commit, Some(DialTurn::Down))]);
}
