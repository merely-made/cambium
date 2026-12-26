use std::collections::BTreeSet;

use super::*;
use crate::composition::ComponentKey;
use crate::{LifecycleEventSink, LifecycleRefusal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreparationPurpose {
    Move,
    Hide,
    Retire,
}

impl<State, Logic, V, Action> GenetAppRunner<State, Logic, V, Action>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub fn new(dom: DomHandle, mut logic: Logic, state: State) -> Self {
        let mut state = Box::new(state);
        let tree = RunnerTree::build(dom, &mut logic, &mut state);
        Self { state, logic, tree }
    }

    pub fn new_at(dom: DomHandle, mount: NodeId, mut logic: Logic, state: State) -> Self {
        let mut state = Box::new(state);
        assert!(dom.borrow().is_live(mount), "runner mount must be live");
        let tree = RunnerTree::build_at(dom, mount, &mut logic, &mut state);
        Self { state, logic, tree }
    }

    pub fn with_events(
        dom: DomHandle,
        mount: NodeId,
        events: Rc<RefCell<Registry>>,
        mut logic: Logic,
        state: State,
    ) -> Self {
        let mut state = Box::new(state);
        assert!(dom.borrow().is_live(mount), "runner mount must be live");
        let ctx = GenetCtx::with_events(dom.clone(), events);
        let tree = RunnerTree::build_in(dom, mount, ctx, &mut logic, &mut state);
        Self { state, logic, tree }
    }

    pub fn project(
        &mut self,
        dom: DomHandle,
        mut logic: Logic,
    ) -> crate::RunnerProjection<State, Logic, V, Action> {
        let tree = RunnerTree::build(dom, &mut logic, &mut self.state);
        crate::RunnerProjection { logic, tree }
    }

    pub fn exchange_projection(
        &mut self,
        projection: &mut crate::RunnerProjection<State, Logic, V, Action>,
    ) {
        std::mem::swap(&mut self.logic, &mut projection.logic);
        std::mem::swap(&mut self.tree, &mut projection.tree);
    }

    pub fn set_foreign_invoker(&mut self, invoker: Option<Box<dyn Invoker>>) {
        self.tree.set_foreign_invoker(invoker);
    }

    pub fn native_owner(&self) -> NativeOwner {
        self.tree.native_owner()
    }

    pub fn update(&mut self, f: impl FnOnce(&mut State)) {
        f(&mut self.state);
        self.tree.rebuild(&mut self.logic, &mut self.state);
    }

    pub fn refresh_routes(&mut self) {
        self.tree.refresh_routes(&mut self.state);
    }

    pub fn prepare_subtree_move(&mut self, subtree: NodeId) -> Vec<Action> {
        self.tree
            .prepare_subtree_move(&mut self.logic, &mut self.state, subtree)
    }

    pub fn prepare_components(
        &mut self,
        sink: &LifecycleEventSink,
        keys: &BTreeSet<ComponentKey>,
        purpose: PreparationPurpose,
    ) -> Result<(), LifecycleRefusal> {
        let nodes: Vec<NodeId> = keys
            .iter()
            .filter_map(|key| sink.route(key).and_then(|route| route.node))
            .collect();
        for node in nodes {
            drop(self.prepare_subtree_move(node));
            if self.subtree_move_has_active_interaction(node) {
                return Err(LifecycleRefusal::ActiveInteraction);
            }
            if purpose != PreparationPurpose::Move
                && self
                    .focus()
                    .is_some_and(|focus| self.tree.is_descendant_or_self(node, focus))
            {
                self.set_focus(None);
            }
        }
        Ok(())
    }

    pub fn subtree_move_has_active_interaction(&self, subtree: NodeId) -> bool {
        self.tree.subtree_move_has_active_interaction(subtree)
    }

    pub fn update_deferred<R>(&mut self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.state)
    }

    /// A press and its click in one.
    pub fn dispatch_click(&mut self, target: NodeId, event: PointerClick) -> Vec<Action> {
        self.tree
            .dispatch_click(&mut self.logic, &mut self.state, target, event)
    }

    /// A press: the focus moves at once, and the click comes with the release, by
    /// [`Self::dispatch_click_after_press`].
    pub fn dispatch_press(&mut self, target: NodeId) -> Vec<Action> {
        self.tree
            .dispatch_press(&mut self.logic, &mut self.state, target)
            .0
    }

    pub fn dispatch_click_after_press(
        &mut self,
        target: NodeId,
        event: PointerClick,
    ) -> Vec<Action> {
        self.tree
            .dispatch_click_after_press(&mut self.logic, &mut self.state, target, event)
    }

    /// The first that would hear a click here.
    pub fn click_target(&self, hit: NodeId) -> Option<NodeId> {
        self.tree.click_target(hit)
    }

    pub fn dispatch_value(&mut self, target: NodeId, event: ValueEvent) -> Vec<Action> {
        self.tree
            .dispatch_value(&mut self.logic, &mut self.state, target, event)
    }

    pub fn dispatch_activation(&mut self, target: NodeId, event: PointerClick) -> Vec<Action> {
        self.tree
            .dispatch_activation(&mut self.logic, &mut self.state, target, event)
    }

    pub fn dispatch_operation<E: crate::Operation>(
        &mut self,
        node: NodeId,
        event: E,
    ) -> Vec<Action> {
        self.tree
            .dispatch_operation(&mut self.logic, &mut self.state, node, event)
    }

    pub fn dispatch_edit(&mut self, target: NodeId, edit: crate::TextCommand) -> Vec<Action> {
        self.tree
            .dispatch_edit(&mut self.logic, &mut self.state, target, edit)
    }

    pub fn outcome(&self) -> DispatchOutcome {
        self.tree.outcome()
    }

    /// Whether anything hears a click that is asked for here.
    pub fn takes_click(&self, node: NodeId) -> bool {
        self.tree.takes_click(node)
    }

    /// Whether anything hears keys here, and so may take an edit.
    pub fn takes_edit(&self, node: NodeId) -> bool {
        self.tree.takes_edit(node)
    }

    pub fn takes_value(&self, node: NodeId) -> bool {
        self.tree.takes_value(node)
    }

    pub fn takes_operation(&self, node: NodeId, kind: crate::OperationKind) -> bool {
        self.tree.takes_operation(node, kind)
    }

    pub fn operation_target(&self, hit: NodeId, kind: crate::OperationKind) -> Option<NodeId> {
        self.tree.operation_target(hit, kind)
    }

    pub fn focus_target(&self, hit: NodeId) -> Option<NodeId> {
        self.tree.focus_target(hit)
    }

    pub fn unavailable(&self, node: NodeId) -> Option<Unavailable> {
        self.tree.unavailable(node)
    }

    pub fn modal_scope(&self) -> Option<NodeId> {
        self.tree.modal_scope()
    }

    /// What is open over the rest, the last on top, for a host that keeps it in view.
    pub fn open_layers(&self) -> Vec<crate::OpenOver> {
        self.tree.open_layers()
    }

    /// Moves an open layer from where its styles put it. `margins` are the ones that it has on the
    /// left, right, top and bottom while it has not been moved.
    pub fn move_layer(&mut self, node: NodeId, shift: crate::Shift, margins: [f32; 4]) {
        self.tree.move_layer(node, shift, margins);
    }

    pub fn take_file_request(&mut self) -> Option<crate::FileRequest> {
        self.tree.take_file_request()
    }

    pub fn dispatch_file(&mut self, target: NodeId, event: crate::FileEvent) -> Vec<Action> {
        self.tree
            .dispatch_file(&mut self.logic, &mut self.state, target, event)
    }

    pub fn default_prevented(&self) -> bool {
        self.tree.default_prevented()
    }

    pub fn focus(&self) -> Option<NodeId> {
        self.tree.focus()
    }

    pub fn set_focus(&mut self, node: Option<NodeId>) {
        self.tree.set_focus(&mut self.logic, &mut self.state, node);
    }

    /// Whether what has the focus shows it, as `:focus-visible` has it: after a key or a request,
    /// and always where text is typed, but not after a press.
    pub fn focus_shows(&self) -> bool {
        self.tree.focus_shows()
    }

    /// Lets what has the focus show it, and what gets it next, until something is pressed. For a
    /// host, before it moves the focus for something other than a key or a press.
    pub fn show_focus(&mut self) {
        self.tree.show_focus();
    }

    pub fn focus_traverse(&mut self, forward: bool) {
        self.tree
            .focus_traverse(&mut self.logic, &mut self.state, forward);
    }

    pub fn set_focus_exits(&mut self, exits: bool) {
        self.tree.set_focus_exits(exits);
    }

    pub fn take_focus_exit(&mut self) -> Option<FocusExit> {
        self.tree.take_focus_exit()
    }

    /// What has the focus, if a host should scroll it into view: after a key, a request or an
    /// opening moved it there, and not after a press or a closing did.
    pub fn take_focus_to_show(&mut self) -> Option<NodeId> {
        self.tree.take_focus_to_show()
    }

    /// Everything that can have the focus now.
    pub fn focusables(&self) -> Vec<NodeId> {
        self.tree.focusables()
    }

    /// What Tab stops at, one after another. It passes over a `tabindex` below 0.
    pub fn tab_stops(&self) -> Vec<NodeId> {
        self.tree.tab_stops()
    }

    pub fn dispatch_key(&mut self, event: KeyEvent) -> Vec<Action> {
        self.tree
            .dispatch_key(&mut self.logic, &mut self.state, event)
    }

    pub fn dispatch_pointer_down(&mut self, target: NodeId, event: PointerEvent) -> Vec<Action> {
        self.tree
            .dispatch_pointer_down(&mut self.logic, &mut self.state, target, event)
    }

    pub fn dispatch_pointer_move(&mut self, event: PointerEvent) -> Vec<Action> {
        self.tree
            .dispatch_pointer_move(&mut self.logic, &mut self.state, event)
    }

    pub fn dispatch_pointer_up(&mut self, event: PointerEvent) -> Vec<Action> {
        self.tree
            .dispatch_pointer_up(&mut self.logic, &mut self.state, event)
    }

    pub fn pointer_capture_owner(&self) -> Option<(i32, PointerButton)> {
        self.tree.pointer_owner
    }
    pub fn dispatch_pointer_cancel(&mut self, mut event: PointerEvent) -> Vec<Action> {
        event.phase = crate::PointerPhase::Cancel;
        self.tree
            .dispatch_pointer_up(&mut self.logic, &mut self.state, event)
    }

    pub fn pointer_capture(&self) -> Option<NodeId> {
        self.tree.pointer_capture()
    }

    pub fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        self.tree.pointer_target(hit)
    }

    pub fn dispatch_hover(&mut self, target: NodeId, event: HoverEvent) -> Vec<Action> {
        self.tree
            .dispatch_hover(&mut self.logic, &mut self.state, target, event)
    }

    pub fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        self.tree.hover_target(hit)
    }

    /// A press on this element that the host answers itself. The focus goes there if it can.
    pub fn note_press(&mut self, target: NodeId) -> Vec<Action> {
        self.tree
            .note_press(&mut self.logic, &mut self.state, target)
            .0
    }

    /// The pointer is over this element now, or over nothing. A host says so on every move, and
    /// again when what lies under the pointer may have changed.
    pub fn pointer_over(&mut self, hit: Option<NodeId>) -> Vec<Action> {
        self.tree
            .pointer_over(&mut self.logic, &mut self.state, hit)
            .0
    }

    pub fn set_hover_delays(&mut self, delays: crate::HoverDelays) {
        self.tree.set_hover_delays(delays);
    }

    /// What the host has to come back for with [`Self::dispatch_wake`].
    pub fn take_wakes(&mut self) -> Vec<crate::Wake> {
        self.tree.take_wakes()
    }

    pub fn dispatch_wake(&mut self, id: u64) -> Vec<Action> {
        self.tree
            .dispatch_wake(&mut self.logic, &mut self.state, id)
            .0
    }

    pub fn dispatch_wheel(&mut self, target: NodeId, event: WheelEvent) -> Vec<Action> {
        self.tree
            .dispatch_wheel(&mut self.logic, &mut self.state, target, event)
    }

    pub fn wheel_target(&self, hit: NodeId) -> Option<NodeId> {
        self.tree.wheel_target(hit)
    }

    pub fn dom(&self) -> DomHandle {
        self.tree.dom()
    }

    pub fn root(&self) -> NodeId {
        self.tree.root()
    }

    pub fn state(&self) -> &State {
        &self.state
    }
}
