use std::marker::PhantomData;

use layout_dom_api::{LayoutDom, LocalName, Namespace};
use meristem::{MessageCtx, MessageResult, Mut, ViewMarker};
use workbench::{SplitAxis, TabStack, Tile, TileEvent, TileId, TilePath, TileTree};

use crate::pod::GenetElement;
use crate::{
    AnyView, El, GenetCtx, PortableKeyed, TabAccentColors, TabBar, TabBarNames, TabItem, TabMark,
    View, el, part, with_ids,
};

pub type PaneView<State, AppAction> = Box<dyn AnyView<State, AppAction, GenetCtx, GenetElement>>;

const ATTR_DIVIDER: &str = "data-divider";
const ATTR_DINDEX: &str = "data-dindex";
const ATTR_TABKEY: &str = "data-tabkey";
const ATTR_TABID: &str = "data-tabid";
const ATTR_STACK: &str = "data-stack";
const ATTR_SLOT: &str = "data-slot";

const FRISKET_TAB_NAMES: TabBarNames = TabBarNames {
    bar: Some("frisket-tabbar"),
    tab: Some("frisket-tab"),
    selected: Some("active"),
    close: Some("frisket-close"),
    label: Some("frisket-label"),
    key_alias: Some(ATTR_TABID),
};
pub const FRISKET_TILE_ATTR: &str = "data-tile";

pub const FRISKET_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/frisket.css"));

pub fn encode_pane_path(path: &[usize]) -> String {
    path.iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(".")
}

pub fn decode_pane_path(s: &str) -> TilePath {
    if s.is_empty() {
        TilePath(Vec::new())
    } else {
        TilePath(s.split('.').filter_map(|p| p.parse().ok()).collect())
    }
}

pub enum Slot<State, AppAction> {
    View(PaneView<State, AppAction>),
    Surface,
    Hole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    View,
    Surface,
    Hole,
}

impl SlotKind {
    fn attr_value(self) -> &'static str {
        match self {
            SlotKind::View => "view",
            SlotKind::Surface => "surface",
            SlotKind::Hole => "hole",
        }
    }

    fn from_attr(value: &str) -> Option<Self> {
        match value {
            "view" => Some(SlotKind::View),
            "surface" => Some(SlotKind::Surface),
            "hole" => Some(SlotKind::Hole),
            _ => None,
        }
    }
}

struct SlotChild<State, AppAction, Fill> {
    tile: Tile,
    fill: Fill,
    marker: PhantomData<fn() -> (State, AppAction)>,
}

impl<State, AppAction, Fill> SlotChild<State, AppAction, Fill>
where
    State: 'static,
    AppAction: 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction>,
{
    fn new(tile: Tile, fill: Fill) -> Self {
        Self {
            tile,
            fill,
            marker: PhantomData,
        }
    }

    fn inner(&self) -> PaneView<State, AppAction> {
        match (self.fill)(&self.tile) {
            Slot::View(view) => view,
            Slot::Surface | Slot::Hole => Box::new(el::<_, State, AppAction>("div", ())),
        }
    }
}

impl<State, AppAction, Fill: Clone> Clone for SlotChild<State, AppAction, Fill> {
    fn clone(&self) -> Self {
        Self {
            tile: self.tile.clone(),
            fill: self.fill.clone(),
            marker: PhantomData,
        }
    }
}

impl<State, AppAction, Fill> ViewMarker for SlotChild<State, AppAction, Fill> {}

