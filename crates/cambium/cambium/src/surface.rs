use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use genet_scripted_dom::NodeId;
use surface_api::{SurfaceAvailability, SurfaceDescriptor, SurfaceUnavailableReason};
use meristem::View;
use sprigging::LeafRegistry;

use crate::{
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

    fn published_record(&self) -> Option<SurfaceRecord> {
        None
    }

    fn published_actions(&self) -> Option<SurfaceActions> {
        None
    }

    fn submit_action(&mut self, _submission: SurfaceActionSubmission) -> Result<(), String> {
        Err("This surface does not accept record actions.".into())
    }
}

pub struct RunnerSurfaceSession<State, Logic, V, Action, ViewportSync, ActionEffects>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
    ViewportSync: FnMut(&mut State, SurfaceViewport),
    ActionEffects: FnMut(Action) -> Vec<SurfaceEffect>,
{
    descriptor: SurfaceDescriptor,
    runner: GenetAppRunner<State, Logic, V, Action>,
    availability: Box<dyn Fn(&State) -> SurfaceAvailability>,
    viewport: Option<SurfaceViewport>,
    viewport_sync: ViewportSync,
    action_effects: ActionEffects,
    leaves: Option<LeafRegistry<u64>>,
    record: Option<Box<dyn Fn(&State) -> Option<SurfaceRecord>>>,
    poll: Option<RunnerPoll<State>>,
}

struct RunnerPoll<State> {
    ready: fn(&State) -> bool,
    run: fn(&mut State),
}

impl<State, Logic, V, Action, ViewportSync, ActionEffects>
    RunnerSurfaceSession<State, Logic, V, Action, ViewportSync, ActionEffects>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
    ViewportSync: FnMut(&mut State, SurfaceViewport),
    ActionEffects: FnMut(Action) -> Vec<SurfaceEffect>,
{
    pub fn new(
        descriptor: SurfaceDescriptor,
        runner: GenetAppRunner<State, Logic, V, Action>,
        availability: impl Fn(&State) -> SurfaceAvailability + 'static,
        viewport_sync: ViewportSync,
        action_effects: ActionEffects,
    ) -> Self {
        Self {
            descriptor,
            runner,
            availability: Box::new(availability),
            viewport: None,
            viewport_sync,
            action_effects,
            leaves: None,
            record: None,
            poll: None,
        }
    }

    pub fn with_leaves(mut self, leaves: LeafRegistry<u64>) -> Self {
        self.leaves = Some(leaves);
        self
    }

    pub fn with_record(
        mut self,
        record: impl Fn(&State) -> Option<SurfaceRecord> + 'static,
    ) -> Self {
        self.record = Some(Box::new(record));
        self
    }

    pub fn with_poll(mut self, ready: fn(&State) -> bool, run: fn(&mut State)) -> Self {
        self.poll = Some(RunnerPoll { ready, run });
        self
    }

    fn effects(&mut self, actions: Vec<Action>) -> Vec<SurfaceEffect> {
        let mut effects = Vec::with_capacity(actions.len() + 2);
        effects.push(SurfaceEffect::Redraw);
        for action in actions {
            effects.extend((self.action_effects)(action));
        }
        if let Some(exit) = self.runner.take_focus_exit() {
            effects.push(SurfaceEffect::FocusExit(exit));
        }
        effects
    }
}

impl<State, Logic, V, Action, ViewportSync, ActionEffects> RetainedSurfaceSession
    for RunnerSurfaceSession<State, Logic, V, Action, ViewportSync, ActionEffects>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
    ViewportSync: FnMut(&mut State, SurfaceViewport),
    ActionEffects: FnMut(Action) -> Vec<SurfaceEffect>,
{
    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }

    fn availability(&self) -> SurfaceAvailability {
        (self.availability)(self.runner.state())
    }

    fn dom(&self) -> DomHandle {
        self.runner.dom()
    }

    fn root(&self) -> NodeId {
        self.runner.root()
    }

    fn focus(&self) -> Option<NodeId> {
        self.runner.focus()
    }

    fn set_focus(&mut self, node: Option<NodeId>) -> Vec<SurfaceEffect> {
        self.runner.set_focus(node);
        vec![SurfaceEffect::Redraw]
    }

    fn focus_traverse(&mut self, forward: bool) -> Vec<SurfaceEffect> {
        self.runner.focus_traverse(forward);
        self.effects(Vec::new())
    }

    fn focusables(&self) -> Vec<NodeId> {
        self.runner.focusables()
    }

    fn pointer_capture(&self) -> Option<NodeId> {
        self.runner.pointer_capture()
    }

    fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.pointer_target(hit)
    }

    fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.hover_target(hit)
    }

    fn wheel_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.wheel_target(hit)
    }

    fn sync_viewport(&mut self, viewport: SurfaceViewport) -> Vec<SurfaceEffect> {
        if self.viewport == Some(viewport) {
            return Vec::new();
        }
        self.viewport = Some(viewport);
        let viewport_sync = &mut self.viewport_sync;
        self.runner.update(|state| viewport_sync(state, viewport));
        vec![SurfaceEffect::Redraw]
    }

    fn poll(&mut self) -> Vec<SurfaceEffect> {
        if let Some(poll) = &self.poll
            && (poll.ready)(self.runner.state())
        {
            self.runner.update(poll.run);
            return vec![SurfaceEffect::Redraw];
        }
        Vec::new()
    }

    fn dispatch(&mut self, event: ResolvedSurfaceEvent) -> Vec<SurfaceEffect> {
        let actions = match event {
            ResolvedSurfaceEvent::Click { target, event } => {
                self.runner.dispatch_click(target, event)
            },
            ResolvedSurfaceEvent::Key(event) => self.runner.dispatch_key(event),
            ResolvedSurfaceEvent::PointerDown { target, event } => {
                self.runner.dispatch_pointer_down(target, event)
            },
            ResolvedSurfaceEvent::PointerMove(event) => self.runner.dispatch_pointer_move(event),
            ResolvedSurfaceEvent::PointerUp(event) => self.runner.dispatch_pointer_up(event),
            ResolvedSurfaceEvent::Hover { target, event } => {
                self.runner.dispatch_hover(target, event)
            },
            ResolvedSurfaceEvent::Wheel { target, event } => {
                self.runner.dispatch_wheel(target, event)
            },
        };
        self.effects(actions)
    }

    fn set_focus_exits(&mut self, exits: bool) -> bool {
        self.runner.set_focus_exits(exits);
        true
    }

    fn leaves(&mut self) -> Option<&mut LeafRegistry<u64>> {
        self.leaves.as_mut()
    }

    fn published_record(&self) -> Option<SurfaceRecord> {
        self.record.as_ref()?(self.runner.state())
    }
}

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
}

#[cfg(test)]
#[path = "surface/tests.rs"]
mod tests;
