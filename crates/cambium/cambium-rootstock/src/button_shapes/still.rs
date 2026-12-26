//! The drawn buttons and tabs in another layout than the one on the screen.
use std::collections::HashMap;

use cambium::{BUTTON_SHAPE_ATTRIBUTE, TABS_SHAPE_ATTRIBUTE};
use layout_dom_api::LayoutDom;
use sprigging::{LeafRegistry, RenderedLeaves, Size};

use super::{ButtonShapes, Moment, attribute};
use crate::{NodeId, OwnedLayout, WindowDom};

/// Whether the look of a button or a tab is a drawn shape.
pub(crate) fn is_drawn(dom: &WindowDom<'_>, node: NodeId) -> bool {
    let has = |parent: NodeId, mark: &str| {
        dom.dom_children(parent)
            .any(|child| attribute(dom, child, mark).is_some())
    };
    // One leaf draws all the tabs of a panel. It is beside the strip, and a tab that can be closed
    // is one element further in.
    let is_tab = attribute(dom, node, "role") == Some("tab");
    let around = std::iter::successors(dom.parent(node), |node| dom.parent(*node));
    has(node, BUTTON_SHAPE_ATTRIBUTE)
        || is_tab && around.take(3).any(|panel| has(panel, TABS_SHAPE_ATTRIBUTE))
}

impl ButtonShapes {
    /// What all of them look like in a layout, with the focus where that has it and nothing moving.
    pub(crate) fn still(
        &self,
        dom: &WindowDom<'_>,
        layout: &mut OwnedLayout,
        elements: impl Iterator<Item = NodeId>,
    ) -> RenderedLeaves {
        let mut drawn = RenderedLeaves::new();
        if self.is_empty() {
            return drawn;
        }
        let moment = Moment {
            focused: layout.interaction().focused,
            away: false,
            reduced_motion: true,
            now_ms: 0.0,
        };
        let mut leaves = LeafRegistry::new();
        Self::default().update(dom, layout, &mut leaves, elements, moment);
        let sizes: HashMap<_, _> = layout.custom_leaf_boxes(dom).sizes.into_iter().collect();
        let size = |key| {
            let &(width, height) = sizes.get(&key)?;
            Some(Size { width, height })
        };
        leaves.render_into(size, &mut drawn);
        drawn
    }
}
