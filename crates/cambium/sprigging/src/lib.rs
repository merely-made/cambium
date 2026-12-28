use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};

use paint_list_api::items::PathItem;
use paint_list_api::{CommonPlacement, LayoutPoint, LayoutRect, RectItem};

mod angle;
mod arrange;
mod button_shape;
mod contour;
mod dial;
mod dimension;
mod event;
mod glyphs;
mod grid;
mod path;
mod splice;
mod tab_shape;

pub use angle::{AngleStrip, AngleStripMark};
pub use arrange::{Placement, VirtualWindow};
pub use button_shape::{
    ButtonColors, ButtonEdge, ButtonFill, ButtonForm, ButtonPaint, ButtonPress, ButtonShapeLeaf,
    ButtonState, SINK_DEPTH, standing_out,
};
pub use contour::Contour;
pub use dial::{Dial, DialColors, DialTurn};
pub use dimension::{DimensionLine, DimensionLineTraversal};
pub use event::{
    CancelReason, InteractionId, LeafAction, LeafButton, LeafEvent, LeafInput, LeafKey,
    LeafModifiers, LeafPhase,
};
pub use glyphs::{
    GraphAtlasCompoundPath, GraphAtlasPolygon, GraphCanvas, GraphGlyph, GraphGlyphNode,
    GraphGlyphRelation, GraphViewport, Knob, KnobValue, Meter, RelationLine,
};
pub use grid::{GridColumn, GridSpec};
pub use paint_list_api::items::{DashPattern, PathData, StrokeCap, StrokeJoin, StrokeStyle};
pub use paint_list_api::{ColorF, PaintCmd};
pub use path::Path;
pub use splice::{LeafRefusal, Nesting, SpliceFault, check_splice};
pub use tab_shape::{
    TAB_LINE, TabContour, TabSpan, TabTouch, TabsColors, TabsFade, TabsFadeLeaf, TabsPaint,
    TabsShapeLeaf,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SizeHint {
    pub width: Option<f32>,
    pub height: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

pub struct PaintCx<'a> {
    cmds: &'a mut Vec<PaintCmd>,
    images: Vec<paint_list_api::ImageResource>,
    scene: Option<vello::Scene>,
    size: Size,
}

impl<'a> PaintCx<'a> {
    pub fn new(cmds: &'a mut Vec<PaintCmd>, size: Size) -> Self {
        Self {
            cmds,
            images: Vec::new(),
            scene: None,
            size,
        }
    }

    pub fn scene(&mut self) -> &mut vello::Scene {
        self.scene.get_or_insert_with(vello::Scene::new)
    }

    pub fn set_scene(&mut self, scene: vello::Scene) {
        self.scene = Some(scene);
    }

    pub(crate) fn take_scene(&mut self) -> Option<vello::Scene> {
        self.scene.take()
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn emit(&mut self, cmd: PaintCmd) {
        self.cmds.push(cmd);
    }

    pub fn push_clip_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.cmds.push(PaintCmd::PushClip(paint_list_api::ClipSpec {
            kind: paint_list_api::ClipKind::Rect(LayoutRect::new(
                LayoutPoint::new(x, y),
                LayoutPoint::new(x + w, y + h),
            )),
        }));
    }

    pub fn pop_clip(&mut self) {
        self.cmds.push(PaintCmd::PopClip);
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: ColorF) {
        self.cmds.push(PaintCmd::DrawRect(RectItem {
            placement: CommonPlacement::new(LayoutRect::new(
                LayoutPoint::new(x, y),
                LayoutPoint::new(x + w, y + h),
            )),
            color,
        }));
    }

    pub fn path(&mut self, path: PathData, fill: Option<ColorF>, stroke: Option<StrokeStyle>) {
        let s = self.size;
        self.cmds.push(PaintCmd::DrawPath(PathItem {
            placement: CommonPlacement::new(LayoutRect::new(
                LayoutPoint::new(0.0, 0.0),
                LayoutPoint::new(s.width, s.height),
            )),
            path,
            fill,
            stroke,
        }));
    }

    pub fn fill_path(&mut self, path: PathData, color: ColorF) {
        self.path(path, Some(color), None);
    }

    pub fn stroke_path(&mut self, path: PathData, style: StrokeStyle) {
        self.path(path, None, Some(style));
    }
}

pub fn solid_stroke(color: ColorF, width: f32) -> StrokeStyle {
    StrokeStyle {
        color,
        width,
        cap: StrokeCap::Butt,
        join: StrokeJoin::Miter,
        dash: None,
    }
}

pub fn round_stroke(color: ColorF, width: f32) -> StrokeStyle {
    StrokeStyle {
        color,
        width,
        cap: StrokeCap::Round,
        join: StrokeJoin::Round,
        dash: None,
    }
}

pub trait Leaf: std::any::Any {
    fn measure(&mut self, known: SizeHint, available: SizeHint) -> Size;

    fn paint(&mut self, cx: &mut PaintCx<'_>);

    fn event(&mut self, _ev: &LeafEvent) -> Option<LeafAction> {
        None
    }

    fn accessibility(&self, _node: &mut accesskit::Node) {}

    fn paint_dirty(&self) -> bool;

    fn layout_dirty(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
}

pub struct LeafRegistry<K: Eq + Hash> {
    leaves: HashMap<K, LeafEntry>,
}

struct LeafEntry {
    leaf: Box<dyn Leaf>,
    lifetime: Arc<()>,
    seed: RefCell<Option<accesskit::Node>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LeafDescription<K> {
    pub key: K,
    pub lifetime: LeafLifetime,
    pub node: Option<accesskit::Node>,
}

#[derive(Clone, Debug)]
pub struct LeafLifetime(Weak<()>);

impl PartialEq for LeafLifetime {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}
impl Eq for LeafLifetime {}

impl<K: Eq + Hash> Default for LeafRegistry<K> {
    fn default() -> Self {
        Self {
            leaves: HashMap::new(),
        }
    }
}

impl<K: Eq + Hash> LeafRegistry<K> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: K, leaf: Box<dyn Leaf>) {
        self.leaves.insert(
            key,
            LeafEntry {
                leaf,
                lifetime: Arc::new(()),
                seed: RefCell::new(None),
            },
        );
    }

    pub fn lifetime(&self, key: &K) -> Option<LeafLifetime> {
        self.leaves
            .get(key)
            .map(|entry| LeafLifetime(Arc::downgrade(&entry.lifetime)))
    }

    pub fn get(&self, key: &K) -> Option<&(dyn Leaf + 'static)> {
        self.leaves.get(key).map(|entry| entry.leaf.as_ref())
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut (dyn Leaf + 'static)> {
        self.leaves.get_mut(key).map(|entry| entry.leaf.as_mut())
    }

    pub fn get_mut_as<T: Leaf>(&mut self, key: &K) -> Option<&mut T> {
        self.leaves
            .get_mut(key)
            .and_then(|entry| (entry.leaf.as_mut() as &mut dyn std::any::Any).downcast_mut::<T>())
    }

    pub fn remove(&mut self, key: &K) -> Option<Box<dyn Leaf>> {
        self.leaves.remove(key).map(|entry| entry.leaf)
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.leaves.retain(|key, _| keep(key));
    }

    pub fn contains(&self, key: &K) -> bool {
        self.leaves.contains_key(key)
    }

    pub fn describe(&self, key: &K, node: &mut accesskit::Node) -> bool {
        let Some(entry) = self.leaves.get(key) else {
            return false;
        };
        entry.seed.replace(Some(node.clone()));
        entry.leaf.accessibility(node);
        true
    }

    /// As `describe`, for a node made from the leaf's element: the name, place, children and
    /// state the element gave stay.
    pub fn describe_element(&self, key: &K, node: &mut accesskit::Node) -> bool {
        let element = node.clone();
        if !self.describe(key, node) {
            return false;
        }
        if let Some(label) = element.label() {
            node.set_label(label);
        }
        match element.bounds() {
            Some(bounds) => node.set_bounds(bounds),
            None => node.clear_bounds(),
        }
        match element.transform() {
            Some(transform) => node.set_transform(transform.clone()),
            None => node.clear_transform(),
        }
        node.set_children(element.children().to_vec());
        if element.is_disabled() {
            node.set_disabled();
        }
        if element.is_hidden() {
            node.set_hidden();
        }
        if element.is_read_only() {
            node.set_read_only();
        }
        true
    }

    pub fn descriptions(&self) -> Vec<LeafDescription<K>>
    where
        K: Clone + Ord,
    {
        let mut said: Vec<_> = self
            .leaves
            .iter()
            .map(|(key, entry)| {
                let mut node = entry.seed.borrow().clone();
                if let Some(node) = node.as_mut() {
                    entry.leaf.accessibility(node);
                }
                LeafDescription {
                    key: key.clone(),
                    lifetime: LeafLifetime(Arc::downgrade(&entry.lifetime)),
                    node,
                }
            })
            .collect();
        said.sort_unstable_by(|a, b| a.key.cmp(&b.key));
        said
    }

    pub fn is_empty(&self) -> bool {
        self.leaves.is_empty()
    }
}

/// Takes back the actions a disabled, hidden or read-only node must not offer.
pub fn restrict_actions(node: &mut accesskit::Node) {
    use accesskit::Action;
    if node.is_disabled() || node.is_hidden() {
        let scrolls = node.supports_action(Action::ScrollIntoView) && !node.is_hidden();
        node.clear_actions();
        if scrolls {
            node.add_action(Action::ScrollIntoView);
        }
    }
    if node.is_read_only() {
        for action in [Action::SetValue, Action::Increment, Action::Decrement] {
            node.remove_action(action);
        }
    }
}

struct RenderedLeaf {
    lifetime: LeafLifetime,
    size: Size,
    splice: Vec<PaintCmd>,
    images: Vec<paint_list_api::ImageResource>,
    scene: Option<vello::Scene>,
    epoch: u64,
}

#[derive(Default)]
pub struct RenderedLeaves {
    map: HashMap<u64, RenderedLeaf>,
    refused: Vec<LeafRefusal>,
}

impl RenderedLeaves {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, key: u64) -> Option<&[PaintCmd]> {
        self.map.get(&key).map(|r| r.splice.as_slice())
    }

    pub fn scenes(&self) -> impl Iterator<Item = (u64, &vello::Scene, u64, Size)> {
        self.map
            .iter()
            .filter_map(|(k, r)| r.scene.as_ref().map(|s| (*k, s, r.epoch, r.size)))
    }

    pub fn path_a_entries(&self) -> impl Iterator<Item = (u64, u64, &[PaintCmd])> {
        self.map
            .iter()
            .filter(|(_, r)| r.scene.is_none())
            .map(|(k, r)| (*k, r.epoch, r.splice.as_slice()))
    }

    pub fn refused(&self) -> &[LeafRefusal] {
        &self.refused
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn retain_keys(&mut self, keep: impl Fn(u64) -> bool) {
        self.map.retain(|k, _| keep(*k));
    }
}

impl LeafRegistry<u64> {
    pub fn render_into(
        &mut self,
        size_of: impl Fn(u64) -> Option<Size>,
        out: &mut RenderedLeaves,
    ) -> usize {
        use paint_list_api::items::ExternalTextureItem;
        let mut painted = 0;
        static NEXT_PAINT_EPOCH: AtomicU64 = AtomicU64::new(1);
        out.refused.clear();
        out.map.retain(|key, cached| {
            self.leaves
                .get(key)
                .is_some_and(|entry| cached.lifetime.0.as_ptr() == Arc::as_ptr(&entry.lifetime))
        });
        for (key, entry) in self.leaves.iter_mut() {
            let leaf = &mut entry.leaf;
            let Some(size) = size_of(*key) else {
                continue;
            };
            let prior = out.map.get(key);
            let cached_size = prior.map(|r| r.size);
            if !leaf.paint_dirty() && cached_size == Some(size) {
                continue;
            }
            let lifetime = LeafLifetime(Arc::downgrade(&entry.lifetime));
            let prior_scene = out.map.remove(key).and_then(|r| r.scene);
            let epoch = NEXT_PAINT_EPOCH
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |epoch| {
                    epoch.checked_add(1)
                })
                .expect("leaf paint epoch exhausted");
            let mut cmds = Vec::new();
            let mut cx = PaintCx::new(&mut cmds, size);
            leaf.paint(&mut cx);
            let scene = cx.take_scene().or(prior_scene);
            let images = cx.images;
            let entry = match scene {
                Some(scene) => RenderedLeaf {
                    images: Vec::new(),
                    lifetime,
                    size,
                    splice: vec![PaintCmd::DrawExternalTexture(ExternalTextureItem {
                        placement: CommonPlacement::new(LayoutRect::new(
                            LayoutPoint::new(0.0, 0.0),
                            LayoutPoint::new(size.width, size.height),
                        )),
                        texture_key: *key,
                        opacity: 1.0,
                        content_generation: None,
                    })],
                    scene: Some(scene),
                    epoch,
                },
                None => RenderedLeaf {
                    images,
                    lifetime,
                    size,
                    splice: match check_splice(&cmds) {
                        Ok(()) => splice::contained(cmds, size),
                        Err(fault) => {
                            out.refused.push(LeafRefusal {
                                key: *key,
                                leaf: leaf.name(),
                                fault,
                            });
                            Vec::new()
                        },
                    },
                    scene: None,
                    epoch,
                },
            };
            out.map.insert(*key, entry);
            painted += 1;
        }
        painted
    }
}

mod images;

pub struct Swatch {
    pub color: ColorF,
    pub intrinsic: Size,
    dirty: bool,
}

impl Swatch {
    pub fn new(color: ColorF, intrinsic: Size) -> Self {
        Self {
            color,
            intrinsic,
            dirty: true,
        }
    }

    pub fn set_color(&mut self, color: ColorF) {
        self.color = color;
        self.dirty = true;
    }
}

fn access_color(color: ColorF) -> accesskit::Color {
    let channel = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    accesskit::Color {
        red: channel(color.r),
        green: channel(color.g),
        blue: channel(color.b),
        alpha: channel(color.a),
    }
}

impl Leaf for Swatch {
    fn accessibility(&self, node: &mut accesskit::Node) {
        node.set_role(accesskit::Role::ColorWell);
        node.set_color_value(access_color(self.color));
    }

    fn measure(&mut self, _known: SizeHint, _available: SizeHint) -> Size {
        self.intrinsic
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let s = cx.size();
        cx.fill_rect(0.0, 0.0, s.width, s.height, self.color);
        self.dirty = false;
    }

    fn paint_dirty(&self) -> bool {
        self.dirty
    }
}

#[cfg(test)]
mod tests;
