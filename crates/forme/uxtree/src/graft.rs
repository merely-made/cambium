use std::collections::{HashMap, HashSet};

use crate::envelope::TreeAddress;
use crate::fnv1a;

use accesskit::{
    ActionRequest, Affine, Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate, Uuid,
};

pub fn tree_id_for_path(path: &str) -> TreeId {
    let half = |salt: &str| fnv1a(&[salt.as_bytes(), path.as_bytes()]);
    let (high, low) = (half("uxtree.tree.high"), half("uxtree.tree.low"));
    let low = if high == 0 && low == 0 { 1 } else { low };
    TreeId(Uuid::from_u64_pair(high, low))
}

pub fn graft_node(role: Role, tree: TreeId, origin: (f64, f64), size: (f64, f64)) -> Node {
    let mut node = Node::new(role);
    node.set_tree_id(tree);
    node.set_transform(Affine::translate(origin));
    node.set_bounds(Rect::new(0.0, 0.0, size.0, size.1));
    node
}

pub fn as_subtree(mut update: TreeUpdate, tree: TreeId) -> TreeUpdate {
    update.tree_id = tree;
    if update.tree.is_none() {
        let children: HashSet<NodeId> = update
            .nodes
            .iter()
            .flat_map(|(_, node)| node.children().iter().copied())
            .collect();
        if let Some((root, _)) = update.nodes.iter().find(|(id, _)| !children.contains(id)) {
            update.tree = Some(TreeInfo::new(*root));
        }
    }
    update
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraftError {
    MissingGraft(TreeId),
    MissingGuest(TreeId),
    DuplicateGraft {
        tree: TreeId,
        first: NodeId,
        second: NodeId,
    },
    DuplicateGuest(TreeId),
    GraftWithChildren(NodeId),
    NotASubtree(TreeId),
    EmptyGuest(TreeId),
}

impl std::fmt::Display for GraftError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingGraft(tree) => write!(f, "guest tree {tree:?} has no graft node"),
            Self::MissingGuest(tree) => write!(f, "graft for {tree:?} has no guest tree"),
            Self::DuplicateGraft {
                tree,
                first,
                second,
            } => write!(f, "tree {tree:?} is grafted at {first:?} and {second:?}"),
            Self::DuplicateGuest(tree) => write!(f, "two guests share tree {tree:?}"),
            Self::GraftWithChildren(node) => write!(f, "graft node {node:?} lists children"),
            Self::NotASubtree(tree) => write!(f, "guest addressed to {tree:?} is not a subtree"),
            Self::EmptyGuest(tree) => write!(f, "guest tree {tree:?} has no nodes"),
        }
    }
}

impl std::error::Error for GraftError {}

#[derive(Clone, Debug, PartialEq)]
pub struct Composition {
    host: TreeUpdate,
    guests: Vec<TreeUpdate>,
}

impl Composition {
    pub fn new(host: TreeUpdate, guests: Vec<(TreeId, TreeUpdate)>) -> Result<Self, GraftError> {
        let mut grafts: HashMap<TreeId, NodeId> = HashMap::new();
        for (id, node) in &host.nodes {
            let Some(tree) = node.tree_id() else {
                continue;
            };
            if !node.children().is_empty() {
                return Err(GraftError::GraftWithChildren(*id));
            }
            if let Some(first) = grafts.insert(tree, *id) {
                return Err(GraftError::DuplicateGraft {
                    tree,
                    first,
                    second: *id,
                });
            }
        }

        let mut seen = HashSet::new();
        let mut addressed = Vec::with_capacity(guests.len());
        for (tree, update) in guests {
            if tree == TreeId::ROOT || tree == host.tree_id {
                return Err(GraftError::NotASubtree(tree));
            }
            if !seen.insert(tree) {
                return Err(GraftError::DuplicateGuest(tree));
            }
            if !grafts.contains_key(&tree) {
                return Err(GraftError::MissingGraft(tree));
            }
            if update.nodes.is_empty() {
                return Err(GraftError::EmptyGuest(tree));
            }
            addressed.push(as_subtree(update, tree));
        }
        if let Some(tree) = grafts.keys().find(|tree| !seen.contains(*tree)) {
            return Err(GraftError::MissingGuest(*tree));
        }

        Ok(Self {
            host,
            guests: addressed,
        })
    }

    pub fn host(&self) -> &TreeUpdate {
        &self.host
    }

    pub fn initial_host(&self) -> TreeUpdate {
        let mut host = self.host.clone();
        if grafted(&host).contains_key(&host.focus)
            && let Some(tree) = &host.tree
        {
            host.focus = tree.root;
        }
        host
    }
}

#[derive(Clone, Debug, Default)]
pub struct Grafts {
    live: HashSet<TreeId>,
    root: Option<NodeId>,
    focus: Option<NodeId>,
}

