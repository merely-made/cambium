//! Toolbars: the buttons in one share a Tab stop, and the arrow keys go from one to the next.
use super::*;
use crate::{ListAxis, ListNavigation};

/// Makes an element's buttons, links, check boxes and switches share one Tab stop. The runner
/// writes here which of them had the focus last.
pub const ONE_STOP_ATTRIBUTE: &str = "data-cambium-one-stop";

/// Parts of a page that have Tab stops of their own, besides lists.
const APART: [&str; 4] = ["alertdialog", "dialog", "region", "tabpanel"];

fn is_bar(dom: &ScriptedDom, node: NodeId) -> bool {
    attr(dom, node, ONE_STOP_ATTRIBUTE).is_some()
}

fn is_apart(dom: &ScriptedDom, node: NodeId) -> bool {
    tab_order::is_composite(dom, node)
        || attr(dom, node, "role").is_some_and(|role| APART.contains(&role))
}

/// The controls under a node that share the stop. The one that has the focus is among them even if
/// it was turned off since.
fn sharing(dom: &ScriptedDom, under: NodeId, focus: Option<NodeId>) -> Vec<NodeId> {
    let mut found = Vec::new();
    for child in dom.dom_children(under) {
        let is_out = cells::is_out_of_use(dom, child);
        if is_apart(dom, child) {
            continue;
        }
        if attr(dom, child, crate::FOCUSABLE_ATTRIBUTE).is_some()
            && cells::is_only_pressed(dom, child)
        {
            let counts = !is_out && !tab_order::tab_passes_over(dom, child);
            if counts || focus == Some(child) {
                found.push(child);
            }
        } else if !is_out {
            found.extend(sharing(dom, child, focus));
        }
    }
    found
}

/// If a node is a toolbar, the controls in it that Tab passes over.
pub(super) fn passed_over(dom: &ScriptedDom, node: NodeId) -> Vec<NodeId> {
    if !is_bar(dom, node) {
        return Vec::new();
    }
    let mut over = sharing(dom, node, None);
    let last = attr(dom, node, ONE_STOP_ATTRIBUTE).and_then(|id| id.parse().ok());
    let stop = over.iter().position(|node| Some(node.raw()) == last);
    if !over.is_empty() {
        over.remove(stop.unwrap_or(0));
    }
    over
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    fn toolbar_around(&self, node: NodeId) -> Option<NodeId> {
        let dom = self.dom.borrow();
        layers::chain(&dom, node).find(|around| is_bar(&dom, *around))
    }

    /// The buttons of a group are Tab stops of their own, and only the arrow keys are as in a toolbar.
    fn button_group_around(&self, node: NodeId) -> Option<NodeId> {
        let dom = self.dom.borrow();
        layers::chain(&dom, node)
            .find(|around| attr(&dom, *around, crate::BUTTON_GROUP_ATTRIBUTE).is_some())
    }

    /// Tab comes back to the control of a toolbar that had the focus last.
    pub(super) fn keep_as_stop(&self, node: NodeId) {
        let Some(bar) = self.toolbar_around(node) else {
            return;
        };
        let mut dom = self.dom.borrow_mut();
        if sharing(&dom, bar, None).contains(&node) {
            let name = crate::attr_qual(ONE_STOP_ATTRIBUTE);
            dom.set_attribute(bar, name, &node.raw().to_string());
        }
    }

    /// Where a key leads from a control of a toolbar, if it goes through one.
    pub(super) fn along_toolbar(&self, from: NodeId, event: &KeyEvent) -> Option<NodeId> {
        let bar = self
            .toolbar_around(from)
            .or_else(|| self.button_group_around(from))?;
        let dom = self.dom.borrow();
        let sharing = sharing(&dom, bar, Some(from));
        let at = sharing.iter().position(|node| *node == from)?;
        let axis = match attr(&dom, bar, "aria-orientation") {
            Some("vertical") => ListAxis::Vertical,
            _ => ListAxis::Horizontal,
        };
        let row = ListNavigation::new(sharing.len())
            .wrapping()
            .with_axis(axis);
        let to = sharing[row.go(event, Some(at), |_| true)?];
        (to != from && self.ctx.is_focusable(to)).then_some(to)
    }
}

#[cfg(test)]
#[path = "toolbar_tests.rs"]
mod tests;
