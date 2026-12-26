use std::{collections::HashMap, rc::Rc};

use genet_livery::{
    Device, IncrementalStyle, InteractionStates, LiveryLayout, LiveryPaintList, Overflow, StylePlane,
    StyleSet, TextPaintPhase, TextRange, TextSystem, ViewportSizes,
    emit_paint_list_with_text_system_scrolled_with_images, hit_test_with_scroll,
    layout_with_text_system,
};
use genet_render::{VisualAffinity, VisualCaret, VisualSelection};
use genet_scripted_dom::NodeId;
use layout_dom_api::{DomMutation, LayoutDom, LocalName, Namespace, NodeKind};
use paint_list_api::{
    ColorF, CommonPlacement, DeviceIntSize, HitTestItem, LayoutPoint, LayoutRect, LayoutSize,
    PaintCmd, RectItem,
};

mod a11y_journal;
pub(crate) use a11y_journal::A11yJournal;
mod embedding;
pub use embedding::{LayoutUpdate, PaintPlanes};
#[cfg(test)]
mod graph_label_tests;
#[cfg(test)]
mod hidden_panel_tests;
#[cfg(test)]
mod incremental_tests;
mod input_planes;
mod interaction;
pub use interaction::Interaction;
mod presented_input;
mod producer;
pub(crate) use presented_input::PresentedInput;
pub use presented_input::SemanticStamp;
pub(crate) use presented_input::{FrozenDomCapture, FrozenDomWork};
#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_paint_tests;
#[cfg(test)]
mod window_overflow_tests;

pub(crate) type FocusedTextPaint = (NodeId, Option<VisualCaret>, Option<(usize, usize)>);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ScrollTarget {
    Document,
    Element(NodeId),
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum ScrollAlign {
    #[default]
    Start,
    Nearest,
    End,
}

#[derive(Clone)]
pub struct HostVectors {
    pub source: crate::VectorImageSource,
    pub scale: f32,
}

pub(crate) struct HostImageLookup<'a> {
    pub(crate) bytes: &'a HashMap<String, Vec<u8>>,
    pub(crate) vectors: Option<&'a HostVectors>,
}

impl genet_livery::ImageSourceLookup for HostImageLookup<'_> {
    fn vector(&self, key: &str) -> Option<std::sync::Arc<dyn genet_livery::VectorImage>> {
        let vectors = self.vectors?;
        (vectors.source)(key, vectors.scale)
    }

    fn get(&self, key: &str) -> Option<&Vec<u8>> {
        self.bytes.get(key)
    }
}

pub struct OwnedLayout {
    style_set: StyleSet,
    interaction_dependencies: interaction::Dependencies,
    device: Device,
    interactions: InteractionStates<NodeId>,
    interaction: Interaction,
    marked: interaction::Marked,
    style: IncrementalStyle<NodeId>,
    styles: Rc<StylePlane<NodeId>>,
    fragments: Rc<LiveryLayout<NodeId>>,
    input_planes: input_planes::InputPlanes,
    text: TextSystem,
    font_registration_errors: Vec<genet_livery::GenericFontError>,
    viewport: (f32, f32),
    viewport_scroll: (f32, f32),
    element_scroll: Rc<HashMap<NodeId, (f32, f32)>>,
    /// The axes the window scrolls along: a page can hide what overflows its outermost box.
    window_axes: (bool, bool),
    content_extent: (f32, f32),
    images: HashMap<String, Vec<u8>>,
    vectors: Option<HostVectors>,
    style_resolve_us: u64,
    layout_with_text_us: u64,
    content_extent_us: u64,
    pub(crate) borrowed_work: genet_livery::BorrowedLayoutWork,
    last_layout_retained: bool,
    paint_cache: genet_livery::RetainedTextPaint,
    pending_paint_text: Option<NodeId>,
    /// How far the content of these elements is painted from where it is laid out.
    content_offsets: HashMap<u64, (f32, f32)>,
    generation: u64,
    input_lifetime: std::sync::Arc<()>,
    a11y_journal: Option<A11yJournal>,
}

#[derive(Default)]
pub(crate) struct CustomLeafBoxes {
    pub(crate) sizes: Vec<(u64, (f32, f32))>,
    pub(crate) node_visits: usize,
}

