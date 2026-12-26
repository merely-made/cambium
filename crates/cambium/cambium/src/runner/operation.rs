use super::*;
use crate::propagation::EditProgress;
use crate::{Operation, OperationKind, TextCommand};

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub(crate) fn takes_value(&self, node: NodeId) -> bool {
        self.ctx.value_handler(node).is_some()
    }

    pub(crate) fn takes_operation(&self, node: NodeId, kind: OperationKind) -> bool {
        self.ctx.operation_handler(node, kind).is_some()
    }

    /// Whether anything hears a click that is asked for here.
    pub(crate) fn takes_click(&self, node: NodeId) -> bool {
        let node = self.click_is_for(node);
        self.enabled_taker(node, |node| self.ctx.has_click(node))
            .is_some()
    }

    /// Whether anything hears keys here, and so may take an edit.
    pub(crate) fn takes_edit(&self, node: NodeId) -> bool {
        self.enabled_taker(node, |node| self.ctx.has_key(node))
            .is_some()
    }

    pub(crate) fn operation_target(&self, hit: NodeId, kind: OperationKind) -> Option<NodeId> {
        self.enabled_taker(hit, |node| self.takes_operation(node, kind))
    }

    pub(crate) fn dispatch_operation<E: Operation>(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        node: NodeId,
        event: E,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.last_outcome = DispatchOutcome::Unhandled;
        self.scrub_dead_interaction_handles();
        if !event.reaches_blocked() && !self.takes_requests(node) {
            self.last_outcome = DispatchOutcome::Refused;
            return Vec::new();
        }
        let Some(path) = self
            .ctx
            .operation_handler(node, E::KIND)
            .map(<[ViewId]>::to_vec)
        else {
            return Vec::new();
        };
        let actions = self.deliver(state, path, DynMessage::new(event));
        self.rebuild(logic, state);
        actions
    }

    pub(crate) fn dispatch_activation(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        event: PointerClick,
    ) -> Vec<Action> {
        self.showing_active_item(|tree| tree.click(logic, state, target, event, ClickFrom::Request))
    }

    pub(crate) fn dispatch_edit(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        edit: TextCommand,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.last_outcome = DispatchOutcome::Unhandled;
        self.scrub_dead_interaction_handles();
        if !self.takes_requests(target) {
            self.last_outcome = DispatchOutcome::Refused;
            return Vec::new();
        }
        let event = KeyEvent::carrying(edit);
        let foreign = self.foreign.take();
        let walk = self.walk(state, target, "keydown", true, Some(&event.prop), &|| {
            DynMessage::new(event.clone())
        });
        self.foreign = foreign;
        self.last_outcome = match event.prop.edit() {
            EditProgress::Offered => DispatchOutcome::Unhandled,
            EditProgress::Unchanged => DispatchOutcome::Unchanged,
            EditProgress::Taken => DispatchOutcome::Handled,
        };
        if walk.invoked > 0 {
            if self.focus == Some(target) {
                self.prepared_ime_commit = None;
                self.ime_preedit = None;
            }
            self.rebuild(logic, state);
        }
        walk.actions
    }
}
