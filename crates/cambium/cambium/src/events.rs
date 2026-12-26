use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use genet_events::{Invocation, InvokeResult, Invoker, ListenerSpec, Owner, Registry, TargetKey};
use genet_scripted_dom::NodeId;
use meristem::{DynMessage, MessageCtx, MessageResult, View, ViewId};

use crate::{
    DomHandle, FocusEvent, FocusPhase, GenetCtx, GenetElement, GenetElementMut, PointerClick,
    Propagation,
};

pub const CAMBIUM_OWNER: Owner = Owner(1);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Click,
    Key,
    Focus,
}

impl Kind {
    fn types(self) -> &'static [&'static str] {
        match self {
            Kind::Click => &["click"],
            Kind::Key => &["keydown"],
            Kind::Focus => &["focus", "blur"],
        }
    }
}

struct Entry {
    node: NodeId,
    kind: Kind,
    path: Vec<ViewId>,
    capture: bool,
    focusable: bool,
}

pub(crate) struct Queued {
    pub(crate) token: u64,
    pub(crate) event_type: Rc<str>,
}

pub(crate) struct Listeners {
    events: Rc<RefCell<Registry>>,
    next_token: u64,
    entries: HashMap<u64, Entry>,
    by_node: HashMap<NodeId, Vec<u64>>,
    queue: Rc<RefCell<VecDeque<Queued>>>,
}

impl Listeners {
    pub(crate) fn new(events: Rc<RefCell<Registry>>) -> Self {
        Self {
            events,
            next_token: 0,
            entries: HashMap::new(),
            by_node: HashMap::new(),
            queue: Rc::default(),
        }
    }

    pub(crate) fn events(&self) -> Rc<RefCell<Registry>> {
        self.events.clone()
    }

    pub(crate) fn add(
        &mut self,
        node: NodeId,
        kind: Kind,
        path: Vec<ViewId>,
        capture: bool,
        focusable: bool,
    ) {
        self.remove(node, kind, &path);
        self.next_token += 1;
        let token = self.next_token;
        let mut events = self.events.borrow_mut();
        for event_type in kind.types() {
            events.add(
                TargetKey::Node(node),
                ListenerSpec {
                    owner: CAMBIUM_OWNER,
                    token,
                    event_type: (*event_type).to_owned(),
                    capture,
                    once: false,
                    passive: false,
                },
            );
        }
        drop(events);
        self.by_node.entry(node).or_default().push(token);
        self.entries.insert(
            token,
            Entry {
                node,
                kind,
                path,
                capture,
                focusable,
            },
        );
    }

    pub(crate) fn remove(&mut self, node: NodeId, kind: Kind, path: &[ViewId]) {
        let found = self.by_node.get(&node).and_then(|tokens| {
            tokens.iter().copied().find(|token| {
                let entry = &self.entries[token];
                entry.kind == kind && entry.path == path
            })
        });
        if let Some(token) = found {
            self.drop_token(token);
        }
    }

    pub(crate) fn remove_all(&mut self, node: NodeId, kind: Kind) {
        let found: Vec<u64> = self
            .by_node
            .get(&node)
            .into_iter()
            .flatten()
            .copied()
            .filter(|token| self.entries[token].kind == kind)
            .collect();
        for token in found {
            self.drop_token(token);
        }
    }

    fn drop_token(&mut self, token: u64) {
        let Some(entry) = self.entries.remove(&token) else {
            return;
        };
        let mut events = self.events.borrow_mut();
        for event_type in entry.kind.types() {
            events.remove(
                TargetKey::Node(entry.node),
                CAMBIUM_OWNER,
                token,
                event_type,
                entry.capture,
            );
        }
        drop(events);
        if let Some(tokens) = self.by_node.get_mut(&entry.node) {
            tokens.retain(|t| *t != token);
            if tokens.is_empty() {
                self.by_node.remove(&entry.node);
            }
        }
    }

    pub(crate) fn path(&self, token: u64) -> Option<&[ViewId]> {
        self.entries.get(&token).map(|entry| entry.path.as_slice())
    }

    fn node(&self, token: u64) -> Option<NodeId> {
        self.entries.get(&token).map(|entry| entry.node)
    }

    pub(crate) fn has(&self, node: NodeId, kind: Kind) -> bool {
        self.of_node(node).any(|entry| entry.kind == kind)
    }

