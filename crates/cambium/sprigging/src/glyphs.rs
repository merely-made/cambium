use paint_list_api::ColorF;
use paint_list_api::items::DashPattern;

use crate::path::Path;
use crate::{
    Leaf, LeafAction, LeafButton, LeafEvent, LeafInput, LeafKey, LeafPhase, PaintCx, Size,
    SizeHint, round_stroke,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphGlyphNode {
    pub x: f32,
    pub y: f32,
    pub color: ColorF,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphGlyphRelation {
    pub points: Vec<(f32, f32)>,
    pub emphasized: bool,
    pub line: RelationLine,
    pub start_arrow: bool,
    pub end_arrow: bool,
    pub opposed: bool,
    pub strength: f32,
}

fn relation_mark_paths(
    points: &[(f32, f32)],
    start: bool,
    end: bool,
    opposed: bool,
) -> Vec<Vec<(f32, f32)>> {
    let segments = points
        .windows(2)
        .filter_map(|p| {
            let dx = p[1].0 - p[0].0;
            let dy = p[1].1 - p[0].1;
            let length = dx.hypot(dy);
            (length.is_finite() && length > 0.001).then_some((
                p[0],
                dx / length,
                dy / length,
                length,
            ))
        })
        .collect::<Vec<_>>();
    let total = segments.iter().map(|s| s.3).sum::<f32>();
    if total <= 0.001 {
        return Vec::new();
    }
    let sample = |fraction: f32| {
        let mut remaining = total * fraction;
        for &(p, dx, dy, length) in &segments {
            if remaining <= length {
                return ((p.0 + dx * remaining, p.1 + dy * remaining), (dx, dy));
            }
            remaining -= length;
        }
        (*points.last().unwrap(), (1.0, 0.0))
    };
    let mut marks = Vec::new();
    let size = (total * 0.12).clamp(2.0, 8.0);
    for (enabled, fraction, direction) in [(start, 0.22, -1.0), (end, 0.78, 1.0)] {
        if !enabled {
            continue;
        }
        let (tip, (dx, dy)) = sample(fraction);
        let back = (tip.0 - dx * size * direction, tip.1 - dy * size * direction);
        marks.push(vec![
            (back.0 - dy * size * 0.55, back.1 + dx * size * 0.55),
            tip,
            (back.0 + dy * size * 0.55, back.1 - dx * size * 0.55),
        ]);
    }
    if opposed {
        let (center, (dx, dy)) = sample(0.5);
        for sign in [-1.0, 1.0] {
            let v = (
                (dx - dy * sign) * size * 0.55,
                (dy + dx * sign) * size * 0.55,
            );
            marks.push(vec![
                (center.0 - v.0, center.1 - v.1),
                (center.0 + v.0, center.1 + v.1),
            ]);
        }
    }
    marks
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RelationLine {
    #[default]
    Solid,
    Heavy,
    Dashed,
    Dotted,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphAtlasPolygon {
    pub points: Vec<(f32, f32)>,
    pub fill: ColorF,
    pub stroke: Option<ColorF>,
    pub stroke_width: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphAtlasCompoundPath {
    pub contours: Vec<Vec<(f32, f32)>>,
    pub fill: ColorF,
    pub stroke: Option<ColorF>,
    pub stroke_width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphViewport {
    pub pan: (f32, f32),
    pub zoom: f32,
}

impl Default for GraphViewport {
    fn default() -> Self {
        Self {
            pan: (0.0, 0.0),
            zoom: 1.0,
        }
    }
}

impl GraphViewport {
    /// Keep an inner-frame anchor fixed at the zoom accepted by the host.
    pub fn zoom_about(&mut self, anchor: (f32, f32), zoom: f32) {
        if zoom == self.zoom || !zoom.is_finite() || zoom <= 0.0 {
            return;
        }
        let size = Size {
            width: 1.0,
            height: 1.0,
        };
        let (leaf, mut camera) = self.leaf(size, 0.);
        camera.zoom_about(sceno::Vec2::new(anchor.0, anchor.1), zoom);
        let pan = leaf.pan_of(camera);
        self.pan = (pan.x, pan.y);
        self.zoom = camera.zoom;
    }

    fn leaf(self, size: Size, inset: f32) -> (scenery::unit::Leaf, scenery::Camera) {
        let leaf = scenery::unit::Leaf {
            inner: sceno::Size2::new(
                (size.width - 2.0 * inset).max(0.),
                (size.height - 2.0 * inset).max(0.),
            ),
            inset,
        };
        (
            leaf,
            leaf.camera(
                sceno::Vec2::new(self.pan.0, self.pan.1),
                self.zoom.max(0.01),
            ),
        )
    }

    pub fn project(self, point: (f32, f32), size: Size, inset: f32) -> (f32, f32) {
        let (leaf, camera) = self.leaf(size, inset);
        let at = camera.to_screen(leaf.pixels(sceno::Vec2::new(point.0, point.1)));
        (at.x, at.y)
    }

    pub fn unproject(self, at: (f32, f32), size: Size, inset: f32) -> (f32, f32) {
        let (leaf, camera) = self.leaf(size, inset);
        let point = leaf.unit_at(camera, sceno::Vec2::new(at.0, at.1));
        (point.x, point.y)
    }
}

pub struct GraphCanvas {
    nodes: Vec<GraphGlyphNode>,
    edges: Vec<(u32, u32)>,
    relations: Vec<GraphGlyphRelation>,
    atlas_polygons: Vec<GraphAtlasPolygon>,
    atlas_paths: Vec<GraphAtlasCompoundPath>,
    pub node_radius: f32,
    pub node_spacing: f32,
    pub edge_width: f32,
    pub most_edges: usize,
    pub edge_color: ColorF,
    pub selection_color: ColorF,
    pub focus_color: ColorF,
    viewport: GraphViewport,
    selected: Option<u32>,
    focus: Option<u32>,
    hovered: Option<u32>,
    intrinsic: Size,
    dirty: bool,
}

impl GraphCanvas {
    pub fn new(nodes: Vec<GraphGlyphNode>, edges: Vec<(u32, u32)>, intrinsic: Size) -> Self {
        Self {
            nodes,
            edges,
            relations: Vec::new(),
            atlas_polygons: Vec::new(),
            atlas_paths: Vec::new(),
            node_radius: 2.5,
            node_spacing: 0.5,
            edge_width: 1.0,
            most_edges: usize::MAX,
            edge_color: ColorF {
                r: 0.5,
                g: 0.5,
                b: 0.55,
                a: 1.0,
            },
            selection_color: ColorF {
                r: 0.95,
                g: 0.72,
                b: 0.25,
                a: 1.0,
            },
            focus_color: ColorF {
                r: 0.30,
                g: 0.58,
                b: 0.95,
                a: 1.0,
            },
            viewport: GraphViewport::default(),
            selected: None,
            focus: None,
            hovered: None,
            intrinsic,
            dirty: true,
        }
    }

    pub fn set_graph(&mut self, nodes: Vec<GraphGlyphNode>, edges: Vec<(u32, u32)>) {
        self.nodes = nodes;
        self.edges = edges;
        self.dirty = true;
    }

    pub fn set_nodes(&mut self, nodes: impl IntoIterator<Item = GraphGlyphNode>) {
        self.nodes.clear();
        self.nodes.extend(nodes);
        self.dirty = true;
    }

    pub fn set_relations(&mut self, relations: Vec<GraphGlyphRelation>) {
        if self.relations != relations {
            self.relations = relations;
            self.dirty = true;
        }
    }

    pub fn set_atlas_polygons(&mut self, polygons: Vec<GraphAtlasPolygon>) {
        if self.atlas_polygons != polygons {
            self.atlas_polygons = polygons;
            self.dirty = true;
        }
    }

    pub fn set_atlas_paths(&mut self, paths: Vec<GraphAtlasCompoundPath>) {
        if self.atlas_paths != paths {
            self.atlas_paths = paths;
            self.dirty = true;
        }
    }

    pub fn set_viewport(&mut self, viewport: GraphViewport) {
        if self.viewport != viewport {
            self.viewport = viewport;
            self.dirty = true;
        }
    }

    pub fn viewport(&self) -> GraphViewport {
        self.viewport
    }

    pub fn set_emphasis(
        &mut self,
        selected: Option<u32>,
        focus: Option<u32>,
        hovered: Option<u32>,
    ) {
        if (self.selected, self.focus, self.hovered) != (selected, focus, hovered) {
            self.selected = selected;
            self.focus = focus;
            self.hovered = hovered;
            self.dirty = true;
        }
    }

    pub fn node_local_position(&self, index: usize, size: Size) -> Option<(f32, f32)> {
        self.place(self.nodes.get(index)?, size)
    }

    pub fn nearest_node(&self, point: (f32, f32), size: Size, within: f32) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| {
                let (x, y) = self.place(node, size)?;
                let away = (x - point.0).hypot(y - point.1);
                (away <= within).then_some((away, index))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, index)| index)
    }

    fn place(&self, node: &GraphGlyphNode, size: Size) -> Option<(f32, f32)> {
        let inset = self.node_radius + self.edge_width;
        let somewhere = node.x.is_finite() && node.y.is_finite();
        somewhere.then(|| self.viewport.project((node.x, node.y), size, inset))
    }
}

pub type GraphGlyph = GraphCanvas;

pub struct Meter {
    value: f32,
    peak: Option<f32>,
    pub vertical: bool,
    pub track_color: ColorF,
    pub fill_color: ColorF,
    pub peak_color: ColorF,
    pub peak_thickness: f32,
    intrinsic: Size,
    dirty: bool,
}

impl Meter {
    pub fn new(vertical: bool, intrinsic: Size) -> Self {
        Self {
            value: 0.0,
            peak: None,
            vertical,
            track_color: ColorF {
                r: 0.12,
                g: 0.12,
                b: 0.14,
                a: 1.0,
            },
            fill_color: ColorF {
                r: 0.30,
                g: 0.80,
                b: 0.35,
                a: 1.0,
            },
            peak_color: ColorF {
                r: 0.95,
                g: 0.85,
                b: 0.25,
                a: 1.0,
            },
            peak_thickness: 2.0,
            intrinsic,
            dirty: true,
        }
    }

    pub fn set_level(&mut self, value: f32, peak: Option<f32>) {
        let value = value.clamp(0.0, 1.0);
        let peak = peak.map(|p| p.clamp(0.0, 1.0));
        if value != self.value || peak != self.peak {
            self.value = value;
            self.peak = peak;
            self.dirty = true;
        }
    }

    pub fn value(&self) -> f32 {
        self.value
    }
}

impl Leaf for Meter {
    fn accessibility(&self, node: &mut accesskit::Node) {
        node.set_role(accesskit::Role::Meter);
        node.set_numeric_value(self.value as f64);
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(1.0);
    }

    fn measure(&mut self, _known: SizeHint, _available: SizeHint) -> Size {
        self.intrinsic
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let s = cx.size();
        cx.fill_rect(0.0, 0.0, s.width, s.height, self.track_color);
        if self.value > 0.0 {
            if self.vertical {
                let fh = s.height * self.value;
                cx.fill_rect(0.0, s.height - fh, s.width, fh, self.fill_color);
            } else {
                cx.fill_rect(0.0, 0.0, s.width * self.value, s.height, self.fill_color);
            }
        }
        if let Some(p) = self.peak {
            let t = self.peak_thickness;
            if self.vertical {
                let y = ((1.0 - p) * s.height).min(s.height - t);
                cx.fill_rect(0.0, y, s.width, t, self.peak_color);
            } else {
                let x = (p * s.width - t).max(0.0);
                cx.fill_rect(x, 0.0, t, s.height, self.peak_color);
            }
        }
        self.dirty = false;
    }

    fn paint_dirty(&self) -> bool {
        self.dirty
    }
}

const KNOB_START: f32 = 135.0 * std::f32::consts::PI / 180.0;
const KNOB_SWEEP: f32 = 270.0 * std::f32::consts::PI / 180.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnobValue(pub f32);

pub struct Knob {
    value: f32,
    pub track_color: ColorF,
    pub value_color: ColorF,
    pub needle_color: ColorF,
    pub arc_width: f32,
    pub step: f32,
    pub page_step: f32,
    pub travel: f32,
    grab: Option<(f32, f32)>,
    intrinsic: Size,
    dirty: bool,
}

impl Knob {
    pub fn new(intrinsic: Size) -> Self {
        Self {
            value: 0.0,
            track_color: ColorF {
                r: 0.20,
                g: 0.20,
                b: 0.24,
                a: 1.0,
            },
            value_color: ColorF {
                r: 0.40,
                g: 0.60,
                b: 0.95,
                a: 1.0,
            },
            needle_color: ColorF {
                r: 0.90,
                g: 0.90,
                b: 0.92,
                a: 1.0,
            },
            arc_width: 3.0,
            step: 0.01,
            page_step: 0.1,
            travel: 160.0,
            grab: None,
            intrinsic,
            dirty: true,
        }
    }

    pub fn set_value(&mut self, value: f32) {
        let value = value.clamp(0.0, 1.0);
        if value != self.value {
            self.value = value;
            self.dirty = true;
        }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    fn turned_to(&mut self, value: f32) -> LeafAction {
        self.set_value(value);
        LeafAction::new(KnobValue(self.value))
    }

    fn drag(&mut self, y: f32, event: &LeafEvent) -> Option<LeafAction> {
        if event.phase == LeafPhase::Begin {
            self.grab = Some((y, self.value));
            event.request_capture();
            return None;
        }
        let (from, value) = self.grab?;
        if event.phase != LeafPhase::Update {
            self.grab = None;
        }
        let turned = match event.phase {
            LeafPhase::Cancel(_) => value,
            _ => value + (from - y) / self.travel.max(1.0),
        };
        Some(self.turned_to(turned))
    }

    fn turned_by_key(&self, key: &LeafKey) -> Option<f32> {
        Some(match key {
            LeafKey::Right | LeafKey::Up => self.value + self.step,
            LeafKey::Left | LeafKey::Down => self.value - self.step,
            LeafKey::PageUp => self.value + self.page_step,
            LeafKey::PageDown => self.value - self.page_step,
            LeafKey::Home => 0.0,
            LeafKey::End => 1.0,
            _ => return None,
        })
    }
}

impl Leaf for Knob {
    fn event(&mut self, event: &LeafEvent) -> Option<LeafAction> {
        use accesskit::{Action, ActionData};
        let turned = match &event.input {
            LeafInput::Pointer {
                local,
                button: LeafButton::Primary,
                ..
            } => return self.drag(local.1, event),
            LeafInput::Key { key, .. } => self.turned_by_key(key)?,
            LeafInput::Semantic { action, data } => match (action, data) {
                (Action::Increment, _) => self.value + self.step,
                (Action::Decrement, _) => self.value - self.step,
                (Action::SetValue, Some(ActionData::NumericValue(value))) => *value as f32,
                _ => return None,
            },
            _ => return None,
        };
        Some(self.turned_to(turned))
    }

    fn accessibility(&self, node: &mut accesskit::Node) {
        node.set_role(accesskit::Role::Slider);
        node.set_numeric_value(self.value as f64);
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(1.0);
        node.set_numeric_value_step(f64::from(self.step));
        node.set_numeric_value_jump(f64::from(self.page_step));
        node.add_action(accesskit::Action::SetValue);
        node.add_action(accesskit::Action::Increment);
        node.add_action(accesskit::Action::Decrement);
    }

    fn measure(&mut self, _known: SizeHint, _available: SizeHint) -> Size {
        self.intrinsic
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let s = cx.size();
        let (cx0, cy0) = (s.width * 0.5, s.height * 0.5);
        let r = (s.width.min(s.height) * 0.5 - self.arc_width).max(1.0);
        cx.stroke_path(
            Path::new()
                .arc(cx0, cy0, r, KNOB_START, KNOB_START + KNOB_SWEEP)
                .build(),
            round_stroke(self.track_color, self.arc_width),
        );
        let a = KNOB_START + KNOB_SWEEP * self.value;
        if self.value > 0.0 {
            cx.stroke_path(
                Path::new().arc(cx0, cy0, r, KNOB_START, a).build(),
                round_stroke(self.value_color, self.arc_width),
            );
        }
        cx.stroke_path(
            Path::polyline(&[
                (cx0 + 0.3 * r * a.cos(), cy0 + 0.3 * r * a.sin()),
                (cx0 + r * a.cos(), cy0 + r * a.sin()),
            ]),
            round_stroke(self.needle_color, self.arc_width * 0.66),
        );
        self.dirty = false;
    }

    fn paint_dirty(&self) -> bool {
        self.dirty
    }
}

#[cfg(test)]
#[path = "glyphs/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "glyphs/link_mark_tests.rs"]
mod link_mark_tests;

#[path = "glyphs/graph_paint.rs"]
mod graph_paint;
