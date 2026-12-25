use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use genet_scripted_dom::NodeId;
use meristem::View;
use sprigging::{CancelReason, LeafInput, LeafModifiers, LeafRegistry, Size};
use surface_api::{SurfaceAvailability, SurfaceDescriptor};

use crate::{
    LeafGesture, LeafHost, LeafPlace, LeafSignal, LeafTarget, OperationKind, PointerButton, leaf_target,
    DetailSection, DomHandle, FocusExit, GenetAppRunner, GenetCtx, GenetElement, HoverEvent,
    KeyEvent, PointerClick, PointerEvent, WheelEvent,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceEffect {
    Redraw,
    FocusExit(FocusExit),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceViewport {
    pub width: f32,
    pub height: f32,
    pub scale_factor: f32,
}

#[derive(Clone, Debug)]
pub enum ResolvedSurfaceEvent {
    Click { target: NodeId, event: PointerClick },
    Key(KeyEvent),
    PointerDown { target: NodeId, event: PointerEvent },
    PointerMove(PointerEvent),
    PointerUp(PointerEvent),
    Hover { target: NodeId, event: HoverEvent },
    Wheel { target: NodeId, event: WheelEvent },
}

/// What a leaf inside a surface can hear. The host resolves the leaf and the place in its box.
#[derive(Clone, Debug)]
pub enum SurfaceLeafEvent {
    Press {
        node: NodeId,
        button: PointerButton,
        modifiers: LeafModifiers,
        place: LeafPlace,
    },
    Move {
        modifiers: LeafModifiers,
        place: Option<LeafPlace>,
    },
    Release {
        button: PointerButton,
        modifiers: LeafModifiers,
        place: Option<LeafPlace>,
    },
    Key {
        event: KeyEvent,
        size: Size,
    },
    /// A wheel turn or an assistive request.
    Once {
        node: NodeId,
        input: LeafInput,
        size: Size,
    },
    Cancel(CancelReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceRecord {
    pub id: Option<String>,
    pub title: String,
    pub sections: Vec<DetailSection>,
}

mod actions;
pub use actions::{
    SurfaceActionChoice, SurfaceActionField, SurfaceActionInput, SurfaceActionOffer,
    SurfaceActionSubmission, SurfaceActions,
};

mod controls;
pub use controls::{
    STALE_CONTROLS, SurfaceControl, SurfaceControlKind, SurfaceControlOption,
    SurfaceControlSubmission, SurfaceControlValue, SurfaceControls,
};

mod contained;

mod search;
pub use search::{
    STALE_SEARCH, SurfaceSearch, SurfaceSearchActivation, SurfaceSearchQuery, SurfaceSearchRow,
    SurfaceSearchRows,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MereFocus {
    pub domain: String,
    pub mere_id: Option<String>,
    pub graph: Option<String>,
}

pub trait RetainedSurfaceSession {
    fn mere_focus(&self) -> Option<MereFocus> {
        None
    }

    fn descriptor(&self) -> &SurfaceDescriptor;
    fn availability(&self) -> SurfaceAvailability;
    fn dom(&self) -> DomHandle;
    fn root(&self) -> NodeId;
    fn focus(&self) -> Option<NodeId>;
    fn set_focus(&mut self, node: Option<NodeId>) -> Vec<SurfaceEffect>;
    fn focus_traverse(&mut self, forward: bool) -> Vec<SurfaceEffect>;
    fn focusables(&self) -> Vec<NodeId>;
    fn pointer_capture(&self) -> Option<NodeId>;
    fn pointer_target(&self, hit: NodeId) -> Option<NodeId>;
    fn hover_target(&self, hit: NodeId) -> Option<NodeId>;
    fn wheel_target(&self, hit: NodeId) -> Option<NodeId>;
    fn sync_viewport(&mut self, viewport: SurfaceViewport) -> Vec<SurfaceEffect>;
    fn dispatch(&mut self, event: ResolvedSurfaceEvent) -> Vec<SurfaceEffect>;

    fn poll(&mut self) -> Vec<SurfaceEffect> {
        Vec::new()
    }

    fn set_focus_exits(&mut self, exits: bool) -> bool {
        let _ = exits;
        false
    }

    fn leaves(&mut self) -> Option<&mut LeafRegistry<u64>> {
        None
    }

    /// The leaves as they stand, to describe them without painting.
    fn shown_leaves(&self) -> Option<&LeafRegistry<u64>> {
        None
    }

    /// The leaf that holds the pointer.
    fn held_leaf(&self) -> Option<NodeId> {
        None
    }

    /// Asked before `dispatch`. `None` when no leaf took it.
    fn dispatch_leaf(&mut self, _event: SurfaceLeafEvent) -> Option<Vec<SurfaceEffect>> {
        None
    }

    fn published_record(&self) -> Option<SurfaceRecord> {
        None
    }

    fn published_actions(&self) -> Option<SurfaceActions> {
        None
    }

    fn submit_action(&mut self, _submission: SurfaceActionSubmission) -> Result<(), String> {
        Err("This surface does not accept record actions.".into())
    }

    fn published_controls(&self) -> Option<SurfaceControls> {
        None
    }

    fn submit_control(&mut self, _submission: SurfaceControlSubmission) -> Result<(), String> {
        Err("This surface does not accept controls.".into())
    }

    fn published_search(&self) -> Option<SurfaceSearch> {
        None
    }

    fn search(&mut self, _query: SurfaceSearchQuery) -> Result<SurfaceSearchRows, String> {
        Err("This surface offers no search.".into())
    }

    fn activate_search_row(&mut self, _activation: SurfaceSearchActivation) -> Result<(), String> {
        Err("This surface offers no search.".into())
    }
}

mod runner;
pub use runner::RunnerSurfaceSession;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionFailure {
    pub call: &'static str,
    pub message: Option<String>,
}

pub struct ContainedSession<S> {
    session: S,
    descriptor: SurfaceDescriptor,
    dom: RefCell<DomHandle>,
    root: RefCell<NodeId>,
    failure: RefCell<Option<SessionFailure>>,
}

impl<S: RetainedSurfaceSession> ContainedSession<S> {
    pub fn new(session: S) -> Self {
        Self {
            descriptor: session.descriptor().clone(),
            dom: RefCell::new(session.dom()),
            root: RefCell::new(session.root()),
            failure: RefCell::new(None),
            session,
        }
    }

    pub fn failure(&self) -> Option<SessionFailure> {
        self.failure.borrow().clone()
    }

    fn failed(&self) -> bool {
        self.failure.borrow().is_some()
    }

    fn record(&self, call: &'static str, payload: Box<dyn std::any::Any + Send>) {
        let message = payload
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned());
        *self.failure.borrow_mut() = Some(SessionFailure { call, message });
    }

    fn read<T>(&self, call: &'static str, inert: T, ask: impl FnOnce(&S) -> T) -> T {
        if self.failed() {
            return inert;
        }
        match catch_unwind(AssertUnwindSafe(|| ask(&self.session))) {
            Ok(value) => value,
            Err(payload) => {
                self.record(call, payload);
                inert
            },
        }
    }

    fn drive(
        &mut self,
        call: &'static str,
        act: impl FnOnce(&mut S) -> Vec<SurfaceEffect>,
    ) -> Vec<SurfaceEffect> {
        if self.failed() {
            return Vec::new();
        }
        match catch_unwind(AssertUnwindSafe(|| act(&mut self.session))) {
            Ok(effects) => effects,
            Err(payload) => {
                self.record(call, payload);
                vec![SurfaceEffect::Redraw]
            },
        }
    }
}

#[cfg(test)]
#[path = "surface/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "surface/leaf_tests.rs"]
mod leaf_tests;
