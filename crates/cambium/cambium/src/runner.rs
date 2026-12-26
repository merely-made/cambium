use core::marker::PhantomData;
use std::cell::RefCell;
use std::rc::Rc;

use genet_events::focus::FocusCue;
use genet_events::{EventInit, Invoker, Registry, TargetKey, build_path};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LayoutDomMut, LocalName, Namespace};
use meristem::{DynMessage, MessageCtx, MessageResult, View, ViewId};

use crate::context::FocusRequest;
use crate::events::{NativeOwner, Routing};
use crate::operation::Operation as _;
use crate::{
    CompositionEvent, DomHandle, FocusEvent, FocusPhase, GenetCtx, GenetElement, GenetElementMut,
    HoverEvent, Key, KeyEvent, NamedKey, PointerButton, PointerClick, PointerEvent, Propagation,
    ValueEvent, WheelEvent,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FocusExit {
    Forward,
    Backward,
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum DispatchOutcome {
    #[default]
    Unhandled,
    /// The element is out of use now.
    Refused,
    Unchanged,
    Handled,
}

impl DispatchOutcome {
    fn of(handled: bool) -> Self {
        if handled {
            Self::Handled
        } else {
            Self::Unhandled
        }
    }

    pub fn was_taken(self) -> bool {
        matches!(self, Self::Unchanged | Self::Handled)
    }
}

struct Walk<Action> {
    actions: Vec<Action>,
    invoked: usize,
    handled: usize,
}

impl<Action> Default for Walk<Action> {
    fn default() -> Self {
        Self {
            actions: Vec::new(),
            invoked: 0,
            handled: 0,
        }
    }
}

pub(crate) struct RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    dom: DomHandle,
    ctx: GenetCtx,
    view: V,
    view_state: V::ViewState,
    root: GenetElement,
    mount: NodeId,
    focus: Option<NodeId>,
    focus_request_serial: u64,
    pointer_capture: Option<NodeId>,
    pointer_owner: Option<(i32, PointerButton)>,
    ime_preedit: Option<(NodeId, String)>,
    preparing_ime_commit: bool,
    prepared_ime_commit: Option<(NodeId, String)>,
    last_default_prevented: bool,
    last_outcome: DispatchOutcome,
    focus_exits: bool,
    focus_exit: Option<FocusExit>,
    focus_to_show: Option<NodeId>,
    focus_cue: FocusCue,
    /// The focused element and all that holds it, as last told.
    focus_within: Vec<NodeId>,
    left_off: Option<LeftOff>,
    file_request: Option<crate::FileRequest>,
    layers: Vec<layers::OpenLayer>,
    marked_modal: Vec<NodeId>,
    aside: std::collections::HashMap<NodeId, aside::Aside>,
    hover_contents: hover_contents::HoverContents,
    waits: Vec<waits::Wait>,
    /// A key is being answered.
    at_keys: bool,
    foreign: Option<Box<dyn Invoker>>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub(crate) fn take_file_request(&mut self) -> Option<crate::FileRequest> {
        self.file_request
            .take()
            .filter(|request| self.node_is_live(request.node))
    }

    pub(crate) fn dispatch_file(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        node: NodeId,
        event: crate::FileEvent,
    ) -> Vec<Action> {
        self.last_outcome = DispatchOutcome::Unhandled;
        self.scrub_dead_interaction_handles();
        if !self.node_is_live(node) {
            return Vec::new();
        }
        let Some(path) = self.ctx.file_handler(node).map(<[ViewId]>::to_vec) else {
            return Vec::new();
        };
        let actions = self.deliver(state, path, DynMessage::new(event));
        self.rebuild(logic, state);
        actions
    }

    fn deliver(
        &mut self,
        state: &mut State,
        path: Vec<ViewId>,
        message: DynMessage,
    ) -> Vec<Action> {
        let Self {
            view,
            view_state,
            root,
            dom,
            mount,
            ..
        } = self;
        let mut message = MessageCtx::new(path, message);
        let element = GenetElementMut {
            node: &mut root.node,
            dom: dom.clone(),
            parent: Some(*mount),
        };
        let result = view.message(view_state, &mut message, element, state);
        self.last_outcome = DispatchOutcome::of(!matches!(result, MessageResult::Stale));
        match result {
            MessageResult::Action(action) => vec![action],
            _ => Vec::new(),
        }
    }

    fn walk(
        &mut self,
        state: &mut State,
        target: NodeId,
        event_type: &str,
        bubbles: bool,
        prop: Option<&Propagation>,
        message: &dyn Fn() -> DynMessage,
    ) -> Walk<Action> {
        let events = self.ctx.events();
        if !events.borrow().has_type(event_type) {
            return Walk::default();
        }
        let path = build_path(
            &self.dom.borrow(),
            TargetKey::Node(target),
            None,
            event_type,
            true,
        );
        let muted = match event_type {
            // Focus still leaves what went out of use while it had it.
            "focus" | "blur" => Vec::new(),
            _ => {
                let mut muted = disabled::muted(&self.dom.borrow(), target);
                // Not even what is around a disabled control hears a click on it.
                if event_type == "click" && !muted.is_empty() {
                    return Walk::default();
                }
                muted.extend(self.out_of_reach(target));
                muted
            },
        };
        let init = EventInit {
            event_type: event_type.to_owned(),
            bubbles,
            stop_propagation: prop.is_some_and(Propagation::stopped),
            stop_immediate: prop.is_some_and(Propagation::stopped_immediately),
            canceled: prop.is_some_and(Propagation::default_prevented),
            activation_event: false,
        };
        let Self {
            ctx,
            view,
            view_state,
            root,
            dom,
            mount,
            foreign,
            ..
        } = self;
        let mut routing = Routing {
            view: &*view,
            view_state,
            root,
            dom: &*dom,
            mount: *mount,
            state,
            listeners: ctx.listeners(),
            foreign: foreign.as_deref_mut(),
            message,
            prop,
            muted,
            actions: Vec::new(),
            invoked: 0,
            handled: 0,
        };
        genet_events::dispatch(&events, path, &init, &mut routing);
        routing.run_queued();
        Walk {
            actions: routing.actions,
            invoked: routing.invoked,
            handled: routing.handled,
        }
    }

    pub(crate) fn set_foreign_invoker(&mut self, invoker: Option<Box<dyn Invoker>>) {
        self.foreign = invoker;
    }

    pub(crate) fn native_owner(&self) -> NativeOwner {
        self.ctx.native_owner()
    }

    pub(crate) fn default_prevented(&self) -> bool {
        self.last_default_prevented
    }

    pub(crate) fn outcome(&self) -> DispatchOutcome {
        self.last_outcome
    }

    pub(crate) fn dispatch_value(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        node: NodeId,
        event: ValueEvent,
    ) -> Vec<Action> {
        self.last_outcome = DispatchOutcome::Unhandled;
        self.scrub_dead_interaction_handles();
        if !event.value.is_finite() {
            return Vec::new();
        }
        if !self.takes_requests(node) {
            self.last_outcome = DispatchOutcome::Refused;
            return Vec::new();
        }
        let Some(path) = self.ctx.value_handler(node).map(<[ViewId]>::to_vec) else {
            return Vec::new();
        };
        let actions = self.deliver(state, path, DynMessage::new(event));
        self.rebuild(logic, state);
        actions
    }

    pub(crate) fn dispatch_wheel(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        event: WheelEvent,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.last_outcome = DispatchOutcome::Unhandled;
        self.scrub_dead_interaction_handles();
        match self.wheel_target(target) {
            Some(node) => self.route_wheel(logic, state, node, event),
            None => {
                self.last_outcome = self.unheard(target);
                Vec::new()
            },
        }
    }

    pub(crate) fn wheel_target(&self, hit: NodeId) -> Option<NodeId> {
        self.enabled_taker(hit, |node| self.ctx.wheel_handler(node).is_some())
    }

    fn route_wheel(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        node: NodeId,
        event: WheelEvent,
    ) -> Vec<Action> {
        let Some(path) = self.ctx.wheel_handler(node).map(<[ViewId]>::to_vec) else {
            return Vec::new();
        };
        let actions = self.deliver(state, path, DynMessage::new(event.clone()));
        self.last_default_prevented = event.prop.default_prevented();
        self.rebuild(logic, state);
        actions
    }

    pub(crate) fn dom(&self) -> DomHandle {
        self.dom.clone()
    }

    pub(crate) fn root(&self) -> NodeId {
        self.root.node
    }
}

pub struct GenetAppRunner<State, Logic, V, Action = ()>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    /// Boxed, because a runner is moved about while its window is set up, and an app's state can be large.
    state: Box<State>,
    logic: Logic,
    tree: RunnerTree<State, V, Action>,
}

