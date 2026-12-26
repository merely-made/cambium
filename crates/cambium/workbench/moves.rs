//! Where a tile can go without being dragged there.
use super::{DropTarget, Edge, SplitAxis, TabStack, TileEvent, TileId, TilePath, TileTree};

/// A way for a tile to go, as a person sees it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TileMove {
    /// One place towards the start of its strip of tabs.
    Earlier,
    /// One place towards the end of it.
    Later,
    /// Into the pane that lies on this side of its own.
    Into(Edge),
    /// Into a new pane on this side of the others in its own.
    Split(Edge),
    /// Out of the window.
    Out,
}

const EDGES: [Edge; 4] = [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom];

/// Panes this close to each other touch.
const TOUCHING: f32 = 1e-3;

/// A stack and the part of the window that it has: left, top, right and bottom, from 0 to 1.
struct Placed<'a> {
    path: Vec<usize>,
    stack: &'a TabStack,
    at: [f32; 4],
}

impl Placed<'_> {
    /// How much of the side `edge` of this pane `other` lies along.
    fn shared(&self, edge: Edge, other: &Self) -> f32 {
        let (near, far, from, to) = match edge {
            Edge::Left => (0, 2, 1, 3),
            Edge::Right => (2, 0, 1, 3),
            Edge::Top => (1, 3, 0, 2),
            Edge::Bottom => (3, 1, 0, 2),
        };
        if (self.at[near] - other.at[far]).abs() > TOUCHING {
            return 0.0;
        }
        self.at[to].min(other.at[to]) - self.at[from].max(other.at[from])
    }
}

fn place<'a>(tree: &'a TileTree, path: Vec<usize>, at: [f32; 4], all: &mut Vec<Placed<'a>>) {
    let (axis, children) = match tree {
        TileTree::Stack(stack) => return all.push(Placed { path, stack, at }),
        TileTree::Split { axis, children } => (axis, children),
    };
    let sum: f32 = children.iter().map(|child| child.fraction).sum();
    let (from, to) = match axis {
        SplitAxis::Row => (0, 2),
        SplitAxis::Column => (1, 3),
    };
    let (mut start, room) = (at[from], at[to] - at[from]);
    for (index, child) in children.iter().enumerate() {
        let share = match sum > f32::EPSILON {
            true => child.fraction / sum,
            false => 1.0 / children.len() as f32,
        };
        let (mut path, mut at) = (path.clone(), at);
        path.push(index);
        at[from] = start;
        start += room * share;
        at[to] = start;
        place(&child.tree, path, at, all);
    }
}

