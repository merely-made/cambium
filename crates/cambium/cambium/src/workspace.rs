use layout_dom_api::{LayoutDom, LocalName, Namespace};
use workbench::{
    FloatSizeConstraints, FloatingTile, PresentationEvent, RelativeRect, Tile, TileEvent, TileId,
    WorkbenchPresentation, Workspace, WorkspaceEvent,
};

use crate::pod::GenetElement;
use crate::tabs::{TAB_PANEL_PART, tab_bar_with_panel, tab_part};
use crate::{
    FRISKET_TILE_ATTR, GenetCtx, PaneView, Slot, SlotKind, TabAccentColors, TabBar, TabBarNames,
    TabItem, TabMark, View, el, frisket_presented_with, frisket_with_marks, part, slot_kind,
    with_ids,
};

const ATTR_SLOT: &str = "data-slot";

const FLOAT_TAB_NAMES: TabBarNames = TabBarNames {
    bar: Some("frisket-tabbar"),
    tab: Some("frisket-tab"),
    selected: Some("active"),
    close: Some("frisket-close"),
    label: Some("frisket-label"),
    key_alias: Some("data-tabid"),
};

pub const WORKSPACE_CSS: &str = "\
    .workspace-floats { position: absolute; left: 0; top: 0; width: 100%; height: 100%; pointer-events: none; } \
    .workspace-float { overflow: hidden; pointer-events: auto; }";

#[path = "workspace_chrome.rs"]
mod chrome;
pub use chrome::{INSTRUMENT_CSS, WorkspacePaneStatus, workspace_pane_header};

pub struct WorkspaceModel<'a> {
    pub workspace: &'a Workspace,
    pub current: Option<TileId>,
    pub float_layer_visible: bool,
}

pub fn workspace_view<State, AppAction, Ev, Fill>(
    model: &WorkspaceModel<'_>,
    on_event: Ev,
    fill: Fill,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, WorkspaceEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    workspace_view_with_marks(model, &|_| None, on_event, fill)
}

pub fn workspace_view_with_marks<State, AppAction, Ev, Fill>(
    model: &WorkspaceModel<'_>,
    marks: &dyn Fn(TileId) -> Option<TabMark>,
    on_event: Ev,
    fill: Fill,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, WorkspaceEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    let tile_event = on_event.clone();
    let frame = frisket_with_marks(
        model.workspace.tiled(),
        model.current,
        marks,
        move |state: &mut State, event: TileEvent| tile_event(state, WorkspaceEvent::Tile(event)),
        fill.clone(),
    );
    let floats: Vec<PaneView<State, AppAction>> = model
        .workspace
        .visible_floating(model.float_layer_visible)
        .into_iter()
        .map(|float| render_float(float, model.current, marks, &on_event, &fill))
        .collect();
    let layer = el::<_, State, AppAction>("div", floats).attr("class", "workspace-floats");
    el::<_, State, AppAction>("div", (frame, layer))
        .attr("class", "workspace")
        .attr("style", "position: relative; width: 100%; height: 100%;")
}

pub fn workspace_view_presented_with_marks<State, AppAction, Ev, Change, Fill>(
    model: &WorkspaceModel<'_>,
    marks: &dyn Fn(TileId) -> Option<TabMark>,
    presentation: &WorkbenchPresentation,
    on_event: Ev,
    on_presentation_event: Change,
    fill: Fill,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, WorkspaceEvent) + Clone + 'static,
    Change: Fn(&mut State, PresentationEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    let tile_event = on_event.clone();
    let frame = frisket_presented_with(
        model.workspace.tiled(),
        model.current,
        marks,
        presentation,
        move |state: &mut State, event| tile_event(state, WorkspaceEvent::Tile(event)),
        on_presentation_event,
        fill.clone(),
    );
    let floats: Vec<PaneView<State, AppAction>> = model
        .workspace
        .visible_floating(model.float_layer_visible)
        .into_iter()
        .map(|float| render_float(float, model.current, marks, &on_event, &fill))
        .collect();
    let layer = el::<_, State, AppAction>("div", floats).attr("class", "workspace-floats");
    el::<_, State, AppAction>("div", (frame, layer))
        .attr("class", "workspace")
        .attr("style", "position:relative;width:100%;height:100%;")
}

