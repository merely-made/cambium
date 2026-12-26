//! The catalog's first sections: controls, a pane of settings, bars, lists and editors. Each is a
//! function of its own, or a debug build needs more stack for all of them than Windows gives.
use super::*;

pub(super) fn controls(state: &CatalogState) -> CatalogView {
    let choices = ["Quiet", "Balanced", "Detailed"];

    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "Controls").attr("class", "catalog-label"),
                el(
                    "div",
                    lens(
                        |value: &mut bool| {
                            checkbox("Wrap lines", *value).attr("id", "catalog-checkbox")
                        },
                        |state: &mut CatalogState| &mut state.checked,
                    ),
                )
                .attr("class", "catalog-row"),
                el(
                    "div",
                    lens(
                        |value: &mut bool| {
                            toggle("Follow the caret", *value).attr("id", "catalog-switch")
                        },
                        |state: &mut CatalogState| &mut state.toggled,
                    ),
                )
                .attr("class", "catalog-row"),
                el(
                    "div",
                    lens(
                        move |value: &mut RadioGroup| radio_group(value, &choices),
                        |state: &mut CatalogState| &mut state.radio,
                    ),
                )
                .attr("id", "catalog-radio")
                .attr("class", "catalog-row"),
                el(
                    "div",
                    lens(
                        move |value: &mut SelectState| select(value, &choices),
                        |state: &mut CatalogState| &mut state.select,
                    ),
                )
                .attr("id", "catalog-select")
                .attr("class", "catalog-row"),
                el(
                    "div",
                    lens(
                        |value: &mut Slider| slider(value),
                        |state: &mut CatalogState| &mut state.slider,
                    ),
                )
                .attr("id", "catalog-slider")
                .attr("class", "catalog-row"),
                el(
                    "div",
                    range_scrubber(
                        RangeScrubber::new(0.0, 100.0, state.range_value)
                            .with_steps(5.0, 20.0)
                            .with_label("Consultation strength")
                            .with_pins([
                                RangeScrubberPin::new(0.0, "Minimum"),
                                RangeScrubberPin::new(50.0, "Midpoint"),
                                RangeScrubberPin::new(100.0, "Maximum"),
                            ]),
                        |state: &mut CatalogState, event| match event {
                            RangeScrubberEvent::Preview(value)
                            | RangeScrubberEvent::Commit(value) => state.range_value = value,
                        },
                    ),
                )
                .attr("id", "catalog-range-scrubber")
                .attr("class", "catalog-row"),
                el(
                    "div",
                    range_scrubber(
                        RangeScrubber::new(0.0, 12.0, 6.0).with_label("Empty pin range"),
                        |_state: &mut CatalogState, _event| {},
                    ),
                )
                .attr("id", "catalog-range-scrubber-empty")
                .attr("class", "catalog-row"),
                el(
                    "div",
                    range_scrubber(
                        RangeScrubber::new(0.0, 8.0, 4.0)
                            .with_label("Dense pin range")
                            .with_pins((0..=8).map(|value| {
                                RangeScrubberPin::new(value as f64, format!("Tick {value}"))
                            })),
                        |_state: &mut CatalogState, _event| {},
                    ),
                )
                .attr("id", "catalog-range-scrubber-dense")
                .attr("class", "catalog-row"),
                el(
                    "div",
                    range_scrubber(
                        RangeScrubber::new(0.0, 10.0, 5.0)
                            .with_label("Unavailable range")
                            .disabled("A source must be selected first."),
                        |_state: &mut CatalogState, _event| {},
                    ),
                )
                .attr("id", "catalog-range-scrubber-disabled")
                .attr("class", "catalog-row"),
                button("Apply", |state: &mut CatalogState, _: PointerClick| {
                    state.presses += 1;
                })
                .attr("id", "catalog-apply")
                .attr("class", "catalog-button"),
                on_hover(
                    el::<_, CatalogState, ()>("div", "Hover target")
                        .attr("id", "catalog-hover")
                        .attr(
                            "class",
                            if state.hovered {
                                "catalog-hover active"
                            } else {
                                "catalog-hover"
                            },
                        ),
                    |state: &mut CatalogState, event: HoverEvent| match event.phase {
                        HoverPhase::Enter => state.hovered = true,
                        HoverPhase::Leave => state.hovered = false,
                        HoverPhase::Move => state.hover_moves += 1,
                    },
                ),
            ),
        )
        .attr("id", "controls-section")
        .attr("class", "catalog-section"),
    )
}