pub const BLOCKING_ATTRIBUTES: [&str; 3] = ["hidden", "inert", "data-cambium-parked"];

pub fn blocks(attribute: &str, value: &str) -> bool {
    match attribute {
        "hidden" | "inert" => true,
        "data-cambium-parked" => is_true_token(value),
        _ => false,
    }
}

fn is_true_token(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "yes" | "on"
    )
}

fn hides(dom: &ScriptedDom, node: NodeId) -> bool {
    BLOCKING_ATTRIBUTES
        .iter()
        .any(|name| attr(dom, node, name).is_some_and(|value| blocks(name, value)))
}

fn is_aria_hidden(dom: &ScriptedDom, node: NodeId) -> bool {
    attr(dom, node, "aria-hidden").is_some_and(is_true_token)
}

fn node_is_admitted_in_dom(dom: &ScriptedDom, node: NodeId) -> bool {
    dom.is_live(node) && !layers::chain(dom, node).any(|node| hides(dom, node))
}

fn node_is_accessibility_admitted_in_dom(dom: &ScriptedDom, node: NodeId) -> bool {
    node_is_admitted_in_dom(dom, node)
        && !layers::chain(dom, node).any(|node| is_aria_hidden(dom, node))
}

fn attr<'a>(dom: &'a ScriptedDom, node: NodeId, name: &str) -> Option<&'a str> {
    dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
}

