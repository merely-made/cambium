use std::panic::{AssertUnwindSafe, catch_unwind};

use genet_scripted_dom::NodeId;
use surface_api::{SurfaceAvailability, SurfaceDescriptor, SurfaceUnavailableReason};
use sprigging::LeafRegistry;

use super::{
    ContainedSession, MereFocus, ResolvedSurfaceEvent, RetainedSurfaceSession,
    SurfaceActionSubmission, SurfaceActions, SurfaceControlSubmission, SurfaceControls,
    SurfaceEffect, SurfaceLeafEvent, SurfaceRecord, SurfaceSearch, SurfaceSearchActivation, SurfaceSearchQuery,
    SurfaceSearchRows, SurfaceViewport,
};
use crate::DomHandle;

impl<S: RetainedSurfaceSession> RetainedSurfaceSession for ContainedSession<S> {
    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }

    fn availability(&self) -> SurfaceAvailability {
        let unhealthy = SurfaceAvailability::Unavailable(SurfaceUnavailableReason::Unhealthy);
        self.read("availability", unhealthy, |session| session.availability())
    }

    fn dom(&self) -> DomHandle {
        let last = self.dom.borrow().clone();
        let dom = self.read("dom", last, |session| session.dom());
        *self.dom.borrow_mut() = dom.clone();
        dom
    }

    fn root(&self) -> NodeId {
        let last = *self.root.borrow();
        let root = self.read("root", last, |session| session.root());
        *self.root.borrow_mut() = root;
        root
    }

    fn focus(&self) -> Option<NodeId> {
        self.read("focus", None, |session| session.focus())
    }

    fn set_focus(&mut self, node: Option<NodeId>) -> Vec<SurfaceEffect> {
        self.drive("set_focus", |session| session.set_focus(node))
    }

    fn focus_traverse(&mut self, forward: bool) -> Vec<SurfaceEffect> {
        self.drive("focus_traverse", |session| session.focus_traverse(forward))
    }

    fn focusables(&self) -> Vec<NodeId> {
        self.read("focusables", Vec::new(), |session| session.focusables())
    }

    fn pointer_capture(&self) -> Option<NodeId> {
        self.read("pointer_capture", None, |session| session.pointer_capture())
    }

    fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        self.read("pointer_target", None, |session| {
            session.pointer_target(hit)
        })
    }

    fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        self.read("hover_target", None, |session| session.hover_target(hit))
    }

    fn wheel_target(&self, hit: NodeId) -> Option<NodeId> {
        self.read("wheel_target", None, |session| session.wheel_target(hit))
    }

    fn sync_viewport(&mut self, viewport: SurfaceViewport) -> Vec<SurfaceEffect> {
        self.drive("sync_viewport", |session| session.sync_viewport(viewport))
    }

    fn poll(&mut self) -> Vec<SurfaceEffect> {
        self.drive("poll", |session| session.poll())
    }

    fn dispatch(&mut self, event: ResolvedSurfaceEvent) -> Vec<SurfaceEffect> {
        self.drive("dispatch", |session| session.dispatch(event))
    }

    fn set_focus_exits(&mut self, exits: bool) -> bool {
        if self.failed() {
            return false;
        }
        match catch_unwind(AssertUnwindSafe(|| self.session.set_focus_exits(exits))) {
            Ok(honoured) => honoured,
            Err(payload) => {
                self.record("set_focus_exits", payload);
                false
            },
        }
    }

    fn leaves(&mut self) -> Option<&mut LeafRegistry<u64>> {
        if self.failed() {
            return None;
        }
        let session = &mut self.session;
        match catch_unwind(AssertUnwindSafe(move || session.leaves().is_some())) {
            Ok(true) => self.session.leaves(),
            Ok(false) => None,
            Err(payload) => {
                self.record("leaves", payload);
                None
            },
        }
    }

    fn shown_leaves(&self) -> Option<&LeafRegistry<u64>> {
        if self.failed() {
            return None;
        }
        match catch_unwind(AssertUnwindSafe(|| self.session.shown_leaves())) {
            Ok(leaves) => leaves,
            Err(payload) => {
                self.record("shown_leaves", payload);
                None
            },
        }
    }

    fn held_leaf(&self) -> Option<NodeId> {
        self.read("held_leaf", None, |session| session.held_leaf())
    }

    fn dispatch_leaf(&mut self, event: SurfaceLeafEvent) -> Option<Vec<SurfaceEffect>> {
        let mut taken = false;
        let effects = self.drive("dispatch_leaf", |session| {
            let effects = session.dispatch_leaf(event);
            taken = effects.is_some();
            effects.unwrap_or_default()
        });
        (taken || !effects.is_empty()).then_some(effects)
    }

    fn published_record(&self) -> Option<SurfaceRecord> {
        self.read("published_record", None, |session| {
            session.published_record()
        })
    }

    fn mere_focus(&self) -> Option<MereFocus> {
        self.read("mere_focus", None, |session| session.mere_focus())
    }

    fn published_actions(&self) -> Option<SurfaceActions> {
        self.read("published_actions", None, |session| {
            session.published_actions()
        })
    }

    fn submit_action(&mut self, submission: SurfaceActionSubmission) -> Result<(), String> {
        if self.failed() {
            return Err("The surface is unavailable.".into());
        }
        match catch_unwind(AssertUnwindSafe(|| self.session.submit_action(submission))) {
            Ok(result) => result,
            Err(payload) => {
                self.record("submit_action", payload);
                Err("The surface is unavailable.".into())
            },
        }
    }

    fn published_controls(&self) -> Option<SurfaceControls> {
        self.read("published_controls", None, |session| session.published_controls())
    }

    fn submit_control(&mut self, submission: SurfaceControlSubmission) -> Result<(), String> {
        self.submit_control_contained(submission)
    }

    fn published_search(&self) -> Option<SurfaceSearch> {
        self.read("published_search", None, |session| session.published_search())
    }

    fn search(&mut self, query: SurfaceSearchQuery) -> Result<SurfaceSearchRows, String> {
        self.search_contained(query)
    }

    fn activate_search_row(&mut self, activation: SurfaceSearchActivation) -> Result<(), String> {
        self.activate_search_row_contained(activation)
    }
}