fn render_float<State, AppAction, Ev, Fill>(
    float: &FloatingTile,
    current: Option<TileId>,
    marks: &dyn Fn(TileId) -> Option<TabMark>,
    on_event: &Ev,
    fill: &Fill,
) -> PaneView<State, AppAction>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, WorkspaceEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    let tile = &float.tile;
    let id = tile.id;
    let mut item = TabItem::new(tile.title.clone()).with_key(id.0.to_string());
    if let Some(accent) = tile.accent {
        item = item.with_accent(TabAccentColors::new(accent.background, accent.foreground));
    }
    if let Some(mark) = marks(id) {
        item = item.with_mark(mark);
    }
    let items = [item];
    let activate = on_event.clone();
    let close = on_event.clone();
    let bar = tab_bar_with_panel(
        TabBar::new(&items, 0)
            .with_names(FLOAT_TAB_NAMES)
            .with_current(current == Some(id)),
        true,
        move |state: &mut State, _index: usize| {
            activate(state, WorkspaceEvent::Tile(TileEvent::Activated(id)))
        },
        Some(move |state: &mut State, _index: usize| {
            close(state, WorkspaceEvent::Tile(TileEvent::Closed(id)))
        }),
    );

    let slot = fill(tile);
    let kind = match slot {
        Slot::View(_) => SlotKind::View,
        Slot::Surface => SlotKind::Surface,
        Slot::Hole => SlotKind::Hole,
    };
    let child: Option<PaneView<State, AppAction>> = match slot {
        Slot::View(view) => Some(view),
        Slot::Surface | Slot::Hole => None,
    };
    let content = el::<_, State, AppAction>("div", child)
        .attr("class", "frisket-content")
        .attr(FRISKET_TILE_ATTR, id.0.to_string())
        .attr(ATTR_SLOT, slot_attr(kind))
        .attr("id", part(TAB_PANEL_PART))
        .attr("role", "tabpanel")
        .attr("aria-labelledby", part(tab_part(0)));

    Box::new(with_ids(
        el::<_, State, AppAction>("div", (bar, content))
            .attr("class", "workspace-float")
            .attr("style", float_style(float))
            .attr(FRISKET_TILE_ATTR, id.0.to_string())
            .attr("role", "group")
            .attr("aria-label", tile.title.clone()),
    ))
}

fn slot_attr(kind: SlotKind) -> &'static str {
    match kind {
        SlotKind::View => "view",
        SlotKind::Surface => "surface",
        SlotKind::Hole => "hole",
    }
}

fn float_style(float: &FloatingTile) -> String {
    let RelativeRect {
        x,
        y,
        width,
        height,
    } = float.rect;
    let FloatSizeConstraints {
        min_width,
        min_height,
        max_width,
        max_height,
    } = float.constraints;
    let mut style = format!(
        "position: absolute; left: {}%; top: {}%; width: {}%; height: {}%; \
         min-width: {}px; min-height: {}px; ",
        pct(x),
        pct(y),
        pct(width),
        pct(height),
        px(min_width),
        px(min_height),
    );
    if let Some(max) = max_width {
        style.push_str(&format!("max-width: {}px; ", px(max)));
    }
    if let Some(max) = max_height {
        style.push_str(&format!("max-height: {}px; ", px(max)));
    }
    style.push_str(&format!(
        "z-index: {}; display: flex; flex-direction: column;",
        float.z
    ));
    style
}

fn pct(fraction: f32) -> String {
    trim(finite(fraction) * 100.0)
}

fn px(length: f32) -> String {
    trim(finite(length))
}

fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn trim(value: f32) -> String {
    let text = format!("{value:.4}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn attr<D: LayoutDom>(dom: &D, node: D::NodeId, name: &str) -> Option<String> {
    dom.attribute(node, &Namespace::default(), &LocalName::from(name))
        .map(|value| value.to_string())
}

pub fn composited_slots<D: LayoutDom>(
    dom: &D,
    root: D::NodeId,
) -> Vec<(TileId, SlotKind, D::NodeId)> {
    let mut out = Vec::new();
    collect_slots(dom, root, &mut out);
    out
}

fn collect_slots<D: LayoutDom>(
    dom: &D,
    node: D::NodeId,
    out: &mut Vec<(TileId, SlotKind, D::NodeId)>,
) {
    if attr(dom, node, ATTR_SLOT).is_some() {
        if let Some(kind) = slot_kind(dom, node)
            && matches!(kind, SlotKind::Surface | SlotKind::Hole)
            && let Some(id) = attr(dom, node, FRISKET_TILE_ATTR).and_then(|v| v.parse::<u64>().ok())
        {
            out.push((TileId(id), kind, node));
        }
    }
    for child in dom.dom_children(node) {
        collect_slots(dom, child, out);
    }
}

#[cfg(test)]
#[path = "workspace/tests.rs"]
mod tests;
