//! The drawn buttons in another layout than the one on the screen.
use std::collections::HashMap;

use cambium::BUTTON_SHAPE_ATTRIBUTE;
use layout_dom_api::LayoutDom;
use sprigging::{LeafRegistry, RenderedLeaves, Size};

use super::{ButtonShapes, Moment, attribute};
use crate::{NodeId, OwnedLayout, WindowDom};

/// Whether the look of a button is a drawn shape.
pub(crate) fn is_drawn(dom: &WindowDom<'_>, button: NodeId) -> bool {
    dom.dom_children(button)
        .any(|child| attribute(dom, child, BUTTON_SHAPE_ATTRIBUTE).is_some())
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
