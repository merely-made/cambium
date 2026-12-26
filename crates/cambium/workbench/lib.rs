mod float;
mod moves;
mod presentation;
pub use moves::TileMove;
pub use presentation::{
    CollapsedStack, DrawerGeometry, PresentationEvent, SplitPresentation, StackPresentation,
    WorkbenchPresentation,
};
pub use float::{
    FloatDockTarget, FloatEvent, FloatSizeConstraints, FloatingTile, RelativeRect, Workspace,
    WorkspaceEvent,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TileId(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SplitAxis {
    Row,
    Column,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TileTree {
    Split {
        axis: SplitAxis,
        children: Vec<TileBranch>,
    },
    Stack(TabStack),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TileBranch {
    pub fraction: f32,
    pub tree: TileTree,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TabStack {
    pub tabs: Vec<Tile>,
    pub active: usize,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Tile {
    pub id: TileId,
    pub title: String,
    pub content: ContentSource,
    pub accent: Option<TabAccent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TabAccent {
    pub background: [u8; 3],
    pub foreground: [u8; 3],
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ContentSource {
    Document(DocumentRef),
    ExternalTexture(TextureKey),
    Settings(SettingsRef),
    Open { kind: String, id: String },
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DocumentRef(pub String);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TextureKey(pub u64);

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SettingsRef(pub String);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TilePath(pub Vec<usize>);

#[derive(Clone, Debug, PartialEq)]
pub enum TileEvent {
    Activated(TileId),
    Closed(TileId),
    Dragged { tile: TileId, to: DropTarget },
    DividerMoved {
        split: TilePath,
        fractions: Vec<f32>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum DropTarget {
    Stack { stack: TilePath, index: usize },
    Edge { tile: TileId, edge: Edge },
    Outside,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkbenchEffect {
    TearOut { tile: TileId },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkbenchOutcome {
    Applied,
    Unchanged,
    Effect(WorkbenchEffect),
}

impl WorkbenchOutcome {
    pub const fn changed(self) -> bool {
        matches!(self, Self::Applied)
    }

    pub const fn effect(self) -> Option<WorkbenchEffect> {
        match self {
            Self::Effect(effect) => Some(effect),
            Self::Applied | Self::Unchanged => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workbench {
    tree: TileTree,
}

impl Workbench {
    pub fn new(tree: TileTree) -> Self {
        Self { tree }
    }

    pub fn tree(&self) -> &TileTree {
        &self.tree
    }

    pub fn tree_mut(&mut self) -> &mut TileTree {
        &mut self.tree
    }

    pub fn into_tree(self) -> TileTree {
        self.tree
    }

    pub fn apply(&mut self, event: &TileEvent) -> WorkbenchOutcome {
        if let TileEvent::Dragged {
            tile,
            to: DropTarget::Outside,
        } = event
        {
            return if self.tree.find(*tile).is_some() {
                WorkbenchOutcome::Effect(WorkbenchEffect::TearOut { tile: *tile })
            } else {
                WorkbenchOutcome::Unchanged
            };
        }

        if self.tree.apply(event) {
            WorkbenchOutcome::Applied
        } else {
            WorkbenchOutcome::Unchanged
        }
    }
}

impl TileBranch {
    pub fn new(fraction: f32, tree: TileTree) -> Self {
        Self { fraction, tree }
    }
}

impl TileTree {
    pub fn empty() -> Self {
        TileTree::Stack(TabStack {
            tabs: Vec::new(),
            active: 0,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.tiles().is_empty()
    }

    pub fn take_tile(&mut self, id: TileId) -> Option<Tile> {
        let tile = self.remove_tile(id)?;
        self.collapse();
        Some(tile)
    }

    pub fn split_beside(&mut self, target: TileId, edge: Edge, tile: Tile) -> bool {
        if self.find(target).is_none() || self.find(tile.id).is_some() {
            return false;
        }
        self.split_at_tile(target, edge, tile)
    }

    pub fn insert_tab_after(&mut self, target: TileId, tile: Tile) -> bool {
        if self.find(tile.id).is_some() {
            return false;
        }
        match self {
            TileTree::Stack(stack) => match stack.tabs.iter().position(|t| t.id == target) {
                Some(i) => {
                    stack.tabs.insert(i + 1, tile);
                    stack.active = i + 1;
                    true
                },
                None => false,
            },
            TileTree::Split { children, .. } => children
                .iter_mut()
                .any(|b| b.tree.insert_tab_after(target, tile.clone())),
        }
    }

    pub fn single(tile: Tile) -> Self {
        TileTree::Stack(TabStack {
            tabs: vec![tile],
            active: 0,
        })
    }

    pub fn stack(tabs: Vec<Tile>, active: usize) -> Self {
        TileTree::Stack(TabStack { tabs, active })
    }

    pub fn split(axis: SplitAxis, children: Vec<TileBranch>) -> Self {
        TileTree::Split { axis, children }
    }

    pub fn tiles(&self) -> Vec<&Tile> {
        let mut out = Vec::new();
        self.collect_tiles(&mut out);
        out
    }

    fn collect_tiles<'a>(&'a self, out: &mut Vec<&'a Tile>) {
        match self {
            TileTree::Split { children, .. } => {
                for branch in children {
                    branch.tree.collect_tiles(out);
                }
            },
            TileTree::Stack(stack) => out.extend(stack.tabs.iter()),
        }
    }

    pub fn find(&self, id: TileId) -> Option<&Tile> {
        self.tiles().into_iter().find(|t| t.id == id)
    }

    pub fn tile_mut(&mut self, id: TileId) -> Option<&mut Tile> {
        match self {
            TileTree::Stack(stack) => stack.tabs.iter_mut().find(|t| t.id == id),
            TileTree::Split { children, .. } => {
                children.iter_mut().find_map(|b| b.tree.tile_mut(id))
            },
        }
    }

    pub fn fractions_at(&self, path: &TilePath) -> Option<Vec<f32>> {
        match self.node_at(path)? {
            TileTree::Split { children, .. } => Some(children.iter().map(|b| b.fraction).collect()),
            TileTree::Stack(_) => None,
        }
    }

    pub fn axis_at(&self, path: &TilePath) -> Option<SplitAxis> {
        match self.node_at(path)? {
            TileTree::Split { axis, .. } => Some(*axis),
            TileTree::Stack(_) => None,
        }
    }

    pub fn apply(&mut self, event: &TileEvent) -> bool {
        match event {
            TileEvent::Activated(id) => self.activate(*id),
            TileEvent::Closed(id) => {
                let removed = self.remove_tile(*id).is_some();
                if removed {
                    self.collapse();
                }
                removed
            },
            TileEvent::DividerMoved { split, fractions } => self.set_fractions(split, fractions),
            TileEvent::Dragged { tile, to } => self.drag(*tile, to),
        }
    }

    fn activate(&mut self, id: TileId) -> bool {
        match self {
            TileTree::Stack(stack) => match stack.tabs.iter().position(|t| t.id == id) {
                Some(i) if stack.active != i => {
                    stack.active = i;
                    true
                },
                _ => false,
            },
            TileTree::Split { children, .. } => children.iter_mut().any(|b| b.tree.activate(id)),
        }
    }

    fn remove_tile(&mut self, id: TileId) -> Option<Tile> {
        match self {
            TileTree::Stack(stack) => {
                let i = stack.tabs.iter().position(|t| t.id == id)?;
                let tile = stack.tabs.remove(i);
                if stack.active >= stack.tabs.len() {
                    stack.active = stack.tabs.len().saturating_sub(1);
                }
                Some(tile)
            },
            TileTree::Split { children, .. } => {
                children.iter_mut().find_map(|b| b.tree.remove_tile(id))
            },
        }
    }

    fn collapse(&mut self) {
        if let TileTree::Split { children, .. } = self {
            for branch in children.iter_mut() {
                branch.tree.collapse();
            }
            children.retain(|b| !b.tree.is_empty_stack());
            normalize(children);
            if children.len() == 1 {
                *self = children.remove(0).tree;
            }
        }
    }

    fn is_empty_stack(&self) -> bool {
        matches!(self, TileTree::Stack(s) if s.tabs.is_empty())
    }

    fn node_at(&self, path: &TilePath) -> Option<&TileTree> {
        let mut node = self;
        for &idx in &path.0 {
            match node {
                TileTree::Split { children, .. } => node = &children.get(idx)?.tree,
                TileTree::Stack(_) => return None,
            }
        }
        Some(node)
    }

    fn node_at_mut(&mut self, path: &TilePath) -> Option<&mut TileTree> {
        let mut node = self;
        for &idx in &path.0 {
            match node {
                TileTree::Split { children, .. } => node = &mut children.get_mut(idx)?.tree,
                TileTree::Stack(_) => return None,
            }
        }
        Some(node)
    }

    fn set_fractions(&mut self, path: &TilePath, fractions: &[f32]) -> bool {
        match self.node_at_mut(path) {
            Some(TileTree::Split { children, .. }) if children.len() == fractions.len() => {
                let mut changed = false;
                for (branch, f) in children.iter_mut().zip(fractions) {
                    if branch.fraction != *f {
                        branch.fraction = *f;
                        changed = true;
                    }
                }
                changed
            },
            _ => false,
        }
    }

    fn drag(&mut self, id: TileId, to: &DropTarget) -> bool {
        let target_ok = match to {
            DropTarget::Stack { stack, .. } => {
                matches!(self.node_at(stack), Some(TileTree::Stack(_)))
            },
            DropTarget::Edge { tile, .. } => self.find(*tile).is_some(),
            DropTarget::Outside => false,
        };
        if !target_ok {
            return false;
        }
        let Some(tile) = self.remove_tile(id) else {
            return false;
        };
        match to {
            DropTarget::Stack { stack, index } => {
                if let Some(TileTree::Stack(s)) = self.node_at_mut(stack) {
                    let i = (*index).min(s.tabs.len());
                    s.tabs.insert(i, tile);
                    s.active = i;
                }
            },
            DropTarget::Edge { tile: target, edge } => {
                self.split_at_tile(*target, *edge, tile);
            },
            DropTarget::Outside => return false,
        }
        self.collapse();
        true
    }

    fn split_at_tile(&mut self, target: TileId, edge: Edge, tile: Tile) -> bool {
        match self {
            TileTree::Stack(stack) if stack.tabs.iter().any(|t| t.id == target) => {
                let axis = match edge {
                    Edge::Left | Edge::Right => SplitAxis::Row,
                    Edge::Top | Edge::Bottom => SplitAxis::Column,
                };
                let placeholder = TileTree::Stack(TabStack {
                    tabs: Vec::new(),
                    active: 0,
                });
                let target_tree = std::mem::replace(self, placeholder);
                let new_tree = TileTree::single(tile);
                let (first, second) = match edge {
                    Edge::Left | Edge::Top => (new_tree, target_tree),
                    Edge::Right | Edge::Bottom => (target_tree, new_tree),
                };
                *self = TileTree::split(
                    axis,
                    vec![TileBranch::new(0.5, first), TileBranch::new(0.5, second)],
                );
                true
            },
            TileTree::Stack(_) => false,
            TileTree::Split { children, .. } => children
                .iter_mut()
                .any(|b| b.tree.split_at_tile(target, edge, tile.clone())),
        }
    }
}

fn normalize(children: &mut [TileBranch]) {
    let sum: f32 = children.iter().map(|b| b.fraction).sum();
    if sum > f32::EPSILON {
        for branch in children.iter_mut() {
            branch.fraction /= sum;
        }
    } else if !children.is_empty() {
        let equal = 1.0 / children.len() as f32;
        for branch in children.iter_mut() {
            branch.fraction = equal;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_tile(id: u64, url: &str) -> Tile {
        Tile {
            id: TileId(id),
            title: url.to_string(),
            content: ContentSource::Document(DocumentRef(url.to_string())),
            accent: None,
        }
    }

    #[test]
    fn an_open_lane_is_carried_not_interpreted() {
        let pane = Tile {
            id: TileId(7),
            title: "Roster".into(),
            content: ContentSource::Open {
                kind: "turnstone.roster".into(),
                id: "graph:9f2c".into(),
            },
            accent: None,
        };
        let mut tree = TileTree::single(doc_tile(1, "a.html"));
        if let TileTree::Stack(stack) = &mut tree {
            stack.tabs.push(pane.clone());
        }
        assert_eq!(tree.tiles().len(), 2);
        tree.apply(&TileEvent::Activated(TileId(7)));
        assert_eq!(tree.find(TileId(7)), Some(&pane), "carried verbatim");
        assert!(
            !matches!(
                tree.find(TileId(7)).map(|t| &t.content),
                Some(ContentSource::Document(_))
            ),
            "an open lane is not a document wearing a costume"
        );
        tree.apply(&TileEvent::Closed(TileId(7)));
        assert_eq!(tree.tiles().len(), 1);
    }

    #[test]
    fn single_tile_tree() {
        let tree = TileTree::single(doc_tile(1, "a.html"));
        assert_eq!(tree.tiles().len(), 1);
        assert_eq!(
            tree.find(TileId(1)).map(|t| t.title.as_str()),
            Some("a.html")
        );
        assert!(tree.find(TileId(2)).is_none());
    }

    #[test]
    fn split_visits_all_tiles_in_order() {
        let left = TileTree::Stack(TabStack {
            tabs: vec![doc_tile(1, "a.html"), doc_tile(2, "b.html")],
            active: 0,
        });
        let right = TileTree::single(doc_tile(3, "c.html"));
        let tree = TileTree::Split {
            axis: SplitAxis::Row,
            children: vec![
                TileBranch {
                    fraction: 0.5,
                    tree: left,
                },
                TileBranch {
                    fraction: 0.5,
                    tree: right,
                },
            ],
        };
        let ids: Vec<u64> = tree.tiles().iter().map(|t| t.id.0).collect();
        assert_eq!(ids, vec![1, 2, 3]);
    }

    #[test]
    fn recursive_asymmetric_quad_and_split() {
        let stack = |id| TileTree::single(doc_tile(id, "x.html"));
        let left = TileTree::split(
            SplitAxis::Column,
            vec![
                TileBranch::new(0.5, stack(1)),
                TileBranch::new(0.5, stack(2)),
            ],
        );
        let row = |a, b| {
            TileTree::split(
                SplitAxis::Row,
                vec![
                    TileBranch::new(0.5, stack(a)),
                    TileBranch::new(0.5, stack(b)),
                ],
            )
        };
        let right = TileTree::split(
            SplitAxis::Column,
            vec![
                TileBranch::new(0.5, row(3, 4)),
                TileBranch::new(0.5, row(5, 6)),
            ],
        );
        let tree = TileTree::split(
            SplitAxis::Row,
            vec![TileBranch::new(0.5, left), TileBranch::new(0.5, right)],
        );
        let ids: Vec<u64> = tree.tiles().iter().map(|t| t.id.0).collect();
        assert_eq!(ids, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn n_ary_even_split() {
        let third = |id| TileBranch::new(1.0 / 3.0, TileTree::single(doc_tile(id, "x.html")));
        let tree = TileTree::split(SplitAxis::Column, vec![third(1), third(2), third(3)]);
        assert_eq!(tree.tiles().len(), 3);
    }

    #[test]
    fn settings_lane() {
        let tile = Tile {
            id: TileId(9),
            title: "Settings".into(),
            content: ContentSource::Settings(SettingsRef("pelt/appearance".into())),
            accent: None,
        };
        assert!(matches!(tile.content, ContentSource::Settings(_)));
    }

    fn row_of(a: u64, b: u64) -> TileTree {
        TileTree::split(
            SplitAxis::Row,
            vec![
                TileBranch::new(0.5, TileTree::single(doc_tile(a, "a"))),
                TileBranch::new(0.5, TileTree::single(doc_tile(b, "b"))),
            ],
        )
    }

    #[test]
    fn apply_activate() {
        let mut tree = TileTree::stack(vec![doc_tile(1, "a"), doc_tile(2, "b")], 0);
        assert!(tree.apply(&TileEvent::Activated(TileId(2))));
        if let TileTree::Stack(s) = &tree {
            assert_eq!(s.active, 1);
        } else {
            panic!("stack");
        }
        assert!(!tree.apply(&TileEvent::Activated(TileId(2))));
    }

    #[test]
    fn apply_close_collapses_split() {
        let mut tree = row_of(1, 2);
        assert!(tree.apply(&TileEvent::Closed(TileId(1))));
        assert!(matches!(&tree, TileTree::Stack(_)));
        assert_eq!(
            tree.tiles().iter().map(|t| t.id.0).collect::<Vec<_>>(),
            vec![2]
        );
    }

    #[test]
    fn apply_divider_move() {
        let mut tree = row_of(1, 2);
        assert!(tree.apply(&TileEvent::DividerMoved {
            split: TilePath(vec![]),
            fractions: vec![0.7, 0.3],
        }));
        if let TileTree::Split { children, .. } = &tree {
            assert!((children[0].fraction - 0.7).abs() < 1e-6);
            assert!((children[1].fraction - 0.3).abs() < 1e-6);
        } else {
            panic!("split");
        }
    }

    #[test]
    fn apply_drag_into_stack() {
        let mut tree = TileTree::split(
            SplitAxis::Row,
            vec![
                TileBranch::new(
                    0.5,
                    TileTree::stack(vec![doc_tile(1, "a"), doc_tile(2, "b")], 0),
                ),
                TileBranch::new(0.5, TileTree::single(doc_tile(3, "c"))),
            ],
        );
        assert!(tree.apply(&TileEvent::Dragged {
            tile: TileId(1),
            to: DropTarget::Stack {
                stack: TilePath(vec![1]),
                index: 1
            },
        }));
        assert_eq!(
            tree.tiles().iter().map(|t| t.id.0).collect::<Vec<_>>(),
            vec![2, 3, 1]
        );
    }

    #[test]
    fn apply_drag_onto_edge_splits() {
        let mut tree = TileTree::single(doc_tile(1, "a"));
        if let TileTree::Stack(s) = &mut tree {
            s.tabs.push(doc_tile(2, "b"));
        }
        assert!(tree.apply(&TileEvent::Dragged {
            tile: TileId(2),
            to: DropTarget::Edge {
                tile: TileId(1),
                edge: Edge::Right
            },
        }));
        match &tree {
            TileTree::Split { axis, children } => {
                assert_eq!(*axis, SplitAxis::Row);
                assert_eq!(children.len(), 2);
                assert_eq!(children[0].tree.tiles()[0].id.0, 1);
                assert_eq!(children[1].tree.tiles()[0].id.0, 2);
            },
            _ => panic!("expected a split"),
        }
    }

    #[test]
    fn apply_drag_bad_target_preserves_tile() {
        let mut tree = TileTree::stack(vec![doc_tile(1, "a"), doc_tile(2, "b")], 0);
        assert!(!tree.apply(&TileEvent::Dragged {
            tile: TileId(1),
            to: DropTarget::Edge {
                tile: TileId(99),
                edge: Edge::Top
            },
        }));
        assert_eq!(tree.tiles().len(), 2);
    }

    #[test]
    fn apply_drag_outside_preserves_tile() {
        let mut tree = TileTree::stack(vec![doc_tile(1, "a"), doc_tile(2, "b")], 0);
        let before = tree.clone();
        assert!(!tree.apply(&TileEvent::Dragged {
            tile: TileId(1),
            to: DropTarget::Outside,
        }));
        assert_eq!(tree, before);
    }

    #[test]
    fn workbench_outside_drop_requests_tear_out_without_mutating_tree() {
        let tree = TileTree::stack(vec![doc_tile(1, "a"), doc_tile(2, "b")], 0);
        let mut workbench = Workbench::new(tree.clone());

        let outcome = workbench.apply(&TileEvent::Dragged {
            tile: TileId(1),
            to: DropTarget::Outside,
        });

        assert_eq!(
            outcome,
            WorkbenchOutcome::Effect(WorkbenchEffect::TearOut { tile: TileId(1) })
        );
        assert_eq!(workbench.tree(), &tree, "the host retains tile custody");
    }

    #[test]
    fn workbench_unknown_outside_drop_is_unchanged_without_effect() {
        let tree = TileTree::single(doc_tile(1, "a"));
        let mut workbench = Workbench::new(tree.clone());

        let outcome = workbench.apply(&TileEvent::Dragged {
            tile: TileId(99),
            to: DropTarget::Outside,
        });

        assert_eq!(outcome, WorkbenchOutcome::Unchanged);
        assert_eq!(outcome.effect(), None);
        assert_eq!(workbench.tree(), &tree);
    }
}