pub(super) fn counter(state: &CatalogState) -> CatalogView {
    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "Component boundary")
                    .attr("class", "catalog-label"),
                button(
                    if state.counter_step == 1 {
                        "Count by 5"
                    } else {
                        "Count by 1"
                    },
                    |state: &mut CatalogState, _: PointerClick| {
                        state.counter_step = if state.counter_step == 1 { 5 } else { 1 };
                    },
                )
                .attr("id", "catalog-counter-step")
                .attr("class", "catalog-button"),
                button(
                    if state.counter_mounted {
                        "Unmount counter"
                    } else {
                        "Mount counter"
                    },
                    |state: &mut CatalogState, _: PointerClick| {
                        state.counter_mounted = !state.counter_mounted;
                    },
                )
                .attr("id", "catalog-counter-mount")
                .attr("class", "catalog-button"),
                state.counter_mounted.then(|| {
                    component(
                        CounterProps {
                            label: format!("Count by {}", state.counter_step),
                            step: state.counter_step,
                        },
                        counter_init,
                        counter_reconcile,
                        counter_body,
                        |state: &mut CatalogState, CounterEvent::Report(total)| {
                            state.counter_reports.push(total);
                        },
                    )
                    .probe_id("catalog-counter")
                }),
                el::<_, CatalogState, ()>(
                    "output",
                    format!("{} reports", state.counter_reports.len()),
                )
                .attr("id", "catalog-counter-reports"),
            ),
        )
        .attr("id", "component-section")
        .attr("class", "catalog-section"),
    )
}

pub(super) fn settings(state: &CatalogState) -> CatalogView {
    let pane_tree = catalog_pane_tree();
    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>(
                    "header",
                    (
                        el::<_, CatalogState, ()>("h2", "Settings")
                            .attr("class", "catalog-pane-title"),
                        el::<_, CatalogState, ()>("span", "Application")
                            .attr("class", "catalog-pane-context"),
                    ),
                )
                .attr("class", "catalog-pane-header"),
                el::<_, CatalogState, ()>(
                    "div",
                    (
                        catalog_setting_specs()
                            .iter()
                            .map(|spec| {
                                Box::new(setting_row(
                                    spec,
                                    spec.label.clone(),
                                    |state: &mut CatalogState, value: SettingValue| {
                                        state.settings_saves += 1;
                                        state.settings_last = format!("{value:?}");
                                    },
                                )) as CatalogView
                            })
                            .collect::<Vec<_>>(),
                        el::<_, CatalogState, ()>(
                            "output",
                            format!("{} saved changes", state.settings_saves),
                        )
                        .attr("id", "catalog-settings-status")
                        .attr("role", "status"),
                    ),
                )
                .attr("class", "catalog-settings-form"),
                el::<_, CatalogState, ()>("div", "No settings are available for this source.")
                    .attr("class", "catalog-pane-state catalog-pane-empty")
                    .attr("data-pane-state", "empty")
                    .attr("role", "status"),
                el::<_, CatalogState, ()>("div", "The settings provider could not be reached.")
                    .attr("class", "catalog-pane-state catalog-pane-error")
                    .attr("data-pane-state", "error")
                    .attr("role", "alert"),
                el::<_, CatalogState, ()>("div", "Settings are unavailable in this space.")
                    .attr("class", "catalog-pane-state catalog-pane-unavailable")
                    .attr("data-pane-state", "unavailable")
                    .attr("aria-disabled", "true"),
                el(
                    "div",
                    frisket(&pane_tree, |state: &mut CatalogState, event| {
                        state.pane_events.push(event);
                    }),
                )
                .attr("id", "catalog-frisket")
                .attr("class", "catalog-frisket"),
            ),
        )
        .attr("id", "pane-settings-section")
        .attr("class", "catalog-section catalog-pane-shell"),
    )
}

pub(super) fn selection(state: &CatalogState) -> CatalogView {
    let selected_tab = state.tabs.selected.first().copied().unwrap_or(0);
    let mut overview_panel = el::<_, CatalogState, ()>("div", "Overview of the selected node")
        .attr("id", "catalog-panel-overview")
        .attr("class", "catalog-tab-panel")
        .attr("role", "tabpanel")
        .attr("aria-labelledby", "catalog-tabs-item-overview");
    if selected_tab != 0 {
        overview_panel = overview_panel.attr("hidden", "true");
    }
    let mut history_panel = el::<_, CatalogState, ()>("div", "History for the selected node")
        .attr("id", "catalog-panel-history")
        .attr("class", "catalog-tab-panel")
        .attr("role", "tabpanel")
        .attr("aria-labelledby", "catalog-tabs-item-history");
    if selected_tab != 1 {
        history_panel = history_panel.attr("hidden", "true");
    }
    let mut links_panel = el::<_, CatalogState, ()>("div", "Links for the selected node")
        .attr("id", "catalog-panel-links")
        .attr("class", "catalog-tab-panel")
        .attr("role", "tabpanel")
        .attr("aria-labelledby", "catalog-tabs-item-links");
    if selected_tab != 2 {
        links_panel = links_panel.attr("hidden", "true");
    }
    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "Selection bars").attr("class", "catalog-label"),
                el(
                    "div",
                    lens(
                        |state: &mut SelectionState| {
                            tab_bar(state, &tab_items(), TabActivation::Automatic)
                        },
                        |state: &mut CatalogState| &mut state.tabs,
                    ),
                )
                .attr("class", "catalog-row"),
                (overview_panel, history_panel, links_panel),
                el(
                    "div",
                    lens(
                        |state: &mut SelectionState| segmented_control(state, &segment_items()),
                        |state: &mut CatalogState| &mut state.segments,
                    ),
                )
                .attr("class", "catalog-row"),
                el(
                    "div",
                    lens(
                        |state: &mut SelectionState| filter_chips(state, &chip_items()),
                        |state: &mut CatalogState| &mut state.chips,
                    ),
                )
                .attr("class", "catalog-row"),
            ),
        )
        .attr("id", "selection-section")
        .attr("class", "catalog-section"),
    )
}

