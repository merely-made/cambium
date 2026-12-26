//! Headings that rows of a grid lie under.
use meristem::ViewSequence;
use sprigging::{GridSpec, Placement};

use super::keys::{CellKind, RowKeys, Tell, button_in};
use super::{GridAct, GridBranch, GridFocus, GridView};
use crate::arrangement::placed_with;
use crate::{El, GenetCtx, GenetElement, el};

/// What a row is, and what it is known by from one view to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GridBand {
    Row(usize),
    Id(String),
    Heading(GridHeading),
    /// One of a tree. Unlike a heading it has a cell in every column.
    Branch(GridBranch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridHeading {
    pub key: String,
    pub label: String,
    /// How many rows lie under it.
    pub count: usize,
    pub level: usize,
    pub expanded: bool,
}

/// The one cell of a heading, in the place of those of every column.
fn cell<State, Action, Seq>(spec: &GridSpec, level: usize, content: Seq) -> El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    placed_with(
        Placement::new(0.0, 0.0),
        format!(
            "width: {}px; height: {}px; padding-inline-start: {}px;",
            spec.total_width(),
            spec.row_height,
            8 + 16 * level
        ),
        content,
    )
    .attr("class", "grid-heading-cell")
    .attr("role", "rowheader")
    .attr("aria-colindex", "1")
    .attr("aria-colspan", spec.columns.len().to_string())
}

/// `at` also says which column someone is in, so that they stay in it on their way past.
pub(super) fn row<State: 'static, Action: 'static>(
    spec: &GridSpec,
    (row, at): (usize, GridFocus),
    heading: GridHeading,
    keys: RowKeys,
    extra: Option<String>,
    tell: &Tell<State, Action>,
) -> GridView<State, Action> {
    let (width, height) = (spec.total_width(), spec.row_height);
    let GridHeading {
        level, expanded, ..
    } = heading;
    let mark = if expanded {
        "grid-heading-mark grid-heading-open"
    } else {
        "grid-heading-mark grid-heading-closed"
    };
    let count = match heading.count {
        1 => "1 row".to_owned(),
        count => format!("{count} rows"),
    };
    let content = (
        el::<_, State, Action>("span", ())
            .attr("class", mark)
            .attr("aria-hidden", "true"),
        el::<_, State, Action>("span", heading.label).attr("class", "grid-heading-label"),
        el::<_, State, Action>("span", count).attr("class", "grid-heading-count"),
    );
    let cell: GridView<State, Action> = match keys {
        Some((keys, stop)) => {
            let cell = cell(spec, level, content).attr("aria-expanded", expanded.to_string());
            keys.reachable(cell, (at, CellKind::Heading { expanded }), stop, tell)
        },
        None => {
            let button = el("div", content)
                .attr("class", "grid-heading-button")
                .attr("style", "display: flex; align-items: center; gap: inherit;")
                .attr("aria-expanded", expanded.to_string());
            let cell = |button| cell(spec, level, button);
            button_in(cell, button, at, |_| GridAct::Fold, tell)
        },
    };
    let mut class = format!("grid-row grid-heading grid-heading-level-{level}");
    if let Some(extra) = extra {
        class.push(' ');
        class.push_str(&extra);
    }
    Box::new(
        placed_with(
            Placement::new(0.0, row as f32 * height),
            format!("width: {width}px; height: {height}px;"),
            cell,
        )
        .attr("class", class)
        .attr("role", "row")
        .attr("aria-rowindex", (row + 2).to_string())
        .attr("aria-level", (level + 1).to_string())
        .attr("data-row", row.to_string()),
    )
}
