use std::any::{Any, TypeId};
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;

use crate::DomHandle;
use crate::FocusScope;
use crate::events::{Kind, Listeners, NativeOwner};
use crate::ids::MADE_ID_PREFIX;
use crate::operation::OperationKind;
use crate::pod::{GenetElement, GenetElementMut};
use genet_events::Registry;
use genet_scripted_dom::NodeId;
use layout_dom_api::{LayoutDom, LayoutDomMut};
use meristem::{View, ViewId, ViewPathTracker};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusRequest {
    Focus(NodeId),
    Blur(NodeId),
}

pub struct GenetCtx {
    id_path: Vec<ViewId>,
    route_refresh: Rc<Cell<bool>>,
    active_focus: Option<NodeId>,
    active_preedit: Option<NodeId>,
    active_capture: Option<NodeId>,
    dom: DomHandle,
    listeners: Listeners,
    focusable: HashMap<NodeId, usize>,
    pointer_handlers: HashMap<NodeId, Vec<ViewId>>,
    value_handlers: HashMap<NodeId, Vec<ViewId>>,
    file_handlers: HashMap<NodeId, Vec<ViewId>>,
    hover_handlers: HashMap<NodeId, Vec<ViewId>>,
    wheel_handlers: HashMap<NodeId, Vec<ViewId>>,
    operation_handlers: HashMap<(NodeId, OperationKind), Vec<ViewId>>,
    /// What opens over the rest, with its focus scope if it is one.
    layers: HashMap<NodeId, Option<FocusScope>>,
    /// What opens from the element around it.
    pop_ups: Vec<NodeId>,
    /// What is to hear when a while has passed.
    waits: Vec<(NodeId, Duration)>,
    focus_request: Option<FocusRequest>,
    file_request: Option<crate::FileRequest>,
    nursery: HashMap<TypeId, Box<dyn NurseryBucket>>,
    id_seed: u64,
    id_bases: u64,
    id_base: Rc<str>,
    /// Those around it, the nearest last.
    outer_id_bases: Vec<Rc<str>>,
}

struct ParkedChild<V, VS> {
    view: V,
    state: VS,
    element: GenetElement,
}

struct Bucket<K, V, VS> {
    parked: HashMap<K, ParkedChild<V, VS>>,
    teardown: fn(V, VS, GenetElement, &mut GenetCtx),
}

trait NurseryBucket {
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn drain_teardowns(&mut self, ctx: &mut GenetCtx);
}

impl<K, V, VS> NurseryBucket for Bucket<K, V, VS>
where
    K: Eq + Hash + 'static,
    V: 'static,
    VS: 'static,
{
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn drain_teardowns(&mut self, ctx: &mut GenetCtx) {
        for (_key, parked) in self.parked.drain() {
            (self.teardown)(parked.view, parked.state, parked.element, ctx);
        }
    }
}

fn teardown_parked<State, Action, V>(
    view: V,
    mut state: V::ViewState,
    mut element: GenetElement,
    ctx: &mut GenetCtx,
) where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    let node = element.node;
    let parent = ctx.dom.borrow().parent(node);
    let el = GenetElementMut {
        node: &mut element.node,
        dom: ctx.dom.clone(),
        parent,
    };
    view.teardown(&mut state, ctx, el);
    ctx.dom.borrow_mut().remove(node);
}

impl GenetCtx {
    pub fn new(dom: DomHandle) -> Self {
        Self::with_events(dom, Rc::default())
    }

    pub fn with_events(dom: DomHandle, events: Rc<RefCell<Registry>>) -> Self {
        let id_seed = {
            let dom = dom.borrow();
            let (base, pending) = dom.pending_mutations();
            base + pending.len() as u64
        };
        Self {
            id_path: Vec::new(),
            route_refresh: Rc::new(Cell::new(false)),
            active_focus: None,
            active_preedit: None,
            active_capture: None,
            dom,
            listeners: Listeners::new(events),
            focusable: HashMap::new(),
            pointer_handlers: HashMap::new(),
            value_handlers: HashMap::new(),
            file_handlers: HashMap::new(),
            hover_handlers: HashMap::new(),
            wheel_handlers: HashMap::new(),
            operation_handlers: HashMap::new(),
            layers: HashMap::new(),
            pop_ups: Vec::new(),
            waits: Vec::new(),
            focus_request: None,
            file_request: None,
            nursery: HashMap::new(),
            id_seed,
            id_bases: 0,
            id_base: format!("{MADE_ID_PREFIX}{id_seed}-0").into(),
            outer_id_bases: Vec::new(),
        }
    }