pub(super) fn reorder(state: &CatalogState) -> CatalogView {
    let current_reorder_items = reorder_items(&state.reorder_order);
    let reorder = map_action(
        lens(
            move |reorder: &mut ReorderState<&'static str>| {
                reorderable_list(reorder, &current_reorder_items)
            },
            |state: &mut CatalogState| &mut state.reorder,
        ),
        apply_reorder,
    );
    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "Reorderable list").attr("class", "catalog-label"),
                el::<_, CatalogState, ()>(
                    "p",
                    "Drag a row, or pick it up with Space and move it with the arrow keys.",
                )
                .attr("class", "catalog-note"),
                reorder,
            ),
        )
        .attr("id", "reorder-section")
        .attr("class", "catalog-section"),
    )
}

pub(super) fn disclosures(state: &CatalogState) -> CatalogView {
    let accordion_items = disclosure_accordion_items();
    let accordion = accordion_with(
        &state.accordion,
        &accordion_items,
        AccordionConfig::default().with_heading_level(3),
        |item| {
            let summary = catalog_summary(
                format!("catalog-accordion-summary-{}", item.dom_id),
                item.label.clone(),
            );
            summary_body::<CatalogState, ()>(&summary)
        },
        |state: &mut CatalogState, id: &'static str| state.accordion.toggle(id),
    );
    let tree = map_action(
        lens(
            |tree: &mut TreeState<&'static str>| tree_view(tree, &catalog_tree_items()),
            |state: &mut CatalogState| &mut state.tree,
        ),
        |_: &mut CatalogState, _| (),
    );
    let card_summary = catalog_summary("catalog-summary-card-body", "Field notes");
    let row_summary = catalog_summary("catalog-summary-row-body", "Field notes");
    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "Disclosure and summaries")
                    .attr("class", "catalog-label"),
                el(
                    "div",
                    disclosure(
                        &state.disclosure,
                        "Controlled detail content",
                        |state: &mut CatalogState| state.disclosure.toggle(),
                    ),
                )
                .attr("class", "catalog-row"),
                accordion,
                tree,
                el("article", summary_body::<CatalogState, ()>(&card_summary))
                    .attr("id", "catalog-summary-card")
                    .attr("class", "catalog-summary-card"),
                el("div", summary_body::<CatalogState, ()>(&row_summary))
                    .attr("id", "catalog-summary-row")
                    .attr("class", "catalog-summary-row"),
            ),
        )
        .attr("id", "disclosure-section")
        .attr("class", "catalog-section"),
    )
}

pub(super) fn editors() -> CatalogView {
    Box::new(
        el::<_, CatalogState, ()>(
            "section",
            (
                el::<_, CatalogState, ()>("h2", "Editors").attr("class", "catalog-label"),
                el(
                    "label",
                    (
                        "Single line",
                        lens(
                            |input: &mut TextInput| {
                                text_field_typed(input).attr("aria-label", "Single line")
                            },
                            |state: &mut CatalogState| &mut state.text,
                        ),
                    ),
                )
                .attr("id", "catalog-text")
                .attr("class", "catalog-row"),
                el(
                    "label",
                    (
                        "Multiline",
                        lens(
                            |input: &mut TextInput| {
                                textarea_typed(input).attr("aria-label", "Multiline")
                            },
                            |state: &mut CatalogState| &mut state.multiline,
                        ),
                    ),
                )
                .attr("id", "catalog-textarea")
                .attr("class", "catalog-row"),
                el(
                    "label",
                    (
                        "Styled editor",
                        lens(
                            |input: &mut TextInput| {
                                styled_textarea(
                                    input,
                                    &[
                                        StyleRange {
                                            range: 0..3,
                                            class: "syntax-keyword".into(),
                                        },
                                        StyleRange {
                                            range: 13..15,
                                            class: "syntax-number".into(),
                                        },
                                    ],
                                )
                                .attr("aria-label", "Styled editor")
                            },
                            |state: &mut CatalogState| &mut state.styled,
                        ),
                    ),
                )
                .attr("id", "catalog-styled-editor")
                .attr("class", "catalog-row"),
            ),
        )
        .attr("id", "editors-section")
        .attr("class", "catalog-section"),
    )
}
