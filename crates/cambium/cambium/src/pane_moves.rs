//! Taking a pane elsewhere from a menu, for whoever can't drag its tab.
use workbench::{Edge, TileMove};

use crate::CommandItem;

/// What the ways to take a pane elsewhere are called. The sides are those on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaneMoveWords {
    /// Among its own tabs, to the left and to the right.
    pub along: [String; 2],
    /// Into the pane that lies on the left, on the right, above and below.
    pub into: [String; 4],
    /// Into a new pane there.
    pub split: [String; 4],
    pub out: String,
}

impl Default for PaneMoveWords {
    fn default() -> Self {
        let sides = ["on the left", "on the right", "above", "below"];
        Self {
            along: ["left", "right"].map(|side| format!("Move tab {side}")),
            into: sides.map(|side| format!("Move into the pane {side}")),
            split: sides.map(|side| format!("Move into a new pane {side}")),
            out: "Move into a new window".into(),
        }
    }
}

impl PaneMoveWords {
    /// What `way` is called. In a part that reads from right to left the first tab and the first
    /// pane are at the right.
    pub fn name(&self, way: TileMove, reads_from_right: bool) -> &str {
        let at = |edge| match (edge, reads_from_right) {
            (Edge::Left, false) | (Edge::Right, true) => 0,
            (Edge::Right, false) | (Edge::Left, true) => 1,
            (Edge::Top, _) => 2,
            (Edge::Bottom, _) => 3,
        };
        match way {
            TileMove::Earlier => &self.along[at(Edge::Left)],
            TileMove::Later => &self.along[at(Edge::Right)],
            TileMove::Into(edge) => &self.into[at(edge)],
            TileMove::Split(edge) => &self.split[at(edge)],
            TileMove::Out => &self.out,
        }
    }
}

/// The items of a menu with these ways, one for each. Their ids stay the same in every language.
pub fn pane_move_items(
    ways: impl IntoIterator<Item = TileMove>,
    words: &PaneMoveWords,
    reads_from_right: bool,
) -> Vec<CommandItem> {
    let id = |way| match way {
        TileMove::Earlier => "earlier",
        TileMove::Later => "later",
        TileMove::Into(Edge::Left) => "into-first",
        TileMove::Into(Edge::Right) => "into-last",
        TileMove::Into(Edge::Top) => "into-above",
        TileMove::Into(Edge::Bottom) => "into-below",
        TileMove::Split(Edge::Left) => "split-first",
        TileMove::Split(Edge::Right) => "split-last",
        TileMove::Split(Edge::Top) => "split-above",
        TileMove::Split(Edge::Bottom) => "split-below",
        TileMove::Out => "out",
    };
    let item = |way| {
        let name = words.name(way, reads_from_right);
        CommandItem::new(name).with_id(format!("pane-move-{}", id(way)))
    };
    ways.into_iter().map(item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sides_are_those_on_the_screen() {
        let ways = [
            TileMove::Earlier,
            TileMove::Into(Edge::Left),
            TileMove::Split(Edge::Right),
            TileMove::Split(Edge::Top),
            TileMove::Out,
        ];
        let items = |from_right| pane_move_items(ways, &PaneMoveWords::default(), from_right);
        let labels = |from_right| items(from_right).into_iter().map(|item| item.label);
        assert!(labels(false).eq([
            "Move tab left",
            "Move into the pane on the left",
            "Move into a new pane on the right",
            "Move into a new pane above",
            "Move into a new window",
        ]));
        assert!(labels(true).eq([
            "Move tab right",
            "Move into the pane on the right",
            "Move into a new pane on the left",
            "Move into a new pane above",
            "Move into a new window",
        ]));
        let ids = |from_right| items(from_right).into_iter().map(|item| item.id);
        assert!(ids(false).eq(ids(true)));
        assert_eq!(items(false)[1].id, "pane-move-into-first");
    }
}