impl Grafts {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn activate(&mut self, composition: &Composition) -> TreeUpdate {
        self.live.clear();
        let host = composition.initial_host();
        if let Some(tree) = &host.tree {
            self.root = Some(tree.root);
        }
        self.focus = Some(host.focus);
        host
    }

    pub fn frame(&mut self, composition: Composition) -> Vec<TreeUpdate> {
        let Composition { mut host, guests } = composition;
        if let Some(tree) = &host.tree {
            self.root = Some(tree.root);
        }
        let grafts = grafted(&host);
        let wanted = host.focus;
        let entering = grafts
            .get(&wanted)
            .copied()
            .filter(|tree| self.focus != Some(wanted) || !self.live.contains(tree));
        if entering.is_some() {
            let still_there = |id: &NodeId| {
                host.nodes.iter().any(|(node_id, node)| {
                    node_id == id && node.tree_id().is_none_or(|tree| self.live.contains(&tree))
                })
            };
            host.focus = self
                .focus
                .filter(still_there)
                .or(self.root)
                .unwrap_or(wanted);
        }
        let host_tree = host.tree_id;
        let (first, rest): (Vec<_>, Vec<_>) = guests.into_iter().partition(|guest| {
            !self.live.contains(&guest.tree_id) || Some(guest.tree_id) == entering
        });
        self.live = first
            .iter()
            .chain(&rest)
            .map(|guest| guest.tree_id)
            .collect();
        let mut updates = Vec::with_capacity(first.len() + rest.len() + 2);
        updates.push(host);
        updates.extend(first);
        if entering.is_some() {
            updates.push(TreeUpdate {
                nodes: Vec::new(),
                tree: None,
                tree_id: host_tree,
                focus: wanted,
            });
        }
        updates.extend(rest);
        self.focus = Some(wanted);
        updates
    }
}

