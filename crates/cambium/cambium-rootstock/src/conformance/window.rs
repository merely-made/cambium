//! A window as it is laid out and published.
use std::collections::{HashMap, HashSet};

use accesskit::{Node, NodeId as A11yNodeId, Role, TreeId};
use layout_dom_api::{LayoutDom, LocalName, Namespace, NodeKind};
use uxtree::envelope::TreeAddress;

use crate::{NodeId, OwnedLayout, SemanticProjection, WindowDom, cover};

pub(super) struct Window<'a> {
    pub(super) dom: &'a WindowDom<'a>,
    pub(super) layout: &'a OwnedLayout,
    tree: TreeId,
    /// What is published of the document's own nodes.
    said: HashMap<NodeId, &'a Node>,
    /// Everything in the window, in the order of the document.
    pub(super) order: Vec<NodeId>,
}

impl<'a> Window<'a> {
    pub(super) fn new(
        dom: &'a WindowDom<'a>,
        layout: &'a OwnedLayout,
        published: &'a SemanticProjection,
    ) -> Self {
        let nodes: HashMap<A11yNodeId, &Node> = published
            .tree
            .nodes
            .iter()
            .map(|(id, node)| (*id, node))
            .collect();
        let targets = published.dom_targets.iter();
        let said = targets.filter_map(|(id, node)| Some((*node, *nodes.get(id)?)));
        Self {
            dom,
            layout,
            tree: published.tree.tree_id,
            said: said.collect(),
            order: dom.members().map(|member| member.node()).collect(),
        }
    }

    pub(super) fn said(&self, node: NodeId) -> Option<&'a Node> {
        self.said.get(&node).copied()
    }

    /// What is published, in the order of the document.
    pub(super) fn published(&self) -> impl Iterator<Item = (NodeId, &'a Node)> + '_ {
        let order = self.order.iter();
        order.filter_map(|node| Some((*node, self.said(*node)?)))
    }

    pub(super) fn address(&self, node: NodeId) -> TreeAddress {
        (self.tree, A11yNodeId(self.dom.opaque_id(node)))
    }

    /// An attribute that says something. An empty one says nothing.
    pub(super) fn attr(&self, node: NodeId, name: &str) -> Option<&str> {
        let name = LocalName::from(name);
        let value = self.dom.attribute(node, &Namespace::default(), &name)?;
        (!value.trim().is_empty()).then_some(value)
    }

    /// A node and all that it lies in, from the inside out.
    pub(super) fn chain(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let around = |node: &NodeId| {
            self.dom
                .parent(*node)
                .or_else(|| self.dom.shadow_host(*node))
        };
        std::iter::successors(Some(node), around)
    }

    pub(super) fn is_text(&self, node: NodeId) -> bool {
        matches!(self.dom.kind(node), NodeKind::Text | NodeKind::CdataSection)
    }

    /// Which of these are published, and what the others are.
    pub(super) fn split(&self, nodes: &[NodeId]) -> (HashSet<TreeAddress>, Vec<String>) {
        let mut published = HashSet::new();
        let mut lost = Vec::new();
        for node in nodes {
            match self.said(*node) {
                Some(_) => {
                    published.insert(self.address(*node));
                },
                None => lost.push(cover::describe(self.dom, *node)),
            }
        }
        (published, lost)
    }
}

/// An element of which only what it holds is published.
pub(super) fn is_plain(node: &Node) -> bool {
    matches!(node.role(), Role::GenericContainer | Role::Unknown)
}