impl TileTree {
    /// Every way that a tile can go from where it is, and what does it.
    pub fn moves(&self, tile: TileId) -> Vec<(TileMove, TileEvent)> {
        let mut all = Vec::new();
        place(self, Vec::new(), [0.0, 0.0, 1.0, 1.0], &mut all);
        let own = all.iter().find_map(|pane| {
            let at = pane.stack.tabs.iter().position(|tab| tab.id == tile)?;
            Some((pane, at))
        });
        let Some((pane, at)) = own else {
            return Vec::new();
        };
        let tab_in = |pane: &Placed<'_>, index| DropTarget::Stack {
            stack: TilePath(pane.path.clone()),
            index,
        };
        let mut moves = Vec::new();
        if at > 0 {
            moves.push((TileMove::Earlier, tab_in(pane, at - 1)));
        }
        if at + 1 < pane.stack.tabs.len() {
            moves.push((TileMove::Later, tab_in(pane, at + 1)));
        }
        for edge in EDGES {
            let beside = all.iter().map(|other| (pane.shared(edge, other), other));
            let longest = beside.filter(|(shared, _)| *shared > TOUCHING);
            // The first of those that share as much.
            let longest = longest.reduce(|best, next| if next.0 > best.0 { next } else { best });
            if let Some((_, other)) = longest {
                moves.push((TileMove::Into(edge), tab_in(other, other.stack.active + 1)));
            }
        }
        if let Some(stays) = pane.stack.tabs.iter().find(|tab| tab.id != tile) {
            moves.extend(EDGES.map(|edge| {
                let to = DropTarget::Edge {
                    tile: stays.id,
                    edge,
                };
                (TileMove::Split(edge), to)
            }));
        }
        moves.push((TileMove::Out, DropTarget::Outside));
        let event = |(way, to)| (way, TileEvent::Dragged { tile, to });
        moves.into_iter().map(event).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ContentSource, SettingsRef, Tile, TileBranch};

    fn stack(ids: &[u64]) -> TileTree {
        let tile = |id: &u64| Tile {
            id: TileId(*id),
            title: id.to_string(),
            content: ContentSource::Settings(SettingsRef(String::new())),
            accent: None,
        };
        TileTree::stack(ids.iter().map(tile).collect(), 0)
    }

    fn split(axis: SplitAxis, parts: Vec<(f32, TileTree)>) -> TileTree {
        let branch = |(fraction, tree)| TileBranch::new(fraction, tree);
        TileTree::split(axis, parts.into_iter().map(branch).collect())
    }

    /// The tiles of each pane, in reading order.
    fn panes(tree: &TileTree) -> Vec<Vec<u64>> {
        let mut all = Vec::new();
        place(tree, Vec::new(), [0.0, 0.0, 1.0, 1.0], &mut all);
        let ids = |pane: &Placed<'_>| pane.stack.tabs.iter().map(|tab| tab.id.0).collect();
        all.iter().map(ids).collect()
    }

    /// A tall pane at the left, and at the right a low one over a high one.
    fn three() -> TileTree {
        let right = split(
            SplitAxis::Column,
            vec![(0.3, stack(&[3])), (0.7, stack(&[4, 5]))],
        );
        split(SplitAxis::Row, vec![(0.5, stack(&[1, 2])), (0.5, right)])
    }

    #[test]
    fn a_tile_can_go_along_its_strip_to_its_neighbours_and_into_a_pane_of_its_own() {
        use TileMove::*;
        let ways = |tile| -> Vec<_> {
            let moves = three().moves(TileId(tile));
            moves.into_iter().map(|(way, _)| way).collect()
        };
        let splits = EDGES.map(Split);
        let with = |mut first: Vec<TileMove>, splits: &[TileMove]| {
            first.extend(splits);
            first.push(Out);
            first
        };
        assert_eq!(ways(1), with(vec![Later, Into(Edge::Right)], &splits));
        assert_eq!(ways(2), with(vec![Earlier, Into(Edge::Right)], &splits));
        assert_eq!(ways(3), with(vec![Into(Edge::Left), Into(Edge::Bottom)], &[]));
        assert_eq!(
            ways(5),
            with(vec![Earlier, Into(Edge::Left), Into(Edge::Top)], &splits)
        );
        assert!(three().moves(TileId(9)).is_empty());
    }

    #[test]
    fn each_way_leads_where_it_says() {
        let after = |tile, way| {
            let mut tree = three();
            let moves = tree.moves(TileId(tile));
            let (_, event) = moves.iter().find(|(found, _)| *found == way).unwrap();
            assert!(tree.apply(event), "{way:?}");
            panes(&tree)
        };
        assert_eq!(after(1, TileMove::Later)[0], [2, 1]);
        assert_eq!(after(2, TileMove::Earlier)[0], [2, 1]);
        // The higher of the two at the right, after its open tab.
        let into = after(1, TileMove::Into(Edge::Right));
        assert_eq!(into, [vec![2], vec![3], vec![4, 1, 5]]);
        // Its own pane is gone when nothing is left in it.
        assert_eq!(
            after(3, TileMove::Into(Edge::Bottom)),
            [vec![1, 2], vec![4, 3, 5]]
        );
        let first = after(2, TileMove::Split(Edge::Left));
        assert_eq!(first, [vec![2], vec![1], vec![3], vec![4, 5]]);
        let below = after(1, TileMove::Split(Edge::Bottom));
        assert_eq!(below, [vec![2], vec![1], vec![3], vec![4, 5]]);
        let out = three().moves(TileId(4)).pop().unwrap();
        let outside = TileEvent::Dragged {
            tile: TileId(4),
            to: DropTarget::Outside,
        };
        assert_eq!(out, (TileMove::Out, outside));
    }

    #[test]
    fn the_pane_that_lies_along_most_of_a_side_is_the_neighbour() {
        let left = split(
            SplitAxis::Column,
            vec![(1.0, stack(&[1])), (1.0, stack(&[2])), (1.0, stack(&[3]))],
        );
        let right = split(
            SplitAxis::Column,
            vec![(0.45, stack(&[4])), (0.55, stack(&[5]))],
        );
        let tree = split(SplitAxis::Row, vec![(3.0, left), (1.0, right)]);
        let into = |tile, edge| {
            let mut after = tree.clone();
            let moves = tree.moves(TileId(tile));
            let (_, event) = moves.iter().find(|(way, _)| *way == TileMove::Into(edge))?;
            after.apply(event);
            let pane = panes(&after).into_iter().find(|pane| pane.contains(&tile));
            pane.map(|pane| pane[0])
        };
        assert_eq!(into(1, Edge::Right), Some(4));
        assert_eq!(into(2, Edge::Right), Some(5));
        assert_eq!(into(4, Edge::Left), Some(1));
        assert_eq!(into(5, Edge::Left), Some(3));
        assert_eq!(into(5, Edge::Top), Some(4));
        assert_eq!(into(5, Edge::Right), None);
    }
}