fn grafted(host: &TreeUpdate) -> HashMap<NodeId, TreeId> {
    host.nodes
        .iter()
        .filter_map(|(id, node)| node.tree_id().map(|tree| (*id, tree)))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionTarget<'a, K> {
    Host,
    Guest(&'a K),
    Unknown(TreeId),
}

#[derive(Clone, Debug)]
pub struct GraftTable<K> {
    host: TreeId,
    guests: HashMap<TreeId, K>,
}

impl<K> GraftTable<K> {
    pub fn new(host: TreeId) -> Self {
        Self {
            host,
            guests: HashMap::new(),
        }
    }

    pub fn insert(&mut self, tree: TreeId, key: K) -> Option<K> {
        self.guests.insert(tree, key)
    }

    pub fn remove(&mut self, tree: TreeId) -> Option<K> {
        self.guests.remove(&tree)
    }

    pub fn get(&self, tree: TreeId) -> Option<&K> {
        self.guests.get(&tree)
    }

    pub fn resolve(&self, (tree, _): TreeAddress) -> ActionTarget<'_, K> {
        if tree == self.host {
            return ActionTarget::Host;
        }
        match self.guests.get(&tree) {
            Some(key) => ActionTarget::Guest(key),
            None => ActionTarget::Unknown(tree),
        }
    }

    pub fn route(&self, request: &ActionRequest) -> ActionTarget<'_, K> {
        self.resolve((request.target_tree, request.target_node))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::Action;

    fn node(role: Role, children: &[u64]) -> Node {
        let mut node = Node::new(role);
        node.set_children(children.iter().copied().map(NodeId).collect::<Vec<_>>());
        node
    }

    fn host_with(grafts: &[(u64, TreeId)]) -> TreeUpdate {
        let mut nodes = vec![(
            NodeId(1),
            node(
                Role::Window,
                &grafts.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            ),
        )];
        for (id, tree) in grafts {
            nodes.push((
                NodeId(*id),
                graft_node(Role::Pane, *tree, (0.0, 0.0), (10.0, 10.0)),
            ));
        }
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(NodeId(1))),
            tree_id: TreeId::ROOT,
            focus: NodeId(1),
        }
    }

    fn guest() -> TreeUpdate {
        TreeUpdate {
            nodes: vec![
                (NodeId(1), node(Role::Group, &[2])),
                (NodeId(2), node(Role::Button, &[])),
            ],
            tree: None,
            tree_id: TreeId::ROOT,
            focus: NodeId(1),
        }
    }

    #[test]
    fn tree_ids_are_stable_distinct_and_never_root() {
        assert_eq!(tree_id_for_path("pane/a#1"), tree_id_for_path("pane/a#1"));
        assert_ne!(tree_id_for_path("pane/a#1"), tree_id_for_path("pane/a#2"));
        assert_ne!(tree_id_for_path(""), TreeId::ROOT);
        assert_eq!(
            tree_id_for_path("pane/a#1"),
            TreeId(Uuid::from_u64_pair(
                0xb0af_deea_d270_ff2e,
                0xe0b1_b829_7723_dcb8
            ))
        );
    }

    #[test]
    fn graft_node_carries_tree_origin_and_local_bounds() {
        let tree = tree_id_for_path("pane/a");
        let graft = graft_node(Role::Pane, tree, (40.0, 20.0), (100.0, 50.0));
        assert_eq!(graft.tree_id(), Some(tree));
        assert_eq!(graft.transform(), Some(&Affine::translate((40.0, 20.0))));
        assert_eq!(graft.bounds(), Some(Rect::new(0.0, 0.0, 100.0, 50.0)));
        assert!(graft.children().is_empty());
    }

    #[test]
    fn as_subtree_addresses_the_update_and_finds_its_root() {
        let tree = tree_id_for_path("pane/a");
        let update = as_subtree(guest(), tree);
        assert_eq!(update.tree_id, tree);
        assert_eq!(update.tree.map(|tree| tree.root), Some(NodeId(1)));
    }

    #[test]
    fn a_frame_sends_the_host_first() {
        let (a, b) = (tree_id_for_path("a"), tree_id_for_path("b"));
        let composition = Composition::new(
            host_with(&[(10, a), (11, b)]),
            vec![(b, guest()), (a, guest())],
        )
        .unwrap();
        let updates = Grafts::new().frame(composition);
        let order: Vec<TreeId> = updates.iter().map(|update| update.tree_id).collect();
        assert_eq!(order, vec![TreeId::ROOT, b, a]);
    }

    #[test]
    fn composition_refuses_what_the_consumer_would_panic_on() {
        let (a, b) = (tree_id_for_path("a"), tree_id_for_path("b"));
        assert_eq!(
            Composition::new(host_with(&[(10, a)]), vec![(a, guest()), (b, guest())]),
            Err(GraftError::MissingGraft(b))
        );
        assert_eq!(
            Composition::new(host_with(&[(10, a), (11, b)]), vec![(a, guest())]),
            Err(GraftError::MissingGuest(b))
        );
        assert_eq!(
            Composition::new(host_with(&[(10, a), (11, a)]), vec![(a, guest())]),
            Err(GraftError::DuplicateGraft {
                tree: a,
                first: NodeId(10),
                second: NodeId(11),
            })
        );
        assert_eq!(
            Composition::new(host_with(&[(10, a)]), vec![(a, guest()), (a, guest())]),
            Err(GraftError::DuplicateGuest(a))
        );
        assert_eq!(
            Composition::new(host_with(&[]), vec![(TreeId::ROOT, guest())]),
            Err(GraftError::NotASubtree(TreeId::ROOT))
        );
        let mut parent = host_with(&[(10, a)]);
        parent.nodes[1].1.set_children(vec![NodeId(99)]);
        assert_eq!(
            Composition::new(parent, vec![(a, guest())]),
            Err(GraftError::GraftWithChildren(NodeId(10)))
        );
        let empty = TreeUpdate {
            nodes: Vec::new(),
            ..guest()
        };
        assert_eq!(
            Composition::new(host_with(&[(10, a)]), vec![(a, empty)]),
            Err(GraftError::EmptyGuest(a))
        );
    }

    #[test]
    fn activation_moves_focus_off_a_graft() {
        let a = tree_id_for_path("a");
        let mut host = host_with(&[(10, a)]);
        host.focus = NodeId(10);
        let composition = Composition::new(host, vec![(a, guest())]).unwrap();
        let mut grafts = Grafts::new();
        assert_eq!(grafts.activate(&composition).focus, NodeId(1));
        let updates = grafts.frame(composition.clone());
        let focus: Vec<(TreeId, NodeId)> = updates
            .iter()
            .map(|update| (update.tree_id, update.focus))
            .collect();
        assert_eq!(
            focus,
            vec![
                (TreeId::ROOT, NodeId(1)),
                (a, NodeId(1)),
                (TreeId::ROOT, NodeId(10))
            ]
        );
        let updates = grafts.frame(composition);
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].focus, NodeId(10));
    }

    #[test]
    fn table_routes_by_target_tree() {
        let (a, gone) = (tree_id_for_path("a"), tree_id_for_path("gone"));
        let mut table = GraftTable::new(TreeId::ROOT);
        table.insert(a, "session a");
        let request = |target_tree| ActionRequest {
            action: Action::Click,
            target_tree,
            target_node: NodeId(2),
            data: None,
        };
        assert_eq!(table.route(&request(TreeId::ROOT)), ActionTarget::Host);
        assert_eq!(table.route(&request(a)), ActionTarget::Guest(&"session a"));
        assert_eq!(table.route(&request(gone)), ActionTarget::Unknown(gone));
        assert_eq!(table.remove(a), Some("session a"));
        assert_eq!(table.route(&request(a)), ActionTarget::Unknown(a));
    }
}
