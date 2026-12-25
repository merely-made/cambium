//! What is open over the rest, the last on top: focus scopes, and what Escape closes.
use super::*;
use crate::{BESIDE_MODAL_ATTRIBUTE, MODAL_ATTRIBUTE};
use crate::{FocusScope, InitialFocus, OverlayDismiss};

pub(super) struct OpenLayer {
    pub(super) node: NodeId,
    scope: Option<FocusScope>,
    /// What had the focus when it opened, and everything around that.
    opener: Vec<NodeId>,
}

pub(super) struct Settled {
    /// Where the focus belongs now.
    pub focus: Option<NodeId>,
    /// Something opened or closed.
    pub changed: bool,
    /// The focus went into something that opened.
    pub entered: bool,
}

/// Why an element cannot be used now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unavailable {
    Gone,
    Hidden,
    /// Something opened over it has to be closed first.
    Behind,
    Disabled,
}

/// How far out something that happens at an element is heard.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Reach {
    Everywhere,
    Within(NodeId),
    Nowhere,
}

/// Whether `BESIDE_MODAL_ATTRIBUTE` keeps an element in use beside this open scope.
pub fn stays_beside<D: LayoutDom>(dom: &D, node: D::NodeId, scope: D::NodeId) -> bool {
    let value = |node, name| dom.attribute(node, &Namespace::from(""), &LocalName::from(name));
    match value(node, BESIDE_MODAL_ATTRIBUTE) {
        Some("any") => true,
        Some("group") => {
            // A scope inside another one belongs to that one's content, not to the group.
            let mut around = std::iter::successors(dom.parent(scope), |&node| dom.parent(node));
            let ends = |at: &D::NodeId| *at == node || value(*at, MODAL_ATTRIBUTE).is_some();
            around.find(ends) == Some(node)
        },
        _ => false,
    }
}

/// A node and everything around it, from inside out.
pub(super) fn chain(dom: &ScriptedDom, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    std::iter::successors(Some(node), |&node| dom.parent(node))
}