impl OwnedLayout {
    pub(crate) fn custom_leaf_boxes<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
    ) -> CustomLeafBoxes {
        let mut boxes = CustomLeafBoxes::default();
        self.walk_painted_geometry(dom, |node, geometry| {
            boxes.node_visits += 1;
            if geometry.placement_visible
                && let Some(key) = custom_leaf_key(dom, node)
                && let Some((_, _, width, height)) = geometry.content_rect
            {
                boxes.sizes.push((key, (width, height)));
            }
        });
        boxes
    }

    pub(crate) fn hit_test<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        x: f32,
        y: f32,
    ) -> Option<NodeId> {
        hit_test_with_scroll(
            dom,
            &self.styles,
            &self.fragments,
            &self.element_scroll,
            x + self.viewport_scroll.0,
            y + self.viewport_scroll.1,
        )
    }

    pub fn painted_rect<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
    ) -> Option<(f32, f32, f32, f32)> {
        let fragment = self.fragments.get(node)?;
        let (nested_x, nested_y) = ancestor_scroll(dom, node, &self.element_scroll);
        Some((
            fragment.x - self.viewport_scroll.0 - nested_x,
            fragment.y - self.viewport_scroll.1 - nested_y,
            fragment.width,
            fragment.height,
        ))
    }

    /// Where an element's box is in the document, however far that is scrolled.
    pub(crate) fn page_rect(&self, node: NodeId) -> Option<(f32, f32, f32, f32)> {
        let fragment = self.fragments.get(node)?;
        Some((fragment.x, fragment.y, fragment.width, fragment.height))
    }

    /// Where an element's box begins across the document, and how wide it is.
    pub(crate) fn start_and_width(&self, node: NodeId) -> Option<(f32, f32)> {
        self.page_rect(node).map(|(x, _, width, _)| (x, width))
    }

    pub(crate) fn walk_painted_geometry<'a, D: LayoutDom<NodeId = NodeId>>(
        &'a self,
        dom: &D,
        mut visit: impl FnMut(NodeId, genet_livery::TranslatedGeometry<'a>),
    ) {
        genet_livery::walk_translated_geometry(
            dom,
            &self.styles,
            &self.fragments,
            &self.element_scroll,
            |node, mut geometry| {
                if let Some(rect) = &mut geometry.border_rect {
                    rect.0 -= self.viewport_scroll.0;
                    rect.1 -= self.viewport_scroll.1;
                }
                if let Some(rect) = &mut geometry.content_rect {
                    rect.0 -= self.viewport_scroll.0;
                    rect.1 -= self.viewport_scroll.1;
                }
                geometry.ancestor_scroll.0 += self.viewport_scroll.0;
                geometry.ancestor_scroll.1 += self.viewport_scroll.1;
                visit(node, geometry);
            },
        );
    }

    pub fn visible_rect<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
    ) -> Option<(f32, f32, f32, f32)> {
        let rect = self.uncut_rect(dom, node)?;
        intersect(rect, (0.0, 0.0, self.viewport.0, self.viewport.1))
    }

    /// What the boxes around an element leave of it, whether the window shows that or not.
    pub(crate) fn uncut_rect<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
    ) -> Option<(f32, f32, f32, f32)> {
        let mut rect = self.painted_rect(dom, node)?;
        let mut ancestor = dom.parent(node);
        while let Some(current) = ancestor {
            if let Some(clip) = self.content_clip(dom, current) {
                rect = intersect(rect, clip)?;
            }
            ancestor = dom.parent(current);
        }
        Some(rect)
    }

    fn content_scroll<D: LayoutDom<NodeId = NodeId>>(&self, dom: &D, node: NodeId) -> (f32, f32) {
        let (nested_x, nested_y) = ancestor_scroll(dom, node, &self.element_scroll);
        let (own_x, own_y) = self.element_scroll.get(&node).copied().unwrap_or_default();
        (
            self.viewport_scroll.0 + nested_x + own_x,
            self.viewport_scroll.1 + nested_y + own_y,
        )
    }

    fn content_clip<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
    ) -> Option<(f32, f32, f32, f32)> {
        if !clips_content(&self.styles, node) {
            return None;
        }
        let (x, y, width, height) = self.painted_rect(dom, node)?;
        let px = |property| computed_px(&self.styles, node, property);
        let (left, right) = (px("border-left-width"), px("border-right-width"));
        let (top, bottom) = (px("border-top-width"), px("border-bottom-width"));
        Some((
            x + left,
            y + top,
            (width - left - right).max(0.0),
            (height - top - bottom).max(0.0),
        ))
    }

    /// Whether a box cuts off all that it holds, and is meant to: its own style makes it so small,
    /// as with what only a screen reader reads. A box that others leave no room for isn't.
    pub(crate) fn is_shut<D: LayoutDom<NodeId = NodeId>>(&self, dom: &D, node: NodeId) -> bool {
        let clip = self.content_clip(dom, node);
        let is_meant = |side: &str| {
            let size = self.computed_value(node, side);
            let size = size.and_then(|size| size.strip_suffix("px")?.parse::<f32>().ok());
            size.is_some_and(|size| size <= SHUT)
        };
        clip.is_some_and(|(_, _, width, height)| width.min(height) <= SHUT)
            && ["width", "height", "max-width", "max-height"]
                .into_iter()
                .any(is_meant)
    }

    fn horizontal_scroll_container<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
    ) -> Option<(NodeId, f32)> {
        let mut candidate = Some(node);
        while let Some(box_node) = candidate {
            if scroll_axes(&self.styles, box_node).0 {
                let range = element_scroll_range(dom, &self.styles, &self.fragments, box_node).0;
                if range > 0.0 {
                    return Some((box_node, range));
                }
            }
            candidate = dom.parent(box_node);
        }
        None
    }

    pub fn computed_value(&self, node: NodeId, property: &str) -> Option<String> {
        self.styles.computed_style(node, property)
    }

    pub(crate) fn computed_px(&self, node: NodeId, property: &str) -> f32 {
        computed_px(&self.styles, node, property)
    }

    pub fn computed_custom_property(&self, node: NodeId, name: &str) -> Option<String> {
        let properties = self.styles.custom_properties(node)?;
        properties
            .get(&format!("--{name}"))
            .or_else(|| properties.get(name))
            .cloned()
    }
}

