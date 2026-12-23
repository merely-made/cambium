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

    pub fn focus_target(&self, id: ProjectionId, hit: NodeId) -> Option<NodeId> {
        self.projection(id).and_then(|p| p.tree.focus_target(hit))
    }

    pub fn focusables(&self, id: ProjectionId) -> Vec<NodeId> {
        self.projection(id)
            .map(|p| p.tree.focusables())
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
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::LayoutDom;

    use super::*;
    use crate::{AnyView, GenetElement, el};

    type V = Box<dyn AnyView<i32, (), GenetCtx, GenetElement>>;
    fn lens(label: &'static str) -> impl FnMut(&i32) -> V {
        move |n: &i32| Box::new(el::<_, i32, ()>("div", format!("{label}:{n}")))
    }

    #[test]
    fn forest_projections_share_one_document_as_window_root_siblings() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner: GenetMultiRunner<i32, _, V, ()> = GenetMultiRunner::new(0);
        let a = runner.push_forest_projection(dom.clone(), lens("A"));
        let b = runner.push_forest_projection(dom.clone(), lens("B"));

        let d = dom.borrow();
        let doc = d.document();
        let root_a = runner.window_root(a).unwrap();
        let root_b = runner.window_root(b).unwrap();
        assert_ne!(root_a, root_b, "distinct window-roots");
        let children: Vec<_> = d.dom_children(doc).collect();
        assert!(children.contains(&root_a) && children.contains(&root_b));
        assert_eq!(
            children.len(),
            2,
            "exactly the two window-roots under the doc"
        );
        assert!(d.all_with_class(doc, WINDOW_ROOT_CLASS).len() == 2);
        assert!(
            d.dom_children(root_a).next().is_some(),
            "A built content under A's root"
        );
        assert!(
            d.dom_children(root_b).next().is_some(),
            "B built content under B's root"
        );
    }

    #[test]
    fn n_doms_projections_keep_their_own_document_root() {
        let dom_a: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let dom_b: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner: GenetMultiRunner<i32, _, V, ()> = GenetMultiRunner::new(0);
        let a = runner.push_projection(dom_a.clone(), lens("A"));
        let _b = runner.push_projection(dom_b.clone(), lens("B"));
        assert_eq!(runner.window_root(a), Some(dom_a.borrow().document()));
    }

    #[test]
    fn one_update_refreshes_every_forest_window() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner: GenetMultiRunner<i32, _, V, ()> = GenetMultiRunner::new(0);
        let a = runner.push_forest_projection(dom.clone(), lens("A"));
        let b = runner.push_forest_projection(dom.clone(), lens("B"));
        runner.update(|n| *n = 7);
        let d = dom.borrow();
        let text_under = |root: NodeId| -> String {
            let mut out = String::new();
            let mut stack: Vec<NodeId> = d.dom_children(root).collect();
            while let Some(n) = stack.pop() {
                if let Some(t) = d.text(n) {
                    out.push_str(t);
                }
                stack.extend(d.dom_children(n));
            }
            out
        };
        assert!(text_under(runner.window_root(a).unwrap()).contains("A:7"));
        assert!(text_under(runner.window_root(b).unwrap()).contains("B:7"));
    }
}