    /// What the ids of one more view begin with. The seed is how often the document had changed
    /// before this context came to it, which tells apart those that share it.
    pub(crate) fn new_id_base(&mut self) -> Rc<str> {
        self.id_bases += 1;
        format!("{MADE_ID_PREFIX}{}-{}", self.id_seed, self.id_bases).into()
    }

    pub(crate) fn with_id_base<R>(&mut self, base: &Rc<str>, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = std::mem::replace(&mut self.id_base, base.clone());
        self.outer_id_bases.push(outer);
        let result = f(self);
        self.id_base = self.outer_id_bases.pop().expect("the one from before");
        result
    }

    /// Names parts of the view around the one whose ids count here, for content that was handed in.
    pub(crate) fn with_outer_ids<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let Some(outer) = self.outer_id_bases.pop() else {
            return f(self);
        };
        let inner = std::mem::replace(&mut self.id_base, outer);
        let result = f(self);
        self.outer_id_bases
            .push(std::mem::replace(&mut self.id_base, inner));
        result
    }

    pub(crate) fn id_of(&self, part: &str) -> String {
        format!("{}-{part}", self.id_base)
    }

    pub(crate) fn request_focus(&mut self, node: NodeId) {
        self.focus_request = Some(FocusRequest::Focus(node));
    }

    pub fn with_route_refresh<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        struct Reset {
            flag: Rc<Cell<bool>>,
            old: bool,
        }
        impl Drop for Reset {
            fn drop(&mut self) {
                self.flag.set(self.old);
            }
        }
        let was_refreshing = self.route_refresh.replace(true);
        let _reset = Reset {
            flag: Rc::clone(&self.route_refresh),
            old: was_refreshing,
        };
        f(self)
    }

    pub(crate) fn route_refresh_requested(&self) -> bool {
        self.route_refresh.get()
    }

    pub(crate) fn current_view_path(&self) -> &[ViewId] {
        &self.id_path
    }

    pub(crate) fn set_interaction_snapshot(
        &mut self,
        focus: Option<NodeId>,
        preedit: Option<NodeId>,
        capture: Option<NodeId>,
    ) {
        self.active_focus = focus;
        self.active_preedit = preedit;
        self.active_capture = capture;
    }

    pub(crate) fn subtree_move_has_active_interaction(&self, subtree: NodeId) -> bool {
        self.in_subtree(subtree, self.active_preedit)
            || self.in_subtree(subtree, self.active_capture)
    }

    pub(crate) fn focused_node_in_subtree(&self, subtree: NodeId) -> Option<NodeId> {
        self.active_focus
            .filter(|&node| self.in_subtree(subtree, Some(node)))
    }

    fn in_subtree(&self, root: NodeId, node: Option<NodeId>) -> bool {
        let dom = self.dom.borrow();
        let mut current = node;
        while let Some(candidate) = current {
            if candidate == root {
                return true;
            }
            current = dom.parent(candidate);
        }
        false
    }

    pub(crate) fn request_blur(&mut self, node: NodeId) {
        if !matches!(self.focus_request, Some(FocusRequest::Focus(_))) {
            self.focus_request = Some(FocusRequest::Blur(node));
        }
    }

    pub(crate) fn take_focus_request(&mut self) -> Option<FocusRequest> {
        self.focus_request.take()
    }

    pub fn request_file(&mut self, request: crate::FileRequest) {
        self.file_request = Some(request);
    }

    pub(crate) fn take_file_request(&mut self) -> Option<crate::FileRequest> {
        self.file_request.take()
    }

    pub fn park_portable<State, Action, K, V>(
        &mut self,
        key: K,
        view: V,
        state: V::ViewState,
        element: GenetElement,
    ) where
        State: 'static,
        Action: 'static,
        K: Eq + Hash + 'static,
        V: View<State, Action, GenetCtx, Element = GenetElement> + 'static,
        V::ViewState: 'static,
    {
        let bucket = self
            .nursery
            .entry(TypeId::of::<Bucket<K, V, V::ViewState>>())
            .or_insert_with(|| {
                Box::new(Bucket::<K, V, V::ViewState> {
                    parked: HashMap::new(),
                    teardown: teardown_parked::<State, Action, V>,
                })
            });
        let bucket = bucket
            .as_any_mut()
            .downcast_mut::<Bucket<K, V, V::ViewState>>()
            .expect("nursery bucket keyed by its own TypeId");
        bucket.parked.insert(
            key,
            ParkedChild {
                view,
                state,
                element,
            },
        );
    }

    pub fn claim_portable<State, Action, K, V>(
        &mut self,
        key: &K,
    ) -> Option<(V, V::ViewState, GenetElement)>
    where
        State: 'static,
        Action: 'static,
        K: Eq + Hash + 'static,
        V: View<State, Action, GenetCtx, Element = GenetElement> + 'static,
        V::ViewState: 'static,
    {
        let bucket = self
            .nursery
            .get_mut(&TypeId::of::<Bucket<K, V, V::ViewState>>())?
            .as_any_mut()
            .downcast_mut::<Bucket<K, V, V::ViewState>>()?;
        let parked = bucket.parked.remove(key)?;
        Some((parked.view, parked.state, parked.element))
    }

    pub fn drain_nursery(&mut self) {
        while !self.nursery.is_empty() {
            let mut nursery = std::mem::take(&mut self.nursery);
            for bucket in nursery.values_mut() {
                bucket.drain_teardowns(self);
            }
        }
    }

    pub fn dom(&self) -> DomHandle {
        self.dom.clone()
    }

    pub fn events(&self) -> Rc<RefCell<Registry>> {
        self.listeners.events()
    }

    pub fn native_owner(&self) -> NativeOwner {
        self.listeners.owner()
    }

    pub(crate) fn listeners(&self) -> &Listeners {
        &self.listeners
    }

    pub fn register_click(&mut self, node: NodeId, path: Vec<ViewId>, capture: bool) {
        self.listeners.add(node, Kind::Click, path, capture, false);
    }

    pub fn unregister_click(&mut self, node: NodeId, path: &[ViewId]) {
        self.listeners.remove(node, Kind::Click, path);
    }

    pub fn register_key(
        &mut self,
        node: NodeId,
        path: Vec<ViewId>,
        capture: bool,
        focusable: bool,
    ) {
        self.listeners
            .add(node, Kind::Key, path, capture, focusable);
    }

    pub fn unregister_key(&mut self, node: NodeId, path: &[ViewId]) {
        self.listeners.remove(node, Kind::Key, path);
    }

    pub(crate) fn has_click(&self, node: NodeId) -> bool {
        self.listeners.has(node, Kind::Click)
    }

    pub(crate) fn has_key(&self, node: NodeId) -> bool {
        self.listeners.has(node, Kind::Key)
    }

    pub fn register_focusable(&mut self, node: NodeId) {
        *self.focusable.entry(node).or_insert(0) += 1;
    }

    pub fn unregister_focusable(&mut self, node: NodeId) {
        if let Some(count) = self.focusable.get_mut(&node) {
            *count -= 1;
            if *count == 0 {
                self.focusable.remove(&node);
            }
        }
    }

    pub fn is_focusable(&self, node: NodeId) -> bool {
        self.listeners.has_focusable_key(node) || self.focusable.contains_key(&node)
    }

    pub(crate) fn mark_focusable(&self, node: NodeId) {
        let mark = crate::attr_qual(crate::FOCUSABLE_ATTRIBUTE);
        let mut dom = self.dom.borrow_mut();
        if self.is_focusable(node) {
            dom.set_attribute(node, mark, "true");
        } else if dom.is_live(node) {
            dom.remove_attribute(node, mark);
        }
    }

    pub fn register_focus(&mut self, node: NodeId, path: Vec<ViewId>) {
        self.listeners.remove_all(node, Kind::Focus);
        self.listeners.add(node, Kind::Focus, path, false, false);
    }

    pub fn unregister_focus(&mut self, node: NodeId) {
        self.listeners.remove_all(node, Kind::Focus);
    }

    pub fn register_pointer(&mut self, node: NodeId, path: Vec<ViewId>) {
        self.pointer_handlers.insert(node, path);
    }

    pub fn unregister_pointer(&mut self, node: NodeId) {
        self.pointer_handlers.remove(&node);
    }

    pub fn pointer_handler(&self, node: NodeId) -> Option<&[ViewId]> {
        self.pointer_handlers.get(&node).map(Vec::as_slice)
    }

    pub fn register_value(&mut self, node: NodeId, path: Vec<ViewId>) {
        self.value_handlers.insert(node, path);
    }

    pub fn unregister_value(&mut self, node: NodeId) {
        self.value_handlers.remove(&node);
    }

    pub fn register_file(&mut self, node: NodeId, path: Vec<ViewId>) {
        self.file_handlers.insert(node, path);
    }

    pub fn unregister_file(&mut self, node: NodeId) {
        self.file_handlers.remove(&node);
    }

    pub fn file_handler(&self, node: NodeId) -> Option<&[ViewId]> {
        self.file_handlers.get(&node).map(Vec::as_slice)
    }

    pub fn value_handler(&self, node: NodeId) -> Option<&[ViewId]> {
        self.value_handlers.get(&node).map(Vec::as_slice)
    }

    pub fn register_hover(&mut self, node: NodeId, path: Vec<ViewId>) {
        self.hover_handlers.insert(node, path);
    }

    pub fn unregister_hover(&mut self, node: NodeId) {
        self.hover_handlers.remove(&node);
    }

    pub fn hover_handler(&self, node: NodeId) -> Option<&[ViewId]> {
        self.hover_handlers.get(&node).map(Vec::as_slice)
    }

    pub fn register_wheel(&mut self, node: NodeId, path: Vec<ViewId>) {
        self.wheel_handlers.insert(node, path);
    }

    pub fn unregister_wheel(&mut self, node: NodeId) {
        self.wheel_handlers.remove(&node);
    }

    pub fn wheel_handler(&self, node: NodeId) -> Option<&[ViewId]> {
        self.wheel_handlers.get(&node).map(Vec::as_slice)
    }

    pub fn register_operation(&mut self, node: NodeId, kind: OperationKind, path: Vec<ViewId>) {
        self.operation_handlers.insert((node, kind), path);
        self.note_layer(node, self.scope(node));
    }

    pub fn unregister_operation(&mut self, node: NodeId, kind: OperationKind) {
        self.operation_handlers.remove(&(node, kind));
        self.note_layer(node, self.scope(node));
    }

    pub(crate) fn set_scope(&mut self, node: NodeId, scope: Option<FocusScope>) {
        self.note_layer(node, scope);
    }

    fn note_layer(&mut self, node: NodeId, scope: Option<FocusScope>) {
        let dismiss = (node, OperationKind::Dismiss);
        if scope.is_some() || self.operation_handlers.contains_key(&dismiss) {
            self.layers.insert(node, scope);
        } else {
            self.layers.remove(&node);
        }
    }

    pub(crate) fn set_pop_up(&mut self, node: NodeId, is_one: bool) {
        self.pop_ups.retain(|pop_up| *pop_up != node);
        self.pop_ups.extend(is_one.then_some(node));
    }

    pub(crate) fn pop_ups(&self) -> &[NodeId] {
        &self.pop_ups
    }

    pub(crate) fn set_wait(&mut self, node: NodeId, after: Option<Duration>) {
        self.waits.retain(|(waits, _)| *waits != node);
        self.waits.extend(after.map(|after| (node, after)));
    }

    pub(crate) fn waits(&self) -> &[(NodeId, Duration)] {
        &self.waits
    }

    pub(crate) fn layers(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.layers.keys().copied()
    }

    pub(crate) fn is_layer(&self, node: NodeId) -> bool {
        self.layers.contains_key(&node)
    }

    pub(crate) fn scope(&self, node: NodeId) -> Option<FocusScope> {
        self.layers.get(&node).copied().flatten()
    }

    pub fn operation_handler(&self, node: NodeId, kind: OperationKind) -> Option<&[ViewId]> {
        self.operation_handlers
            .get(&(node, kind))
            .map(Vec::as_slice)
    }
}

impl ViewPathTracker for GenetCtx {
    fn push_id(&mut self, id: ViewId) {
        self.id_path.push(id);
    }

    fn pop_id(&mut self) {
        self.id_path.pop();
    }

    fn view_path(&mut self) -> &[ViewId] {
        &self.id_path
    }
}
