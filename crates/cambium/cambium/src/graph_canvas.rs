use sceno::Vec2;
use sprigging::{
    ColorF, GraphAtlasCompoundPath, GraphAtlasPolygon, GraphCanvas, GraphGlyphNode,
    GraphGlyphRelation, GraphViewport, RelationLine, Size,
};

use crate::GraphCanvasAtlas;
#[cfg(test)]
use crate::GraphCanvasAtlasField;
use crate::component::{ComponentView, component};
use crate::{
    FocusEvent, FocusPhase, GenetCtx, GenetElement, HoverEvent, HoverPhase, OptionalAction,
    PointerClick, PointerEvent, PointerPhase, View, WheelEvent, custom_leaf, el, focusable,
    on_click, on_focus, on_hover, on_pointer, on_wheel, request_focus,
};

pub const GRAPH_CANVAS_SWATCH_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/graph_canvas.css"));

#[derive(Clone, Debug, PartialEq)]
pub struct GraphCanvasNode<Id, Kind> {
    pub id: Id,
    pub kind: Kind,
    pub position: (f32, f32),
    pub label: String,
    pub key: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphCanvasNodeDrag<Id> {
    pub id: Id,
    pub phase: PointerPhase,
    pub position: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphCanvasNodeRegion {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphCanvasNodeFootprint<Id> {
    pub id: Id,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphCanvasEdge<Id> {
    pub from: Id,
    pub to: Id,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphCanvasRelation<Id> {
    pub id: String,
    pub link_key: Option<sceno::LinkKey>,
    pub marks: sceno::LinkMarks,
    pub strength: f32,
    pub from: Id,
    pub to: Id,
    pub kind: String,
    pub label: String,
    pub route: Vec<(f32, f32)>,
    pub visible: bool,
    pub emphasized: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphCanvasSubgraph<Id, Kind> {
    pub nodes: Vec<GraphCanvasNode<Id, Kind>>,
    pub edges: Vec<GraphCanvasEdge<Id>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphCanvasSwatch<Id, Kind> {
    pub leaf_key: u64,
    pub graph: GraphCanvasSubgraph<Id, Kind>,
    pub relations: Vec<GraphCanvasRelation<Id>>,
    pub relation_lines: Vec<(String, RelationLine)>,
    pub node_footprints: Vec<GraphCanvasNodeFootprint<Id>>,
    pub node_attrs: Vec<(Id, String, String)>,
    pub focus_request: Option<Id>,
    pub visible_labels: Vec<(Id, String)>,
    pub label_placements: Vec<(Id, GraphLabelPlacement)>,
    pub atlas: Option<GraphCanvasAtlas<Id>>,
    pub selected: Option<Id>,
    pub focus: Option<Id>,
    pub hovered: Option<Id>,
    pub viewport: GraphViewport,
    pub width: u32,
    pub height: u32,
    pub node_radius: f32,
    pub edge_width: f32,
    pub hit_size: f32,
    pub label: String,
    pub show_expand: bool,
    pub show_labels: bool,
    pub cull_labels: bool,
    pub defer_drag_rebuild: bool,
}

const GRAPH_LABEL_WIDTH: f32 = 160.0;

const LABEL_CHAR_WIDTH: f32 = 5.6;

const GRAPH_LABEL_CHARS: usize = ((GRAPH_LABEL_WIDTH - 2.0) / 4.6) as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphLabelPlacement {
    Above,
    Below,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
struct LabelBox {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

#[derive(Clone, Copy, Debug)]
struct ResolvedGraphLabel {
    placement: GraphLabelPlacement,
    bounds: LabelBox,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GraphCanvasEvent<Id> {
    Activate(Id),
    Expand,
    Drag(GraphCanvasNodeDrag<Id>),
    RelationActivate(String),
    Pan { delta: (f32, f32) },
    /// Pointer in fractions of the inner leaf, before pan and zoom. Insets
    /// can put the pointer outside 0..1, so the anchor is not clamped.
    Zoom { factor: f32, anchor: (f32, f32) },
}

impl<Id> crate::Action for GraphCanvasEvent<Id> {}

#[derive(Clone, Debug)]
pub enum GraphCanvasInput<Id> {
    Event(GraphCanvasEvent<Id>),
    Wheel(WheelEvent),
}

impl<Id> crate::Action for GraphCanvasInput<Id> {}

#[derive(Clone, Debug, PartialEq)]
pub enum GraphAtlasEvent<Id> {
    Activate(Id),
    Drag(GraphCanvasNodeDrag<Id>),
    Hover(Option<Id>),
    Focus(Option<Id>),
}

impl<Id> crate::Action for GraphAtlasEvent<Id> {}

struct GraphCanvasLocal<Id> {
    pan_anchor: Option<(f32, f32)>,
    hovered: Option<Id>,
    focus: Option<Id>,
    hovered_relation: Option<String>,
}

struct AtlasCanvasLocal<Id> {
    captured: Option<Id>,
    down: Option<(f32, f32)>,
}

#[cfg(test)]
#[path = "graph_canvas/tests.rs"]
mod tests;

#[path = "graph_canvas/builder.rs"]
mod builder;

#[path = "graph_canvas/painting.rs"]
mod painting;

#[path = "graph_canvas/projection.rs"]
mod projection;

#[path = "graph_canvas/node_view.rs"]
mod node_view;

pub use node_view::graph_canvas_swatch_with_focus_and_drag_and_relations;

#[path = "graph_canvas/canvas_view.rs"]
mod canvas_view;

pub use canvas_view::{graph_atlas_swatch, graph_canvas, graph_canvas_with_wheel};

#[path = "graph_canvas/geometry.rs"]
mod geometry;

use geometry::{
    graph_position_at, graph_position_at_unclamped, label_text_width, rectangle_ray_exit,
    route_midpoint_segment,
};

pub(crate) use geometry::middle_cut;

#[path = "graph_canvas/label_layout.rs"]
mod label_layout;

#[path = "graph_canvas/swatch_view.rs"]
mod swatch_view;

pub use swatch_view::{
    graph_canvas_swatch, graph_canvas_swatch_with_drag,
    graph_canvas_swatch_with_drag_and_relations, graph_canvas_swatch_with_focus,
    graph_canvas_swatch_with_focus_and_drag,
};
