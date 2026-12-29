use super::{
    HashMap, LayoutDom, LiveryLayout, NodeId, OwnedLayout, PlacedText, StylePlane, TextPlane,
    VisualAffinity, VisualCaret, ancestor_scroll, custom_leaf_key, element_offset,
};
use crate::{WindowDom, producer::ProducerRegistry};

mod dom;
pub(crate) use dom::{FrozenDom, FrozenDomCapture, FrozenDomWork};
use std::rc::Rc;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug)]
pub(crate) struct PresentedInput {
    dom: FrozenDom,
    pub(super) styles: Rc<StylePlane<NodeId>>,
    pub(super) fragments: Rc<LiveryLayout<NodeId>>,
    viewport_scroll: (f32, f32),
    element_scroll: Rc<HashMap<NodeId, (f32, f32)>>,
    dom_sequence: u64,
    layout_generation: u64,
    pub(super) layout_lifetime: std::sync::Arc<()>,
}

impl OwnedLayout {
    #[cfg(test)]
    pub(crate) fn presented_input(&self, dom: &WindowDom<'_>) -> PresentedInput {
        self.presented_input_with_dom(dom, FrozenDom::capture(dom))
    }

    pub(crate) fn presented_input_with_dom(
        &self,
        dom: &WindowDom<'_>,
        frozen: FrozenDom,
    ) -> PresentedInput {
        let (styles, fragments) = self.capture_input_planes();
        PresentedInput {
            dom: frozen,
            styles,
            fragments,
            viewport_scroll: self.viewport_scroll,
            element_scroll: self.element_scroll.clone(),
            dom_sequence: dom_sequence(dom),
            layout_generation: self.generation,
            layout_lifetime: self.input_lifetime.clone(),
        }
    }
}

impl PresentedInput {
    pub(crate) fn dom_sequence(&self) -> u64 {
        self.dom_sequence
    }

    pub(crate) fn layout_generation(&self) -> u64 {
        self.layout_generation
    }

    pub(crate) fn matches_layout(&self, layout: &OwnedLayout) -> bool {
        std::sync::Arc::ptr_eq(&self.layout_lifetime, &layout.input_lifetime)
            && self.layout_generation == layout.generation
            && self.viewport_scroll == layout.viewport_scroll
            && self.element_scroll == layout.element_scroll
    }

    pub(crate) fn matches_dom(&self, dom: &WindowDom<'_>) -> bool {
        self.dom.matches_dom(dom)
    }

    pub(crate) fn hit_at(&self, x: f32, y: f32) -> Option<NodeId> {
        genet_livery::hit_test_with_scroll(
            &self.dom,
            &self.styles,
            &self.fragments,
            &self.element_scroll,
            x + self.viewport_scroll.0,
            y + self.viewport_scroll.1,
        )
    }

    pub(crate) fn local_in(
        &self,
        node: NodeId,
        cursor: (f32, f32),
    ) -> Option<((f32, f32), (f32, f32))> {
        let geometry = self.geometry(node)?;
        let point = (
            cursor.0 + self.viewport_scroll.0,
            cursor.1 + self.viewport_scroll.1,
        );
        if custom_leaf_key(&self.dom, node).is_some() {
            Some((
                geometry.map_to_local(point.0, point.1)?,
                geometry.content_size(),
            ))
        } else {
            Some((
                geometry.map_to_border_local(point.0, point.1)?,
                geometry.border_size(),
            ))
        }
    }

    pub(crate) fn admits_producer_pointer(
        &self,
        node: NodeId,
        cursor: (f32, f32),
        producers: &ProducerRegistry,
    ) -> bool {
        if !self.dom.is_live(node) {
            return false;
        }
        if custom_leaf_key(&self.dom, node)
            .filter(|key| producers.contains(*key))
            .is_none()
        {
            return true;
        }
        self.geometry(node).is_some_and(|geometry| {
            geometry
                .map_to_content(
                    cursor.0 + self.viewport_scroll.0,
                    cursor.1 + self.viewport_scroll.1,
                )
                .is_some()
        })
    }

