use super::*;
use crate::tabs::{TAB_PANEL_PART, tab_bar_with_panel, tab_part};

pub(crate) struct TabDecor<'a> {
    pub(crate) marks: &'a dyn Fn(TileId) -> Option<TabMark>,
    pub(crate) faces: &'a dyn Fn(TileId) -> Option<String>,
}

pub(super) fn render_node<State, AppAction, Ev, Fill>(
    node: &TileTree,
    path: &[usize],
    current: Option<TileId>,
    tabs: &TabDecor<'_>,
    policy: crate::TabStripPolicy,
    on_event: &Ev,
    fill: &Fill,
) -> PaneView<State, AppAction>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    match node {
        TileTree::Split { axis, children } => {
            let dir = match axis {
                SplitAxis::Row => "row",
                SplitAxis::Column => "column",
            };
            let path_attr = encode_pane_path(path);
            let mut items: Vec<PaneView<State, AppAction>> = Vec::new();
            for (index, branch) in children.iter().enumerate() {
                let mut child_path = path.to_vec();
                child_path.push(index);
                let inner = render_node(
                    &branch.tree,
                    &child_path,
                    current,
                    tabs,
                    policy,
                    on_event,
                    fill,
                );
                items.push(Box::new(
                    el::<_, State, AppAction>("div", inner)
                        .attr("class", "frisket-branch")
                        .attr(
                            "style",
                            format!(
                                "flex-grow: {frac}; flex-shrink: {frac}; flex-basis: 0px; min-width: 0; min-height: 0;",
                                frac = branch.fraction
                            ),
                        ),
                ));
                if index + 1 < children.len() {
                    items.push(Box::new(
                        el::<_, State, AppAction>("div", ())
                            .attr("class", "frisket-divider")
                            .attr("role", "separator")
                            .attr(
                                "aria-orientation",
                                match axis {
                                    SplitAxis::Row => "vertical",
                                    SplitAxis::Column => "horizontal",
                                },
                            )
                            .attr(ATTR_DIVIDER, path_attr.clone())
                            .attr(ATTR_DINDEX, index.to_string()),
                    ));
                }
            }
            Box::new(
                el::<_, State, AppAction>("div", items)
                    .attr("class", "frisket-split")
                    .attr("style", format!("display: flex; flex-direction: {dir};")),
            )
        },
        TileTree::Stack(stack) => {
            render_stack_with_tab_policy(stack, path, current, tabs, policy, on_event, fill)
        },
    }
}

pub(in super::super) fn render_stack<State, AppAction, Ev, Fill>(
    stack: &TabStack,
    path: &[usize],
    current: Option<TileId>,
    tabs: &TabDecor<'_>,
    on_event: &Ev,
    fill: &Fill,
) -> PaneView<State, AppAction>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    render_stack_with_tab_policy(
        stack,
        path,
        current,
        tabs,
        crate::TabStripPolicy::Always,
        on_event,
        fill,
    )
}

pub(super) fn render_stack_with_tab_policy<State, AppAction, Ev, Fill>(
    stack: &TabStack,
    path: &[usize],
    current: Option<TileId>,
    tabs: &TabDecor<'_>,
    policy: crate::TabStripPolicy,
    on_event: &Ev,
    fill: &Fill,
) -> PaneView<State, AppAction>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
    Fill: Fn(&Tile) -> Slot<State, AppAction> + Clone + 'static,
{
    let items: Vec<TabItem> = stack
        .tabs
        .iter()
        .map(|tile| {
            let mut item = TabItem::new(tile.title.clone()).with_key(tile.id.0.to_string());
            if let Some(accent) = tile.accent {
                item = item.with_accent(TabAccentColors::new(accent.background, accent.foreground));
            }
            if let Some(mark) = (tabs.marks)(tile.id) {
                item = item.with_mark(mark);
            }
            if let Some(face) = (tabs.faces)(tile.id) {
                item = item.with_face(face);
            }
            item
        })
        .collect();
    let ids: Vec<TileId> = stack.tabs.iter().map(|tile| tile.id).collect();
    let close_ids = ids.clone();
    let activate_event = on_event.clone();
    let close_event = on_event.clone();
    let bar_attrs = [(ATTR_STACK, encode_pane_path(path))];
    let is_current = current.is_some_and(|id| stack.tabs.iter().any(|tile| tile.id == id));
    let tabs_shown = policy.visible(stack.tabs.len());
    let bar = tabs_shown.then(|| {
        tab_bar_with_panel(
            TabBar::new(&items, stack.active)
                .with_names(FRISKET_TAB_NAMES)
                .with_current(is_current)
                .with_attrs(&bar_attrs),
            true,
            move |state: &mut State, index: usize| {
                if let Some(id) = ids.get(index) {
                    activate_event(state, TileEvent::Activated(*id));
                }
            },
            Some(move |state: &mut State, index: usize| {
                if let Some(id) = close_ids.get(index) {
                    close_event(state, TileEvent::Closed(*id));
                }
            }),
        )
    });

    let active_tile = stack.tabs.get(stack.active);
    let kind = match active_tile.map(fill) {
        Some(Slot::View(_)) => SlotKind::View,
        Some(Slot::Surface) => SlotKind::Surface,
        Some(Slot::Hole) | None => SlotKind::Hole,
    };
    let children: PortableKeyed<TileId, SlotChild<State, AppAction, Fill>> = match active_tile {
        Some(tile) if kind == SlotKind::View => {
            PortableKeyed::new(vec![(tile.id, SlotChild::new(tile.clone(), fill.clone()))])
        },
        _ => PortableKeyed::new(Vec::new()),
    };
    let mut content = el::<_, State, AppAction>("div", children)
        .attr("class", "frisket-content")
        .attr(ATTR_SLOT, kind.attr_value());
    if let Some(tile) = active_tile {
        content = content.attr(FRISKET_TILE_ATTR, tile.id.0.to_string());
        if tabs_shown {
            content = content
                .attr("id", part(TAB_PANEL_PART))
                .attr("role", "tabpanel")
                .attr("aria-labelledby", part(tab_part(stack.active)));
        }
    }

    Box::new(with_ids(
        el::<_, State, AppAction>("div", (bar, content))
            .attr("class", "frisket-stack")
            .attr("data-tabs-visible", tabs_shown.to_string())
            .attr("style", "display: flex; flex-direction: column;"),
    ))
}