fn semantic_activation_matches(dom: &ScriptedDom, node: NodeId, key: &Key) -> bool {
    let role = attr(dom, node, "role");
    match (role, key) {
        (Some("checkbox" | "switch"), Key::Named(NamedKey::Space)) => true,
        (Some("button"), Key::Named(NamedKey::Enter | NamedKey::Space)) => true,
        (Some("link"), Key::Named(NamedKey::Enter)) => true,
        (None, Key::Named(NamedKey::Enter | NamedKey::Space)) => {
            dom.element_name(node)
                .is_some_and(|name| &*name.local == "button")
                || !dom
                    .element_name(node)
                    .is_some_and(|name| matches!(name.local.as_ref(), "input" | "textarea"))
        },
        _ => false,
    }
}

#[cfg(test)]
#[path = "runner/tests.rs"]
mod tests;

#[path = "runner/app_runner.rs"]
mod app_runner;

#[path = "runner/aside.rs"]
mod aside;
pub use app_runner::PreparationPurpose;

#[path = "runner/cells.rs"]
mod cells;
pub(crate) use cells::InCell;

#[path = "runner/disabled.rs"]
mod disabled;
pub use disabled::DISABLED_ATTRIBUTE;

#[path = "runner/focus_cue.rs"]
mod focus_cue;

#[path = "runner/focus_within.rs"]
mod focus_within;

#[path = "runner/hover_contents.rs"]
mod hover_contents;
#[path = "runner/waits.rs"]
mod waits;

#[path = "runner/keyboard.rs"]
mod keyboard;

#[path = "runner/labels.rs"]
mod labels;
pub use labels::FOCUS_FOR_ATTRIBUTE;

#[path = "runner/layers.rs"]
mod layers;
use layers::Reach;
pub use layers::{Unavailable, stays_beside};

#[path = "runner/operation.rs"]
mod operation;

#[path = "runner/pointer.rs"]
mod pointer;
use pointer::ClickFrom;

#[path = "runner/tab_order.rs"]
mod tab_order;
pub(crate) use tab_order::ItemFocus;
use tab_order::LeftOff;
pub use tab_order::passed_over_by_tab;

#[path = "runner/toolbar.rs"]
mod toolbar;
pub use toolbar::ONE_STOP_ATTRIBUTE;

#[path = "runner/lifecycle.rs"]
mod lifecycle;