impl<State, AppAction, Fill> View<State, AppAction, GenetCtx> for SlotChild<State, AppAction, Fill>
where
    State: 'static,
    AppAction: 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + 'static,
{
    type Element = GenetElement;
    type ViewState = <PaneView<State, AppAction> as View<State, AppAction, GenetCtx>>::ViewState;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        self.inner().build(ctx, app_state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        self.inner()
            .rebuild(&prev.inner(), view_state, ctx, element, app_state);
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.inner().teardown(view_state, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<AppAction> {
        self.inner()
            .message(view_state, message, element, app_state)
    }
}

pub fn frisket<State, AppAction, Ev>(
    tree: &TileTree,
    on_event: Ev,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
{
    frisket_with(tree, on_event, |_: &Tile| Slot::Hole)
}

pub fn frisket_with<State, AppAction, Ev, Fill>(
    tree: &TileTree,
    on_event: Ev,
    fill: Fill,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    frisket_with_current(tree, None, on_event, fill)
}

pub fn frisket_with_current<State, AppAction, Ev, Fill>(
    tree: &TileTree,
    current: Option<TileId>,
    on_event: Ev,
    fill: Fill,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    frisket_with_marks(tree, current, &|_| None, on_event, fill)
}

pub fn frisket_with_marks<State, AppAction, Ev, Fill>(
    tree: &TileTree,
    current: Option<TileId>,
    marks: &dyn Fn(TileId) -> Option<TabMark>,
    on_event: Ev,
    fill: Fill,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    frisket_with_tab_policy(
        tree,
        current,
        marks,
        crate::TabStripPolicy::Always,
        on_event,
        fill,
    )
}

pub fn frisket_with_tab_policy<State, AppAction, Ev, Fill>(
    tree: &TileTree,
    current: Option<TileId>,
    marks: &dyn Fn(TileId) -> Option<TabMark>,
    policy: crate::TabStripPolicy,
    on_event: Ev,
    fill: Fill,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    frisket_with_faces(tree, current, marks, &|_| None, policy, on_event, fill)
}

pub fn frisket_with_faces<State, AppAction, Ev, Fill>(
    tree: &TileTree,
    current: Option<TileId>,
    marks: &dyn Fn(TileId) -> Option<TabMark>,
    faces: &dyn Fn(TileId) -> Option<String>,
    policy: crate::TabStripPolicy,
    on_event: Ev,
    fill: Fill,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    let tabs = rendering::TabDecor { marks, faces };
    el::<_, State, AppAction>(
        "div",
        render_node(tree, &[], current, &tabs, policy, &on_event, &fill),
    )
    .attr("class", "frisket-body")
    .attr(
        "style",
        "display: flex; width: 100%; height: 100%; min-height: 0;",
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DividerTarget {
    pub path: TilePath,
    pub index: usize,
}

fn attr<D: LayoutDom>(dom: &D, node: D::NodeId, name: &str) -> Option<String> {
    dom.attribute(node, &Namespace::default(), &LocalName::from(name))
        .map(|value| value.to_string())
}

fn has_class<D: LayoutDom>(dom: &D, node: D::NodeId, class: &str) -> bool {
    attr(dom, node, "class")
        .is_some_and(|value| value.split_whitespace().any(|token| token == class))
}

pub fn divider_target<D: LayoutDom>(dom: &D, hit: D::NodeId) -> Option<DividerTarget> {
    let mut node = hit;
    loop {
        if let Some(path) = attr(dom, node, ATTR_DIVIDER) {
            return Some(DividerTarget {
                path: decode_pane_path(&path),
                index: attr(dom, node, ATTR_DINDEX)?.parse().ok()?,
            });
        }
        node = dom.parent(node)?;
    }
}

pub fn tab_target<D: LayoutDom>(dom: &D, hit: D::NodeId) -> Option<TileId> {
    if has_class(dom, hit, "tab-close") {
        return None;
    }
    let mut node = hit;
    loop {
        if let Some(id) = attr(dom, node, ATTR_TABKEY).and_then(|s| s.parse::<u64>().ok()) {
            return Some(TileId(id));
        }
        node = dom.parent(node)?;
    }
}

pub fn close_target<D: LayoutDom>(dom: &D, hit: D::NodeId) -> Option<TileId> {
    if !has_class(dom, hit, "tab-close") {
        return None;
    }
    let mut node = dom.parent(hit)?;
    loop {
        if let Some(id) = attr(dom, node, ATTR_TABKEY).and_then(|s| s.parse::<u64>().ok()) {
            return Some(TileId(id));
        }
        node = dom.parent(node)?;
    }
}

pub fn content_target<D: LayoutDom>(dom: &D, hit: D::NodeId) -> Option<TileId> {
    let mut node = hit;
    loop {
        if let Some(id) = attr(dom, node, FRISKET_TILE_ATTR).and_then(|s| s.parse::<u64>().ok()) {
            return Some(TileId(id));
        }
        node = dom.parent(node)?;
    }
}

pub fn slot_kind<D: LayoutDom>(dom: &D, hit: D::NodeId) -> Option<SlotKind> {
    let mut node = hit;
    loop {
        if let Some(value) = attr(dom, node, ATTR_SLOT) {
            return SlotKind::from_attr(&value);
        }
        node = dom.parent(node)?;
    }
}

pub fn stack_target<D: LayoutDom>(dom: &D, hit: D::NodeId) -> Option<TilePath> {
    let mut node = hit;
    loop {
        if let Some(path) = attr(dom, node, ATTR_STACK) {
            return Some(decode_pane_path(&path));
        }
        node = dom.parent(node)?;
    }
}

pub fn tab_drop_index<D: LayoutDom>(
    dom: &D,
    hit: D::NodeId,
    x: f32,
    rect_of: impl Fn(D::NodeId) -> Option<(f32, f32, f32, f32)>,
) -> Option<(TilePath, usize)> {
    let mut node = hit;
    let bar = loop {
        if attr(dom, node, ATTR_STACK).is_some() {
            break node;
        }
        node = dom.parent(node)?;
    };
    let path = decode_pane_path(&attr(dom, bar, ATTR_STACK)?);
    let mut before = 0usize;
    let mut stack = vec![bar];
    while let Some(current) = stack.pop() {
        if attr(dom, current, ATTR_TABKEY).is_some() {
            if let Some((rx, _, rw, _)) = rect_of(current) {
                if rx + rw / 2.0 < x {
                    before += 1;
                }
            }
        }
        for child in dom.dom_children(current) {
            stack.push(child);
        }
    }
    Some((path, before))
}

#[cfg(test)]
#[path = "frisket/tests.rs"]
mod tests;

#[path = "frisket/dividers.rs"]
mod dividers;
#[path = "frisket/rendering.rs"]
mod rendering;

use rendering::render_node;

pub(super) use dividers::{Room, split_of};
pub(super) use rendering::{TabDecor, render_stack};
