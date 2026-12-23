//! `disabled` takes an element out of use, with all it contains, as it does in HTML. Nothing in
//! there hears a press, a key or a request, and Tab passes it over. It can still be pointed at,
//! so a tip can say why it is off.
//!
//! `aria-disabled` only says so. What a press then does is up to the app, which may explain.
use super::*;

pub const DISABLED_ATTRIBUTE: &str = "disabled";

/// The outermost disabled element at or above a node.
pub(super) fn disabled_at(dom: &ScriptedDom, node: NodeId) -> Option<NodeId> {
    let mut found = None;
    let mut current = Some(node);
    while let Some(node) = current {
        if attr(dom, node, DISABLED_ATTRIBUTE).is_some() {
            found = Some(node);
        }
        current = dom.parent(node);
    }
    found
}

/// The elements between a target and the outermost disabled one around it, both included.
pub(super) fn muted(dom: &ScriptedDom, target: NodeId) -> Vec<NodeId> {
    let Some(top) = disabled_at(dom, target) else {
        return Vec::new();
    };
    let mut chain = vec![target];
    while let Some(&last) = chain.last()
        && last != top
        && let Some(parent) = dom.parent(last)
    {
        chain.push(parent);
    }
    chain
}

/// The first element from a node upwards that takes something.
pub(super) fn climb(
    dom: &ScriptedDom,
    from: Option<NodeId>,
    takes: impl Fn(NodeId) -> bool,
) -> Option<NodeId> {
    let mut current = from;
    while let Some(node) = current {
        if takes(node) {
            return Some(node);
        }
        current = dom.parent(node);
    }
    None
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub(super) fn is_disabled(&self, node: NodeId) -> bool {
        disabled_at(&self.dom.borrow(), node).is_some()
    }

    /// Whether a request made for this node alone may reach it.
    pub(super) fn takes_requests(&self, node: NodeId) -> bool {
        let dom = self.dom.borrow();
        node_is_accessibility_admitted_in_dom(&dom, node) && disabled_at(&dom, node).is_none()
    }

    /// The nearest enabled element at or above a hit that takes something.
    pub(super) fn enabled_taker(
        &self,
        hit: NodeId,
        takes: impl Fn(NodeId) -> bool,
    ) -> Option<NodeId> {
        if !self.node_is_admitted(hit) {
            return None;
        }
        let dom = self.dom.borrow();
        let from = match disabled_at(&dom, hit) {
            Some(top) => dom.parent(top),
            None => Some(hit),
        };
        climb(&dom, from, takes)
    }
}

#[cfg(test)]
#[path = "disabled_tests.rs"]
mod tests;
