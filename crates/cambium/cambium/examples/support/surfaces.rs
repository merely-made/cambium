//! The catalog's sections with overlays, the data grid, states and painted leaves.
use super::*;

pub(super) fn overlays(state: &CatalogState) -> CatalogView {
    let picker = map_action(
        lens(
            |command_state: &mut CommandState| command_picker(command_state, &command_items()),
            |state: &mut CatalogState| &mut state.picker_commands,
        ),
        |state: &mut CatalogState, event: CommandEvent| {
            state.last_picker = command_result(event);
        },
    );
    let context_menu = map_action(
        lens(
            |command_state: &mut CommandState| {
                command_menu(command_state, &command_items(), 12.0, 420.0)
            },
            |state: &mut CatalogState| &mut state.menu_commands,
        ),
        |state: &mut CatalogState, event: CommandEvent| {
            state.last_menu = command_result(event);
        },
    );
    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "Actions and overlays")
                    .attr("class", "catalog-label"),
                el("div", picker).attr("class", "catalog-row"),
                context_menu,
                button("Open detail surface", |state: &mut CatalogState, _| {
                    state.overlay_open = true;
                    state.overlay_last_dismiss = None;
                })
                .attr("id", "catalog-overlay-open")
                .attr("class", "catalog-button"),
                state.overlay_open.then(|| {
                    overlay_surface(
                        &OverlaySurface::new(
                            (260.0, 34.0, 120.0, 32.0),
                            (220.0, 104.0),
                            (0.0, 0.0, 640.0, 280.0),
                        )
                        .with_placement(Placement::Below)
                        .with_role(OverlayRole::Dialog)
                        .with_label("Catalog detail"),
                        el(
                            "div",
                            (
                                el::<_, CatalogState, ()>("strong", "Anchored detail"),
                                button("Use detail", |state: &mut CatalogState, _| {
                                    state.overlay_inside_presses += 1;
                                })
                                .attr("id", "catalog-overlay-inside")
                                .attr("class", "catalog-button"),
                            ),
                        )
                        .attr("class", "catalog-overlay-content"),
                        |state: &mut CatalogState, reason| {
                            state.overlay_open = false;
                            state.overlay_last_dismiss = Some(reason);
                        },
                    )
                }),
                detail_popover(
                    state.detail_popover,
                    &OverlaySurface::new(
                        (404.0, 246.0, 128.0, 32.0),
                        (208.0, 96.0),
                        (0.0, 0.0, 640.0, 280.0),
                    )
                    .with_placement(Placement::Below)
                    .with_label("Marker detail"),
                    "Marker details",
                    el::<_, CatalogState, ()>(
                        "span",
                        "A short preview. Activate to pin the interactive detail.",
                    ),
                    (
                        el::<_, CatalogState, ()>("strong", "Pinned marker detail"),
                        button("Use marker", |state: &mut CatalogState, _| {
                            state.detail_uses += 1;
                        })
                        .attr("id", "catalog-detail-use")
                        .attr("class", "catalog-button"),
                    ),
                    |state: &mut CatalogState, event| state.detail_popover.apply(event),
                ),
            ),
        )
        .attr("id", "navigation-section")
        .attr("class", "catalog-section catalog-overlay-stage"),
    )
}

pub(super) fn data(state: &CatalogState) -> CatalogView {
    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "Virtualized data grid")
                    .attr("class", "catalog-label"),
                grid(state),
            ),
        )
        .attr("id", "data-section")
        .attr("class", "catalog-section"),
    )
}

pub(super) fn states() -> CatalogView {
    let overflow_rows: Vec<_> = (1..=8)
        .map(|index| {
            el::<_, CatalogState, ()>(
                "li",
                format!("Overflow row {index}: a deliberately long record label for clipping"),
            )
        })
        .collect();
    let dense_tokens: Vec<_> = ["Notes", "People", "Places", "Tags", "Sessions", "Archive"]
        .into_iter()
        .map(|label| el::<_, CatalogState, ()>("span", label).attr("class", "catalog-dense-token"))
        .collect();
    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "State specimens").attr("class", "catalog-label"),
                el("div", "Unavailable while the graph is read-only")
                    .attr("class", "catalog-state catalog-state-disabled")
                    .attr("data-state", "disabled")
                    .attr("aria-disabled", "true"),
                el("div", "No related records")
                    .attr("class", "catalog-state catalog-state-empty")
                    .attr("data-state", "empty")
                    .attr("role", "status"),
                el("div", "The remote record could not be loaded")
                    .attr("class", "catalog-state catalog-state-error")
                    .attr("data-state", "error")
                    .attr("role", "alert"),
                el("ul", overflow_rows)
                    .attr("class", "catalog-state catalog-state-overflow")
                    .attr("data-state", "overflow"),
                el("div", dense_tokens)
                    .attr("class", "catalog-state catalog-state-dense")
                    .attr("data-state", "dense"),
                button(
                    "Open the related record with a label long enough to wrap across narrow cards",
                    |_: &mut CatalogState, _| {},
                )
                .attr("class", "catalog-state catalog-state-long-label")
                .attr("data-state", "long-label"),
            ),
        )
        .attr("id", "states-section")
        .attr("class", "catalog-section catalog-state-grid"),
    )
}