fn clips_content(styles: &StylePlane<NodeId>, node: NodeId) -> bool {
    used_overflow(styles, node)
        .into_iter()
        .any(|used| used != Overflow::Visible)
}

fn scroll_axes(styles: &StylePlane<NodeId>, node: NodeId) -> (bool, bool) {
    let [x, y] =
        used_overflow(styles, node).map(|used| matches!(used, Overflow::Auto | Overflow::Scroll));
    (x, y)
}

/// What a box does with its overflow. The outermost box has none left once the window takes it,
/// though its computed style still says what the page set.
fn used_overflow(styles: &StylePlane<NodeId>, node: NodeId) -> [Overflow; 2] {
    styles
        .get(node)
        .map_or([Overflow::Visible; 2], |style| [style.overflow_x, style.overflow_y])
}

fn computed_px(styles: &StylePlane<NodeId>, node: NodeId, property: &str) -> f32 {
    styles
        .computed_style(node, property)
        .and_then(|value| value.strip_suffix("px")?.trim().parse().ok())
        .unwrap_or(0.0)
}

fn intersect(
    (x, y, width, height): (f32, f32, f32, f32),
    (clip_x, clip_y, clip_width, clip_height): (f32, f32, f32, f32),
) -> Option<(f32, f32, f32, f32)> {
    let left = x.max(clip_x);
    let top = y.max(clip_y);
    let right = (x + width).min(clip_x + clip_width);
    let bottom = (y + height).min(clip_y + clip_height);
    (right > left && bottom > top).then_some((left, top, right - left, bottom - top))
}

fn clip_text_rect(
    mut rect: genet_livery::TextRect,
    (x, y, width, height): (f32, f32, f32, f32),
) -> Option<genet_livery::TextRect> {
    let left = rect.x.max(x);
    let top = rect.y.max(y);
    let right = (rect.x + rect.width).min(x + width);
    let bottom = (rect.y + rect.height).min(y + height);
    if right <= left || bottom <= top {
        return None;
    }
    rect.x = left;
    rect.y = top;
    rect.width = right - left;
    rect.height = bottom - top;
    Some(rect)
}

fn register_fonts(
    text: &mut TextSystem,
    fonts: &[crate::HostFont],
) -> Vec<genet_livery::GenericFontError> {
    let mut errors = Vec::new();
    for font in fonts {
        match font.family.as_deref() {
            Some(generic @ ("sans-serif" | "serif" | "monospace" | "system-ui")) => {
                match text.register_generic_font_bytes(font.bytes.clone(), generic) {
                    Ok(_) => text.register_font_face_bytes(
                        font.bytes.clone(),
                        generic,
                        Default::default(),
                    ),
                    Err(error) => errors.push(error),
                }
            },
            Some(family) => {
                text.register_font_face_bytes(font.bytes.clone(), family, Default::default())
            },
            None => text.register_font_bytes(font.bytes.clone()),
        }
    }
    errors
}

fn text_rect_command(rect: genet_livery::TextRect, color: ColorF) -> PaintCmd {
    PaintCmd::DrawRect(RectItem {
        placement: CommonPlacement::new(LayoutRect::from_origin_and_size(
            LayoutPoint::new(rect.x, rect.y),
            LayoutSize::new(rect.width, rect.height),
        )),
        color,
    })
}