    pub(crate) fn has_focusable_key(&self, node: NodeId) -> bool {
        self.of_node(node)
            .any(|entry| entry.kind == Kind::Key && entry.focusable)
    }

    fn of_node(&self, node: NodeId) -> impl Iterator<Item = &Entry> {
        self.by_node
            .get(&node)
            .into_iter()
            .flatten()
            .map(|token| &self.entries[token])
    }

    pub(crate) fn owner(&self) -> NativeOwner {
        NativeOwner {
            queue: self.queue.clone(),
        }
    }

    pub(crate) fn take_queued(&self) -> Option<Queued> {
        self.queue.borrow_mut().pop_front()
    }
}

#[derive(Clone)]
pub struct NativeOwner {
    queue: Rc<RefCell<VecDeque<Queued>>>,
}

impl NativeOwner {
    pub(crate) fn is(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.queue, &other.queue)
    }
}

impl Invoker for NativeOwner {
    fn invoke(&mut self, call: Invocation<'_>) -> InvokeResult {
        if call.listener.owner == CAMBIUM_OWNER {
            self.queue.borrow_mut().push_back(Queued {
                token: call.listener.token,
                event_type: call.listener.event_type.clone(),
            });
        }
        InvokeResult::default()
    }
}

pub(crate) struct Routing<'a, State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub(crate) view: &'a V,
    pub(crate) view_state: &'a mut V::ViewState,
    pub(crate) root: &'a mut GenetElement,
    pub(crate) dom: &'a DomHandle,
    pub(crate) mount: NodeId,
    pub(crate) state: &'a mut State,
    pub(crate) listeners: &'a Listeners,
    pub(crate) foreign: Option<&'a mut (dyn Invoker + 'static)>,
    pub(crate) message: &'a dyn Fn() -> DynMessage,
    pub(crate) prop: Option<&'a Propagation>,
    /// Elements whose own handlers stay silent, since they are disabled.
    pub(crate) muted: Vec<NodeId>,
    pub(crate) actions: Vec<Action>,
    pub(crate) invoked: usize,
    pub(crate) handled: usize,
}

impl<State, V, Action> Routing<'_, State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    fn route(&mut self, token: u64, message: DynMessage) -> bool {
        let Some(path) = self.listeners.path(token) else {
            return false;
        };
        let mut message = MessageCtx::new(path.to_vec(), message);
        let element = GenetElementMut {
            node: &mut self.root.node,
            dom: self.dom.clone(),
            parent: Some(self.mount),
        };
        let result = self
            .view
            .message(self.view_state, &mut message, element, self.state);
        self.invoked += 1;
        self.handled += usize::from(!matches!(result, MessageResult::Stale));
        if let MessageResult::Action(action) = result {
            self.actions.push(action);
        }
        true
    }

    pub(crate) fn run_queued(&mut self) {
        while let Some(queued) = self.listeners.take_queued() {
            let message = match &*queued.event_type {
                "click" => DynMessage::new(PointerClick::at((0.0, 0.0))),
                "focus" => DynMessage::new(FocusEvent::new(FocusPhase::Gained)),
                "blur" => DynMessage::new(FocusEvent::new(FocusPhase::Lost)),
                _ => continue,
            };
            self.route(queued.token, message);
        }
    }
}

impl<State, V, Action> Invoker for Routing<'_, State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    fn invoke(&mut self, call: Invocation<'_>) -> InvokeResult {
        if call.listener.owner != CAMBIUM_OWNER {
            return match self.foreign.as_mut() {
                Some(foreign) => {
                    self.invoked += 1;
                    self.handled += 1;
                    foreign.invoke(call)
                },
                None => InvokeResult::default(),
            };
        }
        let token = call.listener.token;
        let on = self.listeners.node(token);
        if on.is_some_and(|node| self.muted.contains(&node)) {
            return InvokeResult::default();
        }
        if let (Some(prop), Some(node)) = (self.prop, on) {
            prop.say_direction(&self.dom.borrow(), node);
        }
        if !self.route(token, (self.message)()) {
            return InvokeResult::default();
        }
        self.prop
            .map_or_else(InvokeResult::default, |prop| InvokeResult {
                stop_propagation: prop.stopped(),
                stop_immediate: prop.stopped_immediately(),
                canceled: prop.default_prevented(),
            })
    }
}