pub(super) fn leaves(state: &CatalogState) -> CatalogView {
    let primary_graph = graph_swatch(
        state.graph_swatch_selected,
        state.graph_swatch_hovered,
        state.graph_swatch_focused,
    );
    let empty_graph = empty_graph_swatch();
    let single_graph = single_graph_swatch();
    let crowded_graph = crowded_graph_swatch();

    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "Sprigging leaves").attr("class", "catalog-label"),
                el(
                    "div",
                    custom_leaf::<CatalogState, ()>(SWATCH_KEY, 32, 32)
                        .attr("aria-label", "Color swatch"),
                )
                .attr("class", "catalog-leaf-card"),
                button_with(
                    custom_leaf::<CatalogState, ()>(GRAPH_KEY, 48, 32),
                    |state: &mut CatalogState, _: PointerClick| state.graph_presses += 1,
                )
                .attr("id", "catalog-graph-button")
                .attr("class", "catalog-leaf-card")
                .attr("aria-label", "Open graph"),
                el(
                    "div",
                    graph_canvas_swatch_with_focus(
                        &primary_graph,
                        |state: &mut CatalogState, id| state.graph_swatch_selected = id,
                        |state: &mut CatalogState, id| state.graph_swatch_hovered = id,
                        |state: &mut CatalogState, id| state.graph_swatch_focused = id,
                        |state: &mut CatalogState| state.graph_swatch_expanded = true,
                    ),
                )
                .attr("id", "catalog-graph-swatch")
                .attr("class", "catalog-graph-swatch-card"),
                el(
                    "div",
                    graph_canvas_swatch(
                        &empty_graph,
                        |_: &mut CatalogState, _: u8| {},
                        |_: &mut CatalogState, _: Option<u8>| {},
                        |_: &mut CatalogState| {},
                    ),
                )
                .attr("id", "catalog-graph-empty")
                .attr("class", "catalog-graph-variant"),
                el(
                    "div",
                    graph_canvas_swatch(
                        &single_graph,
                        |_: &mut CatalogState, _: u8| {},
                        |_: &mut CatalogState, _: Option<u8>| {},
                        |_: &mut CatalogState| {},
                    ),
                )
                .attr("id", "catalog-graph-single")
                .attr("class", "catalog-graph-variant"),
                el(
                    "div",
                    graph_canvas_swatch(
                        &crowded_graph,
                        |_: &mut CatalogState, _: u8| {},
                        |_: &mut CatalogState, _: Option<u8>| {},
                        |_: &mut CatalogState| {},
                    ),
                )
                .attr("id", "catalog-graph-crowded")
                .attr("class", "catalog-graph-variant"),
                el(
                    "div",
                    custom_leaf::<CatalogState, ()>(METER_KEY, 96, 18).attr("aria-label", "Level"),
                )
                .attr("class", "catalog-leaf-card"),
                el(
                    "div",
                    (
                        custom_leaf::<CatalogState, ()>(ANGLE_STRIP_KEY, 240, 24)
                            .attr("aria-hidden", "true"),
                        el::<_, CatalogState, ()>(
                            "p",
                            "Chart body longitudes: 29°, 76°, 166°, 227°, 281°, 338°",
                        )
                        .attr("class", "catalog-leaf-caption"),
                    ),
                )
                .attr("class", "catalog-leaf-card catalog-angle-strip-card"),
                el(
                    "div",
                    (
                        custom_leaf::<CatalogState, ()>(DIMENSION_DIRECT_KEY, 240, 24)
                            .attr("aria-hidden", "true"),
                        el::<_, CatalogState, ()>("p", "Direct span: 72° to 216°, target 144°")
                            .attr("class", "catalog-leaf-caption"),
                    ),
                )
                .attr("class", "catalog-leaf-card catalog-dimension-line-card"),
                el(
                    "div",
                    (
                        custom_leaf::<CatalogState, ()>(DIMENSION_WRAPPED_KEY, 240, 24)
                            .attr("aria-hidden", "true"),
                        el::<_, CatalogState, ()>("p", "Wrapped span: 288° to 72°, target 0°")
                            .attr("class", "catalog-leaf-caption"),
                    ),
                )
                .attr("class", "catalog-leaf-card catalog-dimension-line-card"),
                el(
                    "div",
                    (
                        custom_leaf::<CatalogState, ()>(DIMENSION_COINCIDENT_KEY, 240, 24)
                            .attr("aria-hidden", "true"),
                        el::<_, CatalogState, ()>("p", "Coincident endpoints: 180°")
                            .attr("class", "catalog-leaf-caption"),
                    ),
                )
                .attr("class", "catalog-leaf-card catalog-dimension-line-card"),
                el(
                    "div",
                    (
                        on_leaf(
                            focusable(
                                custom_leaf::<CatalogState, ()>(KNOB_KEY, 48, 48)
                                    .attr("id", "catalog-knob")
                                    .attr("aria-label", "Gain"),
                            ),
                            |state: &mut CatalogState, signal: LeafSignal| {
                                if let Some(KnobValue(value)) = signal.get() {
                                    state.knob_value = *value;
                                }
                            },
                        ),
                        el::<_, CatalogState, ()>(
                            "output",
                            format!("{:.0}%", state.knob_value * 100.0),
                        )
                        .attr("id", "catalog-knob-value")
                        .attr("for", "catalog-knob"),
                    ),
                )
                .attr("class", "catalog-leaf-card catalog-knob-card"),
            ),
        )
        .attr("id", "leaves-section")
        .attr("class", "catalog-section catalog-leaf-grid"),
    )
}
