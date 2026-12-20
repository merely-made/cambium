use std::rc::Rc;

use sprigging::{GridSpec, Placement};

use crate::pod::GenetElement;
use crate::{
    AnyView, GenetCtx, Key, KeyEvent, Keyed, Modifiers, NamedKey, PointerClick,
    arrangement::placed_with, el, memoize, on_click, on_key, request_focus,
};

mod heading;
use heading::heading_row;
pub use heading::{GridBand, GridHeading, GridRowKey};

pub type GridView<State, Action> = Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridFocus {
    pub row: Option<usize>,
    pub col: usize,
    pub requested: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridOptions {
    pub sorted: Option<(usize, bool)>,
    pub sort_keys: Vec<(usize, bool)>,
    pub group_keys: Vec<(usize, bool)>,
    pub focus: Option<GridFocus>,
    pub label: Option<String>,
}

pub fn data_grid<State, Action>(
    spec: &GridSpec,
    total_rows: usize,
    viewport_height: f32,
    scroll: f32,
    cell: impl Fn(usize, usize) -> GridView<State, Action>,
    on_header_click: impl Fn(&mut State, usize) + Clone + 'static,
    row_class: impl Fn(usize) -> Option<String>,
) -> GridView<State, Action>
where
    State: 'static,
    Action: 'static,
{
    data_grid_with(
        spec,
        total_rows,
        viewport_height,
        scroll,
        cell,
        on_header_click,
        row_class,
        &GridOptions::default(),
        |_: &mut State, _: KeyEvent| {},
    )
}

#[allow(clippy::too_many_arguments)]
pub fn data_grid_with<State, Action>(
    spec: &GridSpec,
    total_rows: usize,
    viewport_height: f32,
    scroll: f32,
    cell: impl Fn(usize, usize) -> GridView<State, Action>,
    on_header_click: impl Fn(&mut State, usize) + Clone + 'static,
    row_class: impl Fn(usize) -> Option<String>,
    options: &GridOptions,
    on_key_event: impl Fn(&mut State, KeyEvent) + 'static,
) -> GridView<State, Action>
where
    State: 'static,
    Action: 'static,
{
    data_grid_unmemoized(
        spec,
        total_rows,
        viewport_height,
        scroll,
        cell,
        GridBand::Row,
        move |s: &mut State, col, _: Modifiers| on_header_click(s, col),
        |_: &mut State, _| {},
        row_class,
        options,
        on_key_event,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn data_grid_keyed<State, Action>(
    spec: &GridSpec,
    total_rows: usize,
    viewport_height: f32,
    scroll: f32,
    cell: impl Fn(usize, usize) -> GridView<State, Action>,
    row_key: impl Fn(usize) -> GridRowKey,
    on_header_click: impl Fn(&mut State, usize) + Clone + 'static,
    row_class: impl Fn(usize) -> Option<String>,
    options: &GridOptions,
    on_key_event: impl Fn(&mut State, KeyEvent) + 'static,
) -> GridView<State, Action>
where
    State: 'static,
    Action: 'static,
{
    data_grid_unmemoized(
        spec,
        total_rows,
        viewport_height,
        scroll,
        cell,
        |row| match row_key(row) {
            GridRowKey::Row(index) => GridBand::Row(index),
            GridRowKey::Id(id) | GridRowKey::Heading(id) => GridBand::Id(id),
        },
        move |s: &mut State, col, _: Modifiers| on_header_click(s, col),
        |_: &mut State, _| {},
        row_class,
        options,
        on_key_event,
    )
}

pub trait GridCell<State, Action>: PartialEq + 'static {
    fn view(&self) -> GridView<State, Action>;
}

#[allow(clippy::too_many_arguments)]
pub fn data_grid_banded<State, Action, C>(
    spec: &GridSpec,
    total_rows: usize,
    viewport_height: f32,
    scroll: f32,
    cell: impl Fn(usize, usize) -> C,
    band: impl Fn(usize) -> GridBand,
    on_header: impl Fn(&mut State, usize, Modifiers) + Clone + 'static,
    on_heading: impl Fn(&mut State, usize) + Clone + 'static,
    row_class: impl Fn(usize) -> Option<String>,
    options: &GridOptions,
    on_key_event: impl Fn(&mut State, KeyEvent) + 'static,
) -> GridView<State, Action>
where
    State: 'static,
    Action: 'static,
    C: GridCell<State, Action>,
{
    let columns = spec.columns.len();
    grid_frame(
        spec,
        total_rows,
        viewport_height,
        scroll,
        |r, shape| {
            let cells = (0..columns).map(|c| cell(r, c)).collect();
            Box::new(memoize(
                MemoRow { shape, cells },
                memo_row::<State, Action, C>,
            )) as GridView<State, Action>
        },
        band,
        on_header,
        on_heading,
        row_class,
        options,
        on_key_event,
    )
}

#[allow(clippy::too_many_arguments)]
fn data_grid_unmemoized<State, Action>(
    spec: &GridSpec,
    total_rows: usize,
    viewport_height: f32,
    scroll: f32,
    cell: impl Fn(usize, usize) -> GridView<State, Action>,
    band: impl Fn(usize) -> GridBand,
    on_header: impl Fn(&mut State, usize, Modifiers) + Clone + 'static,
    on_heading: impl Fn(&mut State, usize) + Clone + 'static,
    row_class: impl Fn(usize) -> Option<String>,
    options: &GridOptions,
    on_key_event: impl Fn(&mut State, KeyEvent) + 'static,
) -> GridView<State, Action>
where
    State: 'static,
    Action: 'static,
{
    let columns = spec.columns.len();
    grid_frame(
        spec,
        total_rows,
        viewport_height,
        scroll,
        |r, shape| assemble_row(&shape, (0..columns).map(|c| cell(r, c))),
        band,
        on_header,
        on_heading,
        row_class,
        options,
        on_key_event,
    )
}

#[derive(Clone, Debug, PartialEq)]
struct RowShape {
    row: usize,
    row_height: f32,
    width: f32,
    columns: Rc<[(f32, f32)]>,
    focus: Option<Option<(usize, bool)>>,
    class: String,
}

#[derive(PartialEq)]
struct MemoRow<C> {
    shape: RowShape,
    cells: Vec<C>,
}

fn memo_row<State: 'static, Action: 'static, C: GridCell<State, Action>>(
    row: &MemoRow<C>,
) -> GridView<State, Action> {
    assemble_row(&row.shape, row.cells.iter().map(GridCell::view))
}

fn assemble_row<State: 'static, Action: 'static>(
    shape: &RowShape,
    cells: impl Iterator<Item = GridView<State, Action>>,
) -> GridView<State, Action> {
    let row_height = shape.row_height;
    let cells: Vec<GridView<State, Action>> = cells
        .zip(shape.columns.iter())
        .enumerate()
        .map(|(c, (content, &(x, col_width)))| {
            let placed = placed_with(
                Placement::new(x, 0.0),
                format!("width: {col_width}px; height: {row_height}px;"),
                content,
            )
            .attr("class", "grid-cell")
            .attr("role", "gridcell")
            .attr("aria-colindex", (c + 1).to_string());
            match shape.focus {
                Some(here) => {
                    let (tab_stop, requested) = match here {
                        Some((col, requested)) if col == c => (true, requested),
                        _ => (false, false),
                    };
                    Box::new(request_focus(
                        on_key(
                            placed.attr("tabindex", if tab_stop { "0" } else { "-1" }),
                            |_: &mut State, _: KeyEvent| {},
                        )
                        .focusable(tab_stop),
                        requested,
                    )) as GridView<State, Action>
                },
                None => Box::new(placed) as GridView<State, Action>,
            }
        })
        .collect();
    let r = shape.row;
    Box::new(
        placed_with(
            Placement::new(0.0, r as f32 * row_height),
            format!("width: {}px; height: {row_height}px;", shape.width),
            cells,
        )
        .attr("class", shape.class.clone())
        .attr("role", "row")
        .attr("aria-rowindex", (r + 2).to_string())
        .attr("data-row", r.to_string()),
    )
}

#[allow(clippy::too_many_arguments)]
fn grid_frame<State, Action>(
    spec: &GridSpec,
    total_rows: usize,
    viewport_height: f32,
    scroll: f32,
    row: impl Fn(usize, RowShape) -> GridView<State, Action>,
    band: impl Fn(usize) -> GridBand,
    on_header: impl Fn(&mut State, usize, Modifiers) + Clone + 'static,
    on_heading: impl Fn(&mut State, usize) + Clone + 'static,
    row_class: impl Fn(usize) -> Option<String>,
    options: &GridOptions,
    on_key_event: impl Fn(&mut State, KeyEvent) + 'static,
) -> GridView<State, Action>
where
    State: 'static,
    Action: 'static,
{
    let width = spec.total_width();
    let focus = options.focus;
    let stop = |row: Option<usize>, col: usize| {
        focus.map(|focus| {
            let here = focus.row == row && focus.col == col;
            (if here { "0" } else { "-1" }, here && focus.requested)
        })
    };

    let header_cells: Vec<GridView<State, Action>> = spec
        .columns
        .iter()
        .enumerate()
        .map(|(c, col)| {
            let click_handler = on_header.clone();
            let key_handler = on_header.clone();
            let sort = match options.sorted {
                Some((sorted, true)) if sorted == c => "descending",
                Some((sorted, false)) if sorted == c => "ascending",
                _ => "none",
            };
            let key = options
                .sort_keys
                .iter()
                .position(|(sorted, _)| *sorted == c)
                .map(|at| (at, options.sort_keys[at].1));
            let grouped = options
                .group_keys
                .iter()
                .find(|(grouped, _)| *grouped == c)
                .map(|(_, descending)| *descending);
            let drawn = match (sort, grouped, key) {
                (_, Some(true), _) | ("none", None, Some((_, true))) => "descending",
                (_, Some(false), _) | ("none", None, Some((_, false))) => "ascending",
                (sort, ..) => sort,
            };
            let priority = key
                .filter(|_| grouped.is_none() && options.sort_keys.len() > 1)
                .map(|(at, _)| (at + 1).to_string())
                .unwrap_or_default();
            let (tabindex, requested) = stop(None, c).unwrap_or(("0", false));
            let tab_stop = tabindex == "0";
            let indicator = el::<_, State, Action>("span", ())
                .attr(
                    "class",
                    match drawn {
                        "descending" => "grid-sort grid-sort-desc",
                        "ascending" => "grid-sort grid-sort-asc",
                        _ => "grid-sort",
                    },
                )
                .attr("aria-hidden", "true");
            let priority = el::<_, State, Action>("span", priority)
                .attr("class", "grid-key-priority")
                .attr("aria-hidden", "true");
            let group_mark = el::<_, State, Action>("span", ())
                .attr(
                    "class",
                    if grouped.is_some() {
                        "grid-group grid-group-on"
                    } else {
                        "grid-group"
                    },
                )
                .attr("aria-hidden", "true");
            let header_cell = placed_with(
                Placement::new(spec.col_x(c), 0.0),
                format!("width: {}px; height: {}px;", col.width, spec.header_height),
                (
                    el::<_, State, Action>("span", col.title.clone())
                        .attr("class", "grid-header-title"),
                    indicator,
                    priority,
                    group_mark,
                ),
            )
            .attr("class", "grid-header-cell")
            .attr("role", "columnheader")
            .attr("aria-colindex", (c + 1).to_string())
            .attr("aria-sort", sort)
            .attr("tabindex", tabindex);
            Box::new(request_focus(
                on_key(
                    on_click(header_cell, move |s: &mut State, click: PointerClick| {
                        click_handler(s, c, click.modifiers)
                    }),
                    move |s: &mut State, event| {
                        if matches!(event.key, Key::Named(NamedKey::Enter | NamedKey::Space)) {
                            key_handler(s, c, event.mods);
                            event.prevent_default();
                        }
                    },
                )
                .focusable(tab_stop),
                requested,
            )) as GridView<State, Action>
        })
        .collect();
    let header = el::<_, State, Action>("div", header_cells)
        .attr("class", "grid-header")
        .attr("role", "row")
        .attr("aria-rowindex", "1")
        .attr(
            "style",
            format!(
                "position: relative; width: {width}px; height: {}px;",
                spec.header_height
            ),
        );

    let window = spec.window(total_rows, viewport_height, scroll);
    let columns: Rc<[(f32, f32)]> = (0..spec.columns.len())
        .map(|c| (spec.col_x(c), spec.columns[c].width))
        .collect();
    let rows: Keyed<GridRowKey, GridView<State, Action>> = window
        .range()
        .map(|r| {
            let key = match band(r) {
                GridBand::Heading(heading) => {
                    let stop = focus.map(|focus| {
                        let here = focus.row == Some(r);
                        (here, here && focus.requested)
                    });
                    let key = GridRowKey::Heading(heading.key.clone());
                    let extra = row_class(r);
                    return (
                        key,
                        heading_row(spec, r, heading, stop, extra, on_heading.clone()),
                    );
                },
                GridBand::Row(key) => GridRowKey::Row(key),
                GridBand::Id(id) => GridRowKey::Id(id),
            };
            let zebra = if r % 2 == 0 {
                "grid-row grid-row-even"
            } else {
                "grid-row grid-row-odd"
            };
            let class = match row_class(r) {
                Some(extra) => format!("{zebra} {extra}"),
                None => zebra.to_string(),
            };
            let shape = RowShape {
                row: r,
                row_height: spec.row_height,
                width,
                columns: Rc::clone(&columns),
                focus: focus
                    .map(|focus| (focus.row == Some(r)).then_some((focus.col, focus.requested))),
                class,
            };
            (key, row(r, shape))
        })
        .collect();
    let strip = placed_with(
        Placement::new(0.0, -scroll),
        format!("width: {width}px; height: 0px;"),
        rows,
    )
    .attr("class", "grid-rows");
    let body = el::<_, State, Action>("div", strip).attr("class", "grid-body").attr(
        "style",
        format!(
            "position: relative; overflow-x: hidden; overflow-y: hidden; width: {width}px; height: {viewport_height}px;"
        ),
    );

    let grid = el::<_, State, Action>("div", (header, body))
        .attr("class", "grid")
        .attr("role", "grid")
        .attr("aria-rowcount", (total_rows + 1).to_string())
        .attr("aria-colcount", spec.columns.len().to_string())
        .attr("style", format!("display: block; width: {width}px;"));
    let handler = move |s: &mut State, event: KeyEvent| on_key_event(s, event);
    match &options.label {
        Some(label) => {
            Box::new(on_key(grid.attr("aria-label", label.clone()), handler).focusable(false))
        },
        None => Box::new(on_key(grid, handler).focusable(false)),
    }
}

#[cfg(test)]
mod tests;
