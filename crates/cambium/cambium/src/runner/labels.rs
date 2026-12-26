//! Labels and other parts that act for a control, and the item that a control points at.
use super::*;

/// Names, by its id, the control that a press on this element focuses. The parts of a control
/// that is focused as a whole carry it, such as the options of a select box.
pub const FOCUS_FOR_ATTRIBUTE: &str = "data-cambium-focus-for";

/// The element with this id that is nearest to a node, in it or around it.
fn nearest_with_id(dom: &ScriptedDom, node: NodeId, id: &str) -> Option<NodeId> {
    fn within(dom: &ScriptedDom, node: NodeId, id: &str, but: Option<NodeId>) -> Option<NodeId> {
        if attr(dom, node, "id") == Some(id) {
            return Some(node);
        }
        dom.dom_children(node)
            .filter(|child| Some(*child) != but)
            .find_map(|child| within(dom, child, id, None))
    }
    let mut searched = None;
    layers::chain(dom, node).find_map(|node| {
        let found = within(dom, node, id, searched);
        searched = Some(node);
        found
    })
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    /// What a press on this very element focuses.
    pub(super) fn focus_by_press(&self, node: NodeId) -> Option<NodeId> {
        let named = {
            let dom = self.dom.borrow();
            attr(&dom, node, FOCUS_FOR_ATTRIBUTE).and_then(|id| nearest_with_id(&dom, node, id))
        };
        named
            .and_then(|control| self.stop_at(control))
            .or_else(|| self.ctx.is_focusable(node).then_some(node))
            .or_else(|| self.labelled(node))
    }

    /// The control itself, or where Tab stops in a list.
    fn stop_at(&self, control: NodeId) -> Option<NodeId> {
        if tab_order::is_composite(&self.dom.borrow(), control) {
            return self.tab_stops_in(control).first().copied();
        }
        self.can_take_focus(control).then_some(control)
    }

    fn can_take_focus(&self, node: NodeId) -> bool {
        self.ctx.is_focusable(node) && self.unavailable(node).is_none()
    }

    /// The control that a label is for: the one it names, or else the first one in it.
    fn labelled(&self, label: NodeId) -> Option<NodeId> {
        let control = {
            let dom = self.dom.borrow();
            if &*dom.element_name(label)?.local != "label" {
                return None;
            }
            match attr(&dom, label, "for") {
                Some(id) => nearest_with_id(&dom, label, id),
                None => self.focusables_in(label).first().copied(),
            }
        };
        control.filter(|control| self.can_take_focus(*control))
    }

    /// What a click here is for. One on a label is for its control, unless something nearer
    /// hears it.
    pub(super) fn click_is_for(&self, hit: NodeId) -> NodeId {
        for node in self.heard_from(hit) {
            if self.ctx.has_click(node) || self.ctx.is_focusable(node) {
                break;
            }
            if let Some(control) = self.labelled(node) {
                return control;
            }
        }
        hit
    }

    /// The item that what has the focus points at, as a list does with its options.
    pub(super) fn active_item(&self) -> Option<NodeId> {
        let focus = self.focus?;
        let dom = self.dom.borrow();
        nearest_with_id(&dom, focus, attr(&dom, focus, "aria-activedescendant")?)
    }

    /// Answers a key or a click, and has the item shown that it led to.
    pub(super) fn showing_active_item<R>(&mut self, answer: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.active_item();
        let result = answer(self);
        let now = self.active_item();
        if now.is_some() && now != before {
            self.focus_to_show = now;
        }
        result
    }
}

#[cfg(test)]
#[path = "labels_tests.rs"]
mod tests;