    pub(crate) fn placed_text<'a>(
        &'a self,
        field: NodeId,
        value: &'a str,
    ) -> Option<PlacedText<'a>> {
        let plane = TextPlane {
            styles: &self.styles,
            fragments: &self.fragments,
        };
        self.dom.is_live(field).then_some(())?;
        PlacedText::of(plane, &self.dom, field, value)
    }

    /// A point of the window as a point among the letters of a field.
    pub(crate) fn text_point(&self, field: NodeId, x: f32, y: f32) -> Option<(f32, f32)> {
        if !self.dom.is_live(field) || !x.is_finite() || !y.is_finite() {
            return None;
        }
        let (nested_x, nested_y) = ancestor_scroll(&self.fragments, &self.element_scroll, field);
        let (own_x, own_y) = self.element_scroll.get(&field).copied().unwrap_or_default();
        Some((
            x + self.viewport_scroll.0 + nested_x + own_x,
            y + self.viewport_scroll.1 + nested_y + own_y,
        ))
    }

    pub(crate) fn caret_position(&self, node: NodeId, x: f32, y: f32) -> Option<VisualCaret> {
        let (x, y) = self.text_point(node, x, y)?;
        let (text_node, byte) = self.fragments.text_position_at_point(x, y)?;
        Some(VisualCaret {
            byte: element_offset(&self.dom, node, text_node, byte)?,
            affinity: VisualAffinity::Downstream,
        })
    }

    fn geometry(&self, node: NodeId) -> Option<genet_livery::ElementGeometry> {
        if !self.dom.is_live(node) {
            return None;
        }
        genet_livery::element_geometry(
            &self.dom,
            &self.styles,
            &self.fragments,
            &self.element_scroll,
            node,
        )
    }
}

#[derive(Clone, Debug)]
pub struct SemanticStamp {
    source_document: NodeId,
    document: NodeId,
    dom_sequence: u64,
    layout_lifetime: std::sync::Arc<()>,
    layout_generation: u64,
    viewport_scroll: (f32, f32),
    element_scroll: Rc<HashMap<NodeId, (f32, f32)>>,
}

impl PartialEq for SemanticStamp {
    fn eq(&self, other: &Self) -> bool {
        self.source_document == other.source_document
            && self.document == other.document
            && self.dom_sequence == other.dom_sequence
            && std::sync::Arc::ptr_eq(&self.layout_lifetime, &other.layout_lifetime)
            && self.layout_generation == other.layout_generation
            && self.viewport_scroll == other.viewport_scroll
            && self.element_scroll == other.element_scroll
    }
}

impl SemanticStamp {
    pub fn matches(&self, layout: &OwnedLayout, dom: &WindowDom<'_>) -> bool {
        self.source_document == dom.dom().document()
            && self.document == dom.document()
            && self.dom_sequence == dom_sequence(dom)
            && std::sync::Arc::ptr_eq(&self.layout_lifetime, &layout.input_lifetime)
            && self.layout_generation == layout.generation
            && self.viewport_scroll == layout.viewport_scroll
            && self.element_scroll == layout.element_scroll
    }
}

impl OwnedLayout {
    pub fn semantic_stamp(&self, dom: &WindowDom<'_>) -> SemanticStamp {
        SemanticStamp {
            source_document: dom.dom().document(),
            document: dom.document(),
            dom_sequence: dom_sequence(dom),
            layout_lifetime: self.input_lifetime.clone(),
            layout_generation: self.generation,
            viewport_scroll: self.viewport_scroll,
            element_scroll: self.element_scroll.clone(),
        }
    }
}

fn dom_sequence(dom: &WindowDom<'_>) -> u64 {
    let (base, pending) = dom.dom().pending_mutations();
    base.saturating_add(pending.len() as u64)
}
