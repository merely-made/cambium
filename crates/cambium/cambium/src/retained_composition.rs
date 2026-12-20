use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::marker::PhantomData;
use std::rc::Rc;

use genet_scripted_dom::NodeId;
use meristem::{AnyView, View};

const MAX_LIFECYCLE_EVENTS: usize = 256;
use crate::composition::{
    ComponentDescriptor, ComponentKey, Composition, CompositionTransaction, ContainerKey,
    ContainerKind, PlacementLocation,
};
use crate::{GenetCtx, GenetElement};

mod layout;
mod placement;
#[cfg(test)]
mod tests;
mod view;

pub use crate::composition_scheduler::{
    CompositionCauseRef, CompositionInputError, CompositionInputQueue,
    CompositionInputSnapshot, CompositionInputs, DependencyStamp, InputVector,
    LocalInputStamp, MutationRecord,
};

const ROOT_CONTAINER: ContainerKey = ContainerKey {
    kind: ContainerKind::Root,
    key: String::new(),
};

pub type ErasedComponentView<State: 'static, Action: 'static> =
    Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>;
pub type RetainedComponentFactory<State: 'static, Action: 'static> =
    Rc<dyn Fn(&ComponentDescriptor) -> ErasedComponentView<State, Action>>;
pub(super) type ErasedComponentState<State: 'static, Action: 'static> =
    <dyn AnyView<State, Action, GenetCtx, GenetElement> as View<State, Action, GenetCtx>>::ViewState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentRoute {
    pub slot: u64,
    pub route_generation: u64,
    pub placement_generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifecycleEvent {
    Created {
        key: ComponentKey,
        route: ComponentRoute,
    },
    Moved {
        key: ComponentKey,
        route: ComponentRoute,
    },
    Hidden {
        key: ComponentKey,
        route: ComponentRoute,
    },
    Revealed {
        key: ComponentKey,
        route: ComponentRoute,
    },
    Replaced {
        key: ComponentKey,
        route: ComponentRoute,
    },
    Disposed {
        key: ComponentKey,
        route: ComponentRoute,
    },
    Refused {
        reason: LifecycleRefusal,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleRefusal {
    ForeignDocument,
    ActiveInteraction,
    FocusedRetirement,
    RouteGenerationExhausted,
    PlacementGenerationExhausted,
    SlotExhausted,
}

#[derive(Default)]
struct LifecycleState {
    events: VecDeque<LifecycleEvent>,
    routes: BTreeMap<ComponentKey, ComponentRouteSnapshot>,
    last_refusal: Option<LifecycleRefusal>,
    dropped_events: u64,
}

#[derive(Clone, Default)]
pub struct LifecycleEventSink(Rc<RefCell<LifecycleState>>);

impl LifecycleEventSink {
    pub fn drain(&self) -> Vec<LifecycleEvent> {
        self.0.borrow_mut().events.drain(..).collect()
    }

    pub fn route(&self, key: &ComponentKey) -> Option<ComponentRouteSnapshot> {
        self.0.borrow().routes.get(key).cloned()
    }

    pub fn routes(&self) -> Vec<ComponentRouteSnapshot> {
        self.0.borrow().routes.values().cloned().collect()
    }

    pub fn last_refusal(&self) -> Option<LifecycleRefusal> {
        self.0.borrow().last_refusal
    }

    pub fn dropped_events(&self) -> u64 {
        self.0.borrow().dropped_events
    }

    fn push(&self, event: LifecycleEvent) {
        let mut queue = self.0.borrow_mut();
        if queue.events.len() == MAX_LIFECYCLE_EVENTS {
            queue.events.pop_front();
            queue.dropped_events = queue.dropped_events.saturating_add(1);
        }
        queue.events.push_back(event);
    }

    fn refuse(&self, reason: LifecycleRefusal) {
        self.0.borrow_mut().last_refusal = Some(reason);
        self.push(LifecycleEvent::Refused { reason });
    }

    fn clear_refusal(&self) {
        self.0.borrow_mut().last_refusal = None;
    }

    fn publish_route(&self, key: &ComponentKey, route: ComponentRoute, visible: bool) {
        self.0.borrow_mut().routes.insert(
            key.clone(),
            ComponentRouteSnapshot {
                key: key.clone(),
                route,
                visible,
                node: None,
            },
        );
    }

    fn sync_nodes<State: 'static, Action: 'static>(
        &self,
        entries: &BTreeMap<ComponentKey, Entry<State, Action>>,
    ) {
        let mut state = self.0.borrow_mut();
        for (key, route) in &mut state.routes {
            route.node = entries
                .get(key)
                .and_then(|entry| entry.child.as_ref())
                .map(|child| child.element.node);
        }
    }

    fn forget_route(&self, key: &ComponentKey) {
        self.0.borrow_mut().routes.remove(key);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentRouteSnapshot {
    pub key: ComponentKey,
    pub route: ComponentRoute,
    pub visible: bool,
    pub node: Option<NodeId>,
}

pub struct RetainedComposition<State: 'static, Action: 'static> {
    model: Composition,
    factory: RetainedComponentFactory<State, Action>,
    collapsed: BTreeSet<ContainerKey>,
    lifecycle: LifecycleEventSink,
    inputs: Option<CompositionInputSnapshot>,
    marker: PhantomData<fn(State) -> Action>,
}

impl<State: 'static, Action: 'static> Clone for RetainedComposition<State, Action> {
    fn clone(&self) -> Self {
        Self {
            model: self.model.clone(),
            factory: self.factory.clone(),
            collapsed: self.collapsed.clone(),
            lifecycle: self.lifecycle.clone(),
            inputs: self.inputs.clone(),
            marker: PhantomData,
        }
    }
}

impl<State: 'static, Action: 'static> RetainedComposition<State, Action> {
    pub fn new(
        transaction: &CompositionTransaction,
        factory: RetainedComponentFactory<State, Action>,
    ) -> Self {
        Self {
            model: transaction.accepted().clone(),
            factory,
            collapsed: BTreeSet::new(),
            lifecycle: LifecycleEventSink::default(),
            inputs: None,
            marker: PhantomData,
        }
    }

    pub fn with_collapsed(mut self, collapsed: BTreeSet<ContainerKey>) -> Self {
        self.collapsed = collapsed;
        self
    }

    pub fn with_lifecycle_sink(mut self, sink: LifecycleEventSink) -> Self {
        self.lifecycle = sink;
        self
    }

    pub fn with_inputs(mut self, inputs: CompositionInputSnapshot) -> Self {
        self.inputs = Some(inputs);
        self
    }

    pub fn lifecycle_sink(&self) -> LifecycleEventSink {
        self.lifecycle.clone()
    }
}

pub(super) struct LiveChild<State: 'static, Action: 'static> {
    pub(super) view: ErasedComponentView<State, Action>,
    pub(super) view_state: ErasedComponentState<State, Action>,
    pub(super) element: GenetElement,
}

pub(super) struct Entry<State: 'static, Action: 'static> {
    pub(super) slot: u64,
    pub(super) route_generation: u64,
    pub(super) placement_generation: u64,
    pub(super) descriptor: ComponentDescriptor,
    pub(super) child: Option<LiveChild<State, Action>>,
    pub(super) container: ContainerKey,
    pub(super) location: PlacementLocation,
    pub(super) location_signature: Vec<(ContainerKey, usize)>,
    pub(super) hidden: bool,
    pub(super) applied_inputs: Option<InputVector>,
    pub(super) message_dirty: bool,
    pub(super) deferred_inputs: bool,
    pub(super) last_deferred_generation: Option<u64>,
}

impl<State: 'static, Action: 'static> Entry<State, Action> {
    pub(super) fn route(&self) -> ComponentRoute {
        ComponentRoute {
            slot: self.slot,
            route_generation: self.route_generation,
            placement_generation: self.placement_generation,
        }
    }
}

#[doc(hidden)]
pub struct RetainedState<State: 'static, Action: 'static> {
    pub(super) dom: crate::DomHandle,
    pub(super) parking: NodeId,
    pub(super) entries: BTreeMap<ComponentKey, Entry<State, Action>>,
    pub(super) containers: BTreeMap<ContainerKey, NodeId>,
    pub(super) next_slot: u64,
}
