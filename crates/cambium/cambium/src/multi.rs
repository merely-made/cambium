use genet_scripted_dom::NodeId;
use layout_dom_api::{LayoutDom, LayoutDomMut};
use meristem::View;

use crate::runner::RunnerTree;
use crate::{DomHandle, GenetCtx, GenetElement, KeyEvent, PointerClick, PointerEvent, WheelEvent};

pub const WINDOW_ROOT_CLASS: &str = "window-root";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProjectionId(pub usize);

pub struct Projection<State, Logic, V, Action = ()>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub(crate) logic: Logic,
    pub(crate) tree: RunnerTree<State, V, Action>,
}

impl<State, Logic, V, Action> Projection<State, Logic, V, Action>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub fn teardown(self) {
        self.tree.teardown();
    }
}

pub struct GenetMultiRunner<State, Logic, V, Action = ()>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    state: State,
    projections: Vec<Option<Projection<State, Logic, V, Action>>>,
}

impl<State, Logic, V, Action> GenetMultiRunner<State, Logic, V, Action>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub fn new(state: State) -> Self {
        Self {
            state,
            projections: Vec::new(),
        }
    }

    pub fn push_projection(&mut self, dom: DomHandle, mut logic: Logic) -> ProjectionId {
        let tree = RunnerTree::build(dom, &mut logic, &mut self.state);
        let id = ProjectionId(self.projections.len());
        self.projections.push(Some(Projection { logic, tree }));
        id
    }

    pub fn push_forest_projection(&mut self, dom: DomHandle, mut logic: Logic) -> ProjectionId {
        let window_root = {
            let mut d = dom.borrow_mut();
            let doc = d.document();
            let root = d.create_element(crate::html_qual("div"));
            d.set_attribute(root, crate::attr_qual("class"), WINDOW_ROOT_CLASS);
            d.insert_before(doc, root, None);
            root
        };
        let tree = RunnerTree::build_at(dom, window_root, &mut logic, &mut self.state);
        let id = ProjectionId(self.projections.len());
        self.projections.push(Some(Projection { logic, tree }));
        id
    }

    pub fn window_root(&self, id: ProjectionId) -> Option<NodeId> {
        self.projection(id).map(|p| p.tree.mount())
    }

    pub fn remove_projection(&mut self, id: ProjectionId) {
        if let Some(slot) = self.projections.get_mut(id.0)
            && let Some(projection) = slot.take()
        {
            let (dom, mount) = (projection.tree.dom(), projection.tree.mount());
            projection.tree.teardown();
            let mut d = dom.borrow_mut();
            if mount != d.document() && d.is_live(mount) {
                d.remove(mount);
            }
        }
    }

    pub fn projection_count(&self) -> usize {
        self.projections.iter().flatten().count()
    }

    pub fn update(&mut self, f: impl FnOnce(&mut State)) {
        f(&mut self.state);
        self.rebuild_all();
    }

    pub fn update_local(&mut self, id: ProjectionId, f: impl FnOnce(&mut State)) {
        f(&mut self.state);
        let Self {
            state, projections, ..
        } = self;
        if let Some(Some(projection)) = projections.get_mut(id.0) {
            projection.tree.rebuild(&mut projection.logic, state);
        }
    }

    fn rebuild_all(&mut self) {
        let Self {
            state, projections, ..
        } = self;
        for projection in projections.iter_mut().flatten() {
            projection.tree.rebuild(&mut projection.logic, state);
        }
    }

    fn rebuild_others(&mut self, skip: ProjectionId) {
        let Self {
            state, projections, ..
        } = self;
        for (index, projection) in projections.iter_mut().enumerate() {
            if index == skip.0 {
                continue;
            }
            if let Some(projection) = projection {
                projection.tree.rebuild(&mut projection.logic, state);
            }
        }
    }

    pub fn dispatch_click(
        &mut self,
        id: ProjectionId,
        target: NodeId,
        event: PointerClick,
    ) -> Vec<Action> {
        let actions = {
            let Self {
                state, projections, ..
            } = self;
            let Some(Some(projection)) = projections.get_mut(id.0) else {
                return Vec::new();
            };
            projection
                .tree
                .dispatch_click(&mut projection.logic, state, target, event)
        };
        self.rebuild_others(id);
        actions
    }

    pub fn dispatch_key(&mut self, id: ProjectionId, event: KeyEvent) -> Vec<Action> {
        let actions = {
            let Self {
                state, projections, ..
            } = self;
            let Some(Some(projection)) = projections.get_mut(id.0) else {
                return Vec::new();
            };
            projection
                .tree
                .dispatch_key(&mut projection.logic, state, event)
        };
        self.rebuild_others(id);
        actions
    }

    pub fn dispatch_pointer_down(
        &mut self,
        id: ProjectionId,
        target: NodeId,
        event: PointerEvent,
    ) -> Vec<Action> {
        let actions = {
            let Self {
                state, projections, ..
            } = self;
            let Some(Some(projection)) = projections.get_mut(id.0) else {
                return Vec::new();
            };
            projection
                .tree
                .dispatch_pointer_down(&mut projection.logic, state, target, event)
        };
        self.rebuild_others(id);
        actions
    }

    pub fn dispatch_pointer_move(&mut self, id: ProjectionId, event: PointerEvent) -> Vec<Action> {
        let actions = {
            let Self {
                state, projections, ..
            } = self;
            let Some(Some(projection)) = projections.get_mut(id.0) else {
                return Vec::new();
            };
            projection
                .tree
                .dispatch_pointer_move(&mut projection.logic, state, event)
        };
        self.rebuild_others(id);
        actions
    }

    pub fn dispatch_pointer_up(&mut self, id: ProjectionId, event: PointerEvent) -> Vec<Action> {
        let actions = {
            let Self {
                state, projections, ..
            } = self;
            let Some(Some(projection)) = projections.get_mut(id.0) else {
                return Vec::new();
            };
            projection
                .tree
                .dispatch_pointer_up(&mut projection.logic, state, event)
        };
        self.rebuild_others(id);
        actions
    }

    pub fn dispatch_wheel(
        &mut self,
        id: ProjectionId,
        target: NodeId,
        event: WheelEvent,
    ) -> Vec<Action> {
        let actions = {
            let Self {
                state, projections, ..
            } = self;
            let Some(Some(projection)) = projections.get_mut(id.0) else {
                return Vec::new();
            };
            projection
                .tree
                .dispatch_wheel(&mut projection.logic, state, target, event)
        };
        self.rebuild_others(id);
        actions
    }

    pub fn projection_ids(&self) -> impl Iterator<Item = ProjectionId> + '_ {
        self.projections
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| slot.as_ref().map(|_| ProjectionId(index)))
    }

    pub fn dispatch_value(
        &mut self,
        id: ProjectionId,
        target: NodeId,
        event: crate::ValueEvent,
    ) -> Vec<Action> {
        let actions = {
            let Self {
                state, projections, ..
            } = self;
            let Some(Some(projection)) = projections.get_mut(id.0) else {
                return Vec::new();
            };
            projection
                .tree
                .dispatch_value(&mut projection.logic, state, target, event)
        };
        self.rebuild_others(id);
        actions
    }

    pub fn take_file_request(&mut self, id: ProjectionId) -> Option<crate::FileRequest> {
        self.projections
            .get_mut(id.0)
            .and_then(Option::as_mut)
            .and_then(|projection| projection.tree.take_file_request())
    }

    pub fn dispatch_file(
        &mut self,
        id: ProjectionId,
        target: NodeId,
        event: crate::FileEvent,
    ) -> Vec<Action> {
        let actions = {
            let Self {
                state, projections, ..
            } = self;
            let Some(Some(projection)) = projections.get_mut(id.0) else {
                return Vec::new();
            };
            projection
                .tree
                .dispatch_file(&mut projection.logic, state, target, event)
        };
        self.rebuild_others(id);
        actions
    }

    pub fn dispatch_hover(
        &mut self,
        id: ProjectionId,
        target: NodeId,
        event: crate::HoverEvent,
    ) -> Vec<Action> {
        let actions = {
            let Self {
                state, projections, ..
            } = self;
            let Some(Some(projection)) = projections.get_mut(id.0) else {
                return Vec::new();
            };
            projection
                .tree
                .dispatch_hover(&mut projection.logic, state, target, event)
        };
        self.rebuild_others(id);
        actions
    }

    pub fn note_press(&mut self, id: ProjectionId, target: NodeId) -> Vec<Action> {
        let Some(Some(projection)) = self.projections.get_mut(id.0) else {
            return Vec::new();
        };
        let Projection { logic, tree } = projection;
        let (actions, heard) = tree.note_press(logic, &mut self.state, target);
        if heard {
            self.rebuild_others(id);
        }
        actions
    }

    pub fn pointer_over(&mut self, id: ProjectionId, hit: Option<NodeId>) -> Vec<Action> {
        let Some(Some(projection)) = self.projections.get_mut(id.0) else {
            return Vec::new();
        };
        let Projection { logic, tree } = projection;
        let (actions, heard) = tree.pointer_over(logic, &mut self.state, hit);
        if heard {
            self.rebuild_others(id);
        }
        actions
    }

    pub fn set_hover_delays(&mut self, id: ProjectionId, delays: crate::HoverDelays) {
        if let Some(Some(projection)) = self.projections.get_mut(id.0) {
            projection.tree.set_hover_delays(delays);
        }
    }

    pub fn take_focus_to_show(&mut self, id: ProjectionId) -> Option<NodeId> {
        let projection = self.projections.get_mut(id.0)?.as_mut()?;
        projection.tree.take_focus_to_show()
    }

    pub fn take_wakes(&mut self, id: ProjectionId) -> Vec<crate::Wake> {
        match self.projections.get_mut(id.0) {
            Some(Some(projection)) => projection.tree.take_wakes(),
            _ => Vec::new(),
        }
    }

    pub fn dispatch_wake(&mut self, id: ProjectionId, wake: u64) -> Vec<Action> {
        let Some(Some(projection)) = self.projections.get_mut(id.0) else {
            return Vec::new();
        };
        let Projection { logic, tree } = projection;
        let (actions, heard) = tree.dispatch_wake(logic, &mut self.state, wake);
        if heard {
            self.rebuild_others(id);
        }
        actions
    }

    pub fn dispatch_activation(
        &mut self,
        id: ProjectionId,
        target: NodeId,
        event: crate::PointerClick,
    ) -> Vec<Action> {
        let Self {
            state, projections, ..
        } = self;
        let Some(Some(projection)) = projections.get_mut(id.0) else {
            return Vec::new();
        };
        let actions =
            projection
                .tree
                .dispatch_activation(&mut projection.logic, state, target, event);
        self.rebuild_others(id);
        actions
    }

    pub fn dispatch_operation<E: crate::Operation>(
        &mut self,
        id: ProjectionId,
        node: NodeId,
        event: E,
    ) -> Vec<Action> {
        let Self {
            state, projections, ..
        } = self;
        let Some(Some(projection)) = projections.get_mut(id.0) else {
            return Vec::new();
        };
        let actions = projection
            .tree
            .dispatch_operation(&mut projection.logic, state, node, event);
        self.rebuild_others(id);
        actions
    }

    pub fn dispatch_edit(
        &mut self,
        id: ProjectionId,
        target: NodeId,
        edit: crate::TextCommand,
    ) -> Vec<Action> {
        let Self {
            state, projections, ..
        } = self;
        let Some(Some(projection)) = projections.get_mut(id.0) else {
            return Vec::new();
        };
        let actions = projection
            .tree
            .dispatch_edit(&mut projection.logic, state, target, edit);
        self.rebuild_others(id);
        actions
    }

    pub fn outcome(&self, id: ProjectionId) -> crate::DispatchOutcome {
        self.projection(id)
            .map(|p| p.tree.outcome())
            .unwrap_or_default()
    }

    pub fn takes_click(&self, id: ProjectionId, node: NodeId) -> bool {
        self.projection(id)
            .is_some_and(|p| p.tree.takes_click(node))
    }

    pub fn takes_edit(&self, id: ProjectionId, node: NodeId) -> bool {
        self.projection(id).is_some_and(|p| p.tree.takes_edit(node))
    }

    pub fn takes_value(&self, id: ProjectionId, node: NodeId) -> bool {
        self.projection(id)
            .is_some_and(|p| p.tree.takes_value(node))
    }

    pub fn takes_operation(
        &self,
        id: ProjectionId,
        node: NodeId,
        kind: crate::OperationKind,
    ) -> bool {
        self.projection(id)
            .is_some_and(|p| p.tree.takes_operation(node, kind))
    }

    pub fn operation_target(
        &self,
        id: ProjectionId,
        hit: NodeId,
        kind: crate::OperationKind,
    ) -> Option<NodeId> {
        self.projection(id)
            .and_then(|p| p.tree.operation_target(hit, kind))
    }

    pub fn unavailable(&self, id: ProjectionId, node: NodeId) -> Option<crate::Unavailable> {
        self.projection(id)
            .map_or(Some(crate::Unavailable::Gone), |p| p.tree.unavailable(node))
    }

    pub fn modal_scope(&self, id: ProjectionId) -> Option<NodeId> {
        self.projection(id)?.tree.modal_scope()
    }

    pub fn open_layers(&self, id: ProjectionId) -> Vec<(NodeId, f32)> {
        self.projection(id)
            .map_or_else(Vec::new, |p| p.tree.open_layers())
    }

    pub fn move_layer(&mut self, id: ProjectionId, node: NodeId, by: f32, margins: (f32, f32)) {
        if let Some(Some(projection)) = self.projections.get_mut(id.0) {
            projection.tree.move_layer(node, by, margins);
        }
    }

    pub fn focus_target(&self, id: ProjectionId, hit: NodeId) -> Option<NodeId> {
        self.projection(id).and_then(|p| p.tree.focus_target(hit))
    }

    pub fn focusables(&self, id: ProjectionId) -> Vec<NodeId> {
        self.projection(id)
            .map(|p| p.tree.focusables())
            .unwrap_or_default()
    }

    pub fn tab_stops(&self, id: ProjectionId) -> Vec<NodeId> {
        self.projection(id)
            .map(|p| p.tree.tab_stops())
            .unwrap_or_default()
    }

    pub fn dom(&self, id: ProjectionId) -> Option<DomHandle> {
        self.projection(id).map(|p| p.tree.dom())
    }

    pub fn root(&self, id: ProjectionId) -> Option<NodeId> {
        self.projection(id).map(|p| p.tree.root())
    }

    pub fn focus(&self, id: ProjectionId) -> Option<NodeId> {
        self.projection(id).and_then(|p| p.tree.focus())
    }

    pub fn set_focus(&mut self, id: ProjectionId, node: Option<NodeId>) {
        let Self {
            state, projections, ..
        } = self;
        if let Some(Some(projection)) = projections.get_mut(id.0) {
            projection
                .tree
                .set_focus(&mut projection.logic, state, node);
        }
        self.rebuild_others(id);
    }

    pub fn default_prevented(&self, id: ProjectionId) -> bool {
        self.projection(id)
            .is_some_and(|p| p.tree.default_prevented())
    }

    pub fn pointer_target(&self, id: ProjectionId, hit: NodeId) -> Option<NodeId> {
        self.projection(id).and_then(|p| p.tree.pointer_target(hit))
    }

    pub fn hover_target(&self, id: ProjectionId, hit: NodeId) -> Option<NodeId> {
        self.projection(id).and_then(|p| p.tree.hover_target(hit))
    }

    pub fn wheel_target(&self, id: ProjectionId, hit: NodeId) -> Option<NodeId> {
        self.projection(id).and_then(|p| p.tree.wheel_target(hit))
    }

    pub fn pointer_capture_owner(&self, id: ProjectionId) -> Option<(i32, crate::PointerButton)> {
        self.projection(id)
            .and_then(|p| p.tree.pointer_capture_owner())
    }

    pub fn pointer_capture(&self, id: ProjectionId) -> Option<NodeId> {
        self.projection(id).and_then(|p| p.tree.pointer_capture())
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    fn projection(&self, id: ProjectionId) -> Option<&Projection<State, Logic, V, Action>> {
        self.projections.get(id.0).and_then(Option::as_ref)
    }
}

#[cfg(test)]
#[path = "multi_tests.rs"]
mod tests;
