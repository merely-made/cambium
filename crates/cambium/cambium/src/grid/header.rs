//! The header of a grid, whose cells sort it.
use meristem::ViewSequence;
use sprigging::{GridSpec, Placement};

use super::keys::{CellKeys, CellKind, Stop, Tell, button_in};
use super::{GridAct, GridFocus, GridOptions, GridView};
use crate::arrangement::placed_with;
use crate::{El, GenetCtx, GenetElement, el};

/// How the rows are ordered by a column.
struct Order {
    /// The rows go by this column before any other.
    sorted: Option<&'static str>,
    /// What the arrow shows.
    drawn: Option<&'static str>,
    /// Its place among several columns that the rows go by.
    priority: String,
    grouped: bool,
}

impl Order {
    fn of(options: &GridOptions, col: usize) -> Self {
        let way = |descending: bool| {
            if descending {
                "descending"
            } else {
                "ascending"
            }
        };
        let sorted = options.sorted.filter(|(sorted, _)| *sorted == col);
        let sorted = sorted.map(|(_, descending)| way(descending));
        let key = options.sort_keys.iter().position(|(key, _)| *key == col);
        let group = options.group_keys.iter().find(|(key, _)| *key == col);
        let grouped = group.map(|(_, descending)| way(*descending));
        let numbered = key.filter(|_| grouped.is_none() && options.sort_keys.len() > 1);
        Self {
            sorted,
            drawn: grouped
                .or(sorted)
                .or_else(|| key.map(|at| way(options.sort_keys[at].1))),
            priority: numbered.map_or_else(String::new, |at| (at + 1).to_string()),
            grouped: grouped.is_some(),
        }
    }
}

/// What a header says and shows.
fn content<State: 'static, Action: 'static>(
    title: &str,
    order: Order,
) -> Vec<GridView<State, Action>> {
    let arrow = match order.drawn {
        Some("descending") => "grid-sort grid-sort-desc",
        Some(_) => "grid-sort grid-sort-asc",
        None => "grid-sort",
    };
    let group = if order.grouped {
        "grid-group grid-group-on"
    } else {
        "grid-group"
    };
    let mark = |class: &str, text: String| {
        let mark = el::<_, State, Action>("span", text).attr("class", class);
        Box::new(mark.attr("aria-hidden", "true")) as GridView<State, Action>
    };
    let title = el::<_, State, Action>("span", title.to_owned()).attr("class", "grid-header-title");
    vec![
        Box::new(title),
        mark(arrow, String::new()),
        mark("grid-key-priority", order.priority),
        mark(group, String::new()),
    ]
}

fn cell<State, Action, Seq>(
    spec: &GridSpec,
    col: usize,
    sorted: &'static str,
    content: Seq,
) -> El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    let (width, height) = (spec.columns[col].width, spec.header_height);
    placed_with(
        Placement::new(spec.col_x(col), 0.0),
        format!("width: {width}px; height: {height}px;"),
        content,
    )
    .attr("class", "grid-header-cell")
    .attr("role", "columnheader")
    .attr("aria-colindex", (col + 1).to_string())
    .attr("aria-sort", sorted)
}

pub(super) fn row<State: 'static, Action: 'static>(
    spec: &GridSpec,
    options: &GridOptions,
    keys: Option<(CellKeys, Stop)>,
    tell: &Tell<State, Action>,
) -> GridView<State, Action> {
    let cells = spec.columns.iter().enumerate().map(|(col, column)| {
        let order = Order::of(options, col);
        let sorted = order.sorted.unwrap_or("none");
        let content = content(&column.title, order);
        let at = GridFocus::at(None, col);
        match keys {
            Some((keys, stop)) => {
                let cell = cell(spec, col, sorted, content);
                keys.reachable(cell, (at, CellKind::Header), Some(stop), tell)
            },
            None if options.fixed_order => Box::new(cell(spec, col, sorted, content)),
            None => {
                let button = el("div", content).attr("class", "grid-header-button");
                let cell = |button| cell(spec, col, sorted, button);
                button_in(cell, button, at, GridAct::Sort, tell)
            },
        }
    });
    let header = el::<_, State, Action>("div", cells.collect::<Vec<GridView<State, Action>>>())
        .attr("class", "grid-header")
        .attr("role", "row")
        .attr("aria-rowindex", "1");
    Box::new(header.attr(
        "style",
        format!(
            "position: relative; width: {}px; height: {}px;",
            spec.total_width(),
            spec.header_height
        ),
    ))
}
