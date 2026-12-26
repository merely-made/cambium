//! A window as it is laid out and published.
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use accesskit::{Node, NodeId as A11yNodeId, Role, TreeId};
use layout_dom_api::{LayoutDom, LocalName, Namespace, NodeKind};
use uxtree::envelope::TreeAddress;

use crate::{NodeId, OwnedLayout, SemanticProjection, WindowDom, cover};

/// How much wider the widest borders make something, in px.
const BORDERS: f32 = 8.0;
/// What is out of view by less than this only got there by rounding, in px.
pub(super) const ROUNDING: f32 = 0.5;

pub(super) struct Window<'a> {
    pub(super) dom: &'a WindowDom<'a>,
    pub(super) layout: &'a OwnedLayout,
    tree: TreeId,
    pub(super) root: TreeAddress,
    /// What is published of the document's own nodes.
    said: Rc<HashMap<NodeId, &'a Node>>,
    /// Everything in the window, in the order of the document.
    pub(super) order: Rc<[NodeId]>,
    /// The element that is asked about, when it isn't the whole window.
    part: Option<NodeId>,
}

impl<'a> Window<'a> {
    pub(super) fn new(
        dom: &'a WindowDom<'a>,
        layout: &'a OwnedLayout,
        published: &'a SemanticProjection,
        part: Option<NodeId>,
    ) -> Self {
        let nodes: HashMap<A11yNodeId, &Node> = published
            .tree
            .nodes
            .iter()
            .map(|(id, node)| (*id, node))
            .collect();
        let targets = published.dom_targets.iter();
        let said = targets.filter_map(|(id, node)| Some((*node, *nodes.get(id)?)));
        let tree = published.tree.tree_id;
        let root = published.tree.tree.as_ref().map(|tree| tree.root);
        Self {
            dom,
            layout,
            tree,
            root: (tree, root.unwrap_or(A11yNodeId(0))),
            said: Rc::new(said.collect()),
            order: dom.members().map(|member| member.node()).collect(),
            part,
        }
    }

    /// The same window as another layout of it shows it.
    pub(super) fn through<'b>(&'b self, layout: &'b OwnedLayout) -> Window<'b> {
        Window {
            dom: self.dom,
            layout,
            tree: self.tree,
            root: self.root,
            said: self.said.clone(),
            order: self.order.clone(),
            part: self.part,
        }
    }

    pub(super) fn asks_for(&self, node: NodeId) -> bool {
        let is_part = |part| self.chain(node).any(|around| around == part);
        self.part.is_none_or(is_part)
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

    /// How much of an element's width and height is out of view.
    pub(super) fn out_of_view(&self, node: NodeId) -> Option<[f32; 2]> {
        let size = |(_, _, width, height)| [width, height];
        let all: [f32; 2] = size(self.layout.painted_rect(self.dom, node)?);
        let seen = self.layout.visible_rect(self.dom, node);
        let seen = seen.map_or([0.0; 2], size);
        Some([0, 1].map(|side| (all[side] - seen[side]).max(0.0)))
    }

    pub(super) fn is_whole(&self, node: NodeId) -> bool {
        let out = self.out_of_view(node);
        out.is_some_and(|out| out.into_iter().all(|side| side <= ROUNDING))
    }

    /// Whether one element has the place of another, but for a border.
    pub(super) fn is_as_large_as(&self, one: NodeId, other: NodeId) -> bool {
        let place = |node| self.layout.painted_rect(self.dom, node);
        let Some((one, other)) = place(one).zip(place(other)) else {
            return false;
        };
        let sides = |(x, y, width, height)| [x, y, width, height];
        let mut sides = sides(one).into_iter().zip::<[f32; 4]>(sides(other));
        sides.all(|(one, other)| (one - other).abs() <= BORDERS)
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
