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

    pub(crate) fn operation_target(&self, hit: NodeId, kind: OperationKind) -> Option<NodeId> {
        if !self.node_is_admitted(hit) {
            return None;
        }
        let dom = self.dom.borrow();
        let mut current = Some(hit);
        while let Some(node) = current {
            if self.takes_operation(node, kind) {
                return Some(node);
            }
            current = dom.parent(node);
        }
        None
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
        if !event.reaches_blocked()
            && !node_is_accessibility_admitted_in_dom(&self.dom.borrow(), node)
        {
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
        self.click(logic, state, target, event, true)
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
        if !node_is_accessibility_admitted_in_dom(&self.dom.borrow(), target) {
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
