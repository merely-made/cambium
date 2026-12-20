use accesskit::{ActionRequest, Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate, Uuid};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use uxtree::envelope::TreeAddress;
use uxtree::graft::{ActionTarget, Composition, GraftTable, Grafts, graft_node};

#[derive(Clone)]
struct RetainedTree {
    tree: TreeInfo,
    nodes: std::sync::Arc<BTreeMap<NodeId, Node>>,
    lives: Arc<BTreeMap<NodeId, u64>>,
    focus: NodeId,
    publication: Grafts,
}

enum MaterializationError {
    Incomplete(String),
    Invalid(String),
}

#[derive(Clone)]
struct SurfaceForest {
    root: TreeId,
    trees: HashMap<TreeId, RetainedTree>,
    declared: HashSet<TreeId>,
    lineages: HashMap<TreeId, u64>,
}

pub struct ForeignA11y<K = Uuid> {
    surfaces: HashMap<K, SurfaceForest>,
    owners: GraftTable<K>,
    publication: Grafts,
    mounted: HashSet<K>,
    dirty: bool,
    published: HashMap<K, PublishedSurface>,
    published_forest: Vec<TreeUpdate>,
}

pub struct PublishedSurface {
    lineage: u64,
    root: TreeId,
    trees: BTreeMap<TreeId, TreeUpdate>,
    ordered_updates: Vec<TreeUpdate>,
}

impl PublishedSurface {
    pub fn root(&self) -> TreeId {
        self.root
    }

    pub fn trees(&self) -> &BTreeMap<TreeId, TreeUpdate> {
        &self.trees
    }

    pub fn ordered_updates(&self) -> &[TreeUpdate] {
        &self.ordered_updates
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuestAdmission<K> {
    owner: K,
    lineage: u64,
    life: u64,
}

fn next_lineage() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
        .expect("guest accessibility lifetimes exhausted")
}

#[cfg(test)]
#[path = "guest/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "guest/activation_safe_update.rs"]
mod activation_safe_update;
#[cfg(test)]
use activation_safe_update::activation_safe_update;
#[path = "guest/expand.rs"]
mod expand;
#[path = "guest/impl_std_fmt_display_for_materialization.rs"]
mod impl_std_fmt_display_for_materialization;
#[path = "guest/retained_tree_update.rs"]
mod retained_tree_update;
#[path = "guest/surface_forest_reachable.rs"]
mod surface_forest_reachable;
use expand::expand;
#[path = "guest/foreign_a11y_new.rs"]
mod foreign_a11y_new;
#[path = "guest/foreign_a11y_publication_diagnostic.rs"]
mod foreign_a11y_publication_diagnostic;
#[path = "guest/impl_default_for_foreign_a11y.rs"]
mod impl_default_for_foreign_a11y;