fn in_document_order(dom: &ScriptedDom, nodes: &mut [NodeId]) {
    let place = |node| {
        let mut place: Vec<usize> = chain(dom, node)
            .map(|node| {
                let parent = dom.parent(node);
                parent.map_or(0, |parent| {
                    let mut children = dom.dom_children(parent).into_iter();
                    children.position(|child| child == node).unwrap_or(0)
                })
            })
            .collect();
        place.reverse();
        place
    };
    if nodes.len() > 1 {
        nodes.sort_by_cached_key(|node| place(*node));
    }
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    /// The open scopes that contain, the last on top.
    fn containing(&self) -> impl DoubleEndedIterator<Item = NodeId> + '_ {
        let contains = |layer: &&OpenLayer| layer.scope.is_some_and(|scope| scope.contain);
        self.layers.iter().filter(contains).map(|layer| layer.node)
    }

    /// The open scope that everything outside has to wait for.
    pub(crate) fn modal_scope(&self) -> Option<NodeId> {
        self.containing().next_back()
    }

    pub(super) fn reach(&self, node: NodeId) -> Reach {
        let Some(scope) = self.modal_scope() else {
            return Reach::Everywhere;
        };
        let dom = self.dom.borrow();
        let mut beside = None;
        for node in chain(&dom, node) {
            if node == scope {
                return Reach::Within(scope);
            }
            if stays_beside(&*dom, node, scope) {
                beside = Some(node);
            }
        }
        beside.map_or(Reach::Nowhere, Reach::Within)
    }

    pub(super) fn is_inside(&self, scope: NodeId, node: NodeId) -> bool {
        chain(&self.dom.borrow(), node).any(|node| node == scope)
    }

    /// What hears something that happens at a node, from inside out.
    pub(super) fn heard_from(&self, node: NodeId) -> Vec<NodeId> {
        let last = match self.reach(node) {
            Reach::Everywhere => None,
            Reach::Within(last) => Some(last),
            Reach::Nowhere => return Vec::new(),
        };
        let mut heard = Vec::new();
        for node in chain(&self.dom.borrow(), node) {
            heard.push(node);
            if Some(node) == last {
                break;
            }
        }
        heard
    }

    /// What lies around a node but hears nothing of it.
    pub(super) fn out_of_reach(&self, node: NodeId) -> Vec<NodeId> {
        if self.modal_scope().is_none() {
            return Vec::new();
        }
        let heard = self.heard_from(node).len();
        chain(&self.dom.borrow(), node).skip(heard).collect()
    }

    pub(crate) fn unavailable(&self, node: NodeId) -> Option<Unavailable> {
        let dom = self.dom.borrow();
        if !dom.is_live(node) {
            Some(Unavailable::Gone)
        } else if !node_is_admitted_in_dom(&dom, node) {
            Some(Unavailable::Hidden)
        } else if self.reach(node) == Reach::Nowhere {
            Some(Unavailable::Behind)
        } else if disabled::disabled_at(&dom, node).is_some() {
            Some(Unavailable::Disabled)
        } else {
            None
        }
    }

    /// The outcome of what found nobody to hear it.
    pub(super) fn unheard(&self, node: NodeId) -> DispatchOutcome {
        match self.unavailable(node) {
            Some(_) => DispatchOutcome::Refused,
            None => DispatchOutcome::Unhandled,
        }
    }

    fn is_open(&self, node: NodeId) -> bool {
        self.ctx.is_layer(node) && node_is_admitted_in_dom(&self.dom.borrow(), node)
    }

    /// The topmost layer that can be dismissed without going through a scope that contains.
    pub(super) fn dismissable(&self) -> Option<NodeId> {
        for layer in self.layers.iter().rev() {
            if self.takes_operation(layer.node, OverlayDismiss::KIND) {
                return Some(layer.node);
            }
            if layer.scope.is_some_and(|scope| scope.contain) {
                break;
            }
        }
        None
    }

    /// The nearest thing to what had the focus that can still have it.
    fn way_back(&self, opener: &[NodeId]) -> Option<NodeId> {
        let takes = |(at, &node): (usize, &NodeId)| {
            self.unavailable(node).is_none()
                && (at == 0 || self.ctx.is_focusable(node) || self.is_scope(node))
        };
        let mut around = opener.iter().enumerate();
        around.find(|item| takes(*item)).map(|(_, node)| *node)
    }

    fn is_scope(&self, node: NodeId) -> bool {
        let mut layers = self.layers.iter();
        layers.any(|layer| layer.node == node && layer.scope.is_some())
    }

    fn entry(&self, node: NodeId, scope: FocusScope) -> Option<NodeId> {
        match scope.initial {
            InitialFocus::First => {
                let first = self.tab_stops_in(node).first().copied();
                Some(first.unwrap_or(node))
            },
            InitialFocus::Container => Some(node),
            InitialFocus::Requested => scope.contain.then_some(node),
        }
    }

    /// Follows what opened and what closed since the last time. `around` is what had the focus
    /// before, and everything around that.
    pub(super) fn settle_layers(&mut self, around: &[NodeId]) -> Settled {
        let mut closed = Vec::new();
        let mut at = 0;
        while let Some(node) = self.layers.get(at).map(|layer| layer.node) {
            if self.is_open(node) {
                self.layers[at].scope = self.ctx.scope(node);
                at += 1;
                continue;
            }
            let layer = self.layers.remove(at);
            for above in &mut self.layers[at..] {
                if above.opener.is_empty() || above.opener.contains(&node) {
                    above.opener.clone_from(&layer.opener);
                }
            }
            closed.push(layer);
        }

        let had = self.focus;
        let mut focus = had.filter(|node| self.node_is_admitted(*node));
        if focus.is_none() || closed.iter().any(|layer| around.contains(&layer.node)) {
            let mut returning = closed
                .iter()
                .filter(|layer| layer.scope.is_some_and(|scope| scope.restore));
            focus = returning
                .find_map(|layer| self.way_back(&layer.opener))
                .or(focus);
        }
        if focus.is_none() && had.is_some() {
            focus = self.kept_in_list(around);
        }

        let mut opened: Vec<NodeId> = self
            .ctx
            .layers()
            .filter(|node| self.layers.iter().all(|layer| layer.node != *node))
            .filter(|node| self.is_open(*node))
            .collect();
        in_document_order(&self.dom.borrow(), &mut opened);
        let changed = !closed.is_empty() || !opened.is_empty();
        let mut entered = false;
        let mut opener = match focus {
            Some(node) => chain(&self.dom.borrow(), node).collect(),
            None => around.to_vec(),
        };
        for node in opened {
            let scope = self.ctx.scope(node);
            self.layers.push(OpenLayer {
                node,
                scope,
                opener: std::mem::take(&mut opener),
            });
            if let Some(scope) = scope
                && self.reach(node) != Reach::Nowhere
                && !focus.is_some_and(|focus| self.is_inside(node, focus))
            {
                let entry = self.entry(node, scope);
                entered |= entry.is_some();
                focus = entry.or(focus);
            }
        }
        self.mark_modal();

        let stayed_out = had.is_none() && closed.is_empty() && focus.is_none();
        if !stayed_out && !focus.is_some_and(|node| self.node_is_admitted(node)) {
            focus = self.modal_scope();
        }
        Settled {
            focus,
            changed,
            entered,
        }
    }

    fn mark_modal(&mut self) {
        let modal: Vec<NodeId> = self.containing().collect();
        let marked = std::mem::replace(&mut self.marked_modal, modal.clone());
        let mark = crate::attr_qual(MODAL_ATTRIBUTE);
        let mut dom = self.dom.borrow_mut();
        for node in marked.iter().filter(|node| !modal.contains(node)) {
            if dom.is_live(*node) {
                dom.remove_attribute(*node, mark.clone());
            }
        }
        for node in &modal {
            let on_top = modal.last() == Some(node);
            if !marked.contains(node) || on_top != (marked.last() == Some(node)) {
                dom.set_attribute(*node, mark.clone(), if on_top { "true" } else { "waiting" });
            }
        }
    }
}

#[cfg(test)]
#[path = "layers_tests.rs"]
mod tests;
