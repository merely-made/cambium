//! What a box scrolls with, and what cuts it off. That isn't all that it lies in: one with an
//! absolute position is held by the box that it is placed by, and one with a fixed position by the
//! window.
use genet_livery::{Carrier, carrier, carriers};

use super::*;

impl OwnedLayout {
    /// The elements that hold a node, from the inside out.
    pub(crate) fn holders(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        carriers(&self.fragments, node)
    }

    /// Whether a node stays where it is in the window while the page scrolls.
    pub(super) fn stays_in_window(&self, node: NodeId) -> bool {
        let outermost = self.holders(node).last().unwrap_or(node);
        carrier(&self.fragments, outermost) == Carrier::Window
    }

    /// Scrolls the page as far as it goes, and says whether that moves it.
    pub(super) fn scroll_page_to(&mut self, (x, y): (f32, f32)) -> bool {
        let range = self.window_range();
        let next = (x.clamp(0.0, range.0), y.clamp(0.0, range.1));
        let moves = next != self.viewport_scroll;
        self.viewport_scroll = next;
        // What is on screen shares the layout, and has to keep the place that it is at.
        if self.fragments.page_scroll() != next
            && (Rc::strong_count(&self.fragments) == 1 || self.has_a_box_of_the_window())
        {
            self.prepare_writable_planes();
        }
        moves
    }

    fn has_a_box_of_the_window(&self) -> bool {
        self.fragments.boxes().iter().any(|(_, one)| {
            one.positioning == PositioningScheme::Fixed
                && one.containing_block == ContainingBlock::Initial
        })
    }
}

#[cfg(test)]
mod tests;