/// How far the page reaches along the axes the window scrolls.
fn content_extent(
    styles: &StylePlane<NodeId>,
    fragments: &LiveryLayout<NodeId>,
    (scrolls_x, scrolls_y): (bool, bool),
) -> (f32, f32) {
    let (x, y) = genet_livery::page_extent(styles, fragments);
    (if scrolls_x { x } else { 0.0 }, if scrolls_y { y } else { 0.0 })
}

fn elapsed_us(elapsed: crate::Duration) -> u64 {
    elapsed.as_micros().min(u64::MAX as u128) as u64
}

pub(crate) fn flat_nodes<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
) -> impl Iterator<Item = NodeId> + '_ {
    let mut pending = vec![dom.document()];
    std::iter::from_fn(move || {
        let node = pending.pop()?;
        let start = pending.len();
        pending.extend(dom.flat_children(node));
        pending[start..].reverse();
        Some(node)
    })
}

fn walk<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId, visit: &mut impl FnMut(NodeId)) {
    visit(node);
    for child in dom.dom_children(node) {
        walk(dom, child, visit);
    }
}

pub(crate) use cambium::{custom_leaf_key, is_custom_leaf as has_custom_leaf_tag};

/// A box that leaves less than this of what it holds hides it, in px.
const SHUT: f32 = 2.0;

fn ancestor_scroll<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    node: NodeId,
    scroll: &HashMap<NodeId, (f32, f32)>,
) -> (f32, f32) {
    let mut total = (0.0, 0.0);
    let mut current = dom.parent(node);
    while let Some(parent) = current {
        if let Some((x, y)) = scroll.get(&parent) {
            total.0 += x;
            total.1 += y;
        }
        current = dom.parent(parent);
    }
    total
}

fn text_positions<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    node: NodeId,
    offset: usize,
) -> Vec<(NodeId, usize)> {
    let mut start = 0;
    let (mut inside, mut ending, mut last) = (None, None, None);
    walk(dom, node, &mut |descendant| {
        let Some(text) = dom.text(descendant).filter(|text| !text.is_empty()) else {
            return;
        };
        let end = start + text.len();
        if inside.is_none() && (start..end).contains(&offset) {
            inside = Some((descendant, offset - start));
        }
        if ending.is_none() && offset == end {
            ending = Some((descendant, text.len()));
        }
        last = Some((descendant, text.len()));
        start = end;
    });
    match (inside, ending) {
        (None, None) => last.into_iter().collect(),
        (inside, ending) => inside.into_iter().chain(ending).collect(),
    }
}

fn element_offset<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    node: NodeId,
    text_node: NodeId,
    offset: usize,
) -> Option<usize> {
    let (mut before, mut found) = (0, false);
    walk(dom, node, &mut |descendant| {
        if found {
            return;
        }
        if descendant == text_node {
            found = true;
        } else if let Some(text) = dom.text(descendant) {
            before += text.len();
        }
    });
    found.then_some(before + offset)
}

fn node_text<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> String {
    if let Some(text) = dom.text(node) {
        return text.to_owned();
    }
    let mut text = String::new();
    for child in dom.dom_children(node) {
        text.push_str(&node_text(dom, child));
    }
    text
}

#[path = "owned_layout/text_geometry.rs"]
mod text_geometry;

#[path = "owned_layout/caret_motion.rs"]
mod caret_motion;
pub(crate) use caret_motion::{CaretStep, PlacedText, PressUnit};
#[cfg(test)]
mod caret_motion_tests;

#[path = "owned_layout/text_measure.rs"]
mod text_measure;
use text_measure::TextPlane;
pub(crate) use text_measure::{BlankLines, LaidText, Letter, on_one_line, union};
#[cfg(test)]
mod text_measure_tests;

#[path = "owned_layout/room.rs"]
mod room;
pub(crate) use room::Room;

#[path = "owned_layout/scrolling.rs"]
mod scrolling;

use scrolling::element_scroll_range;

#[path = "owned_layout/scrollbars.rs"]
pub(crate) mod scrollbars;
pub(crate) use scrollbars::parse_css_color;
pub use scrollbars::{ScrollAxis, ScrollbarGeometry};

#[path = "owned_layout/touch_action.rs"]
pub(crate) mod touch_action;

#[path = "owned_layout/painting.rs"]
mod painting;
pub(crate) use painting::Content;

#[path = "owned_layout/construction.rs"]
mod construction;
