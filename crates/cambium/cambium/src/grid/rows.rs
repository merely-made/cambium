//! The rows of a grid, but for its headings.
use std::rc::Rc;

use sprigging::Placement;

use super::branch::Branch;
use super::keys::{CellKind, RowKeys, Tell};
use super::{GridCell, GridEvent, GridFocus, GridView};
use crate::arrangement::placed_with;

/// What a row is known by from one view to the next.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum RowKey {
    Row(usize),
    Id(String),
    Heading(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum RowSelected {
    Unsaid,
    Row(bool),
    Cells(Vec<bool>),
}

/// Everything about a row but what is in its cells.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RowShape {
    pub(super) row: usize,
    pub(super) height: f32,
    pub(super) width: f32,
    /// Where each column starts, and how wide it is.
    pub(super) columns: Rc<[(f32, f32)]>,
    /// The app's own class.
    pub(super) extra: Option<String>,
    /// How many headings or rows it can lie under.
    pub(super) level: usize,
    /// Where it lies in the tree, and the column that shows it.
    pub(super) in_tree: Option<(usize, Branch)>,
    /// The column that names the row.
    pub(super) names: Option<usize>,
    pub(super) selected: RowSelected,
    pub(super) keys: RowKeys,
}

impl RowShape {
    fn class(&self) -> String {
        let mut class = String::from(if self.row % 2 == 0 {
            "grid-row grid-row-even"
        } else {
            "grid-row grid-row-odd"
        });
        let selected = (self.selected == RowSelected::Row(true)).then_some("grid-row-selected");
        for more in self.extra.as_deref().into_iter().chain(selected) {
            class.push(' ');
            class.push_str(more);
        }
        class
    }

    /// A row that someone can select says so either way.
    fn says_selected(&self) -> Option<&'static str> {
        let selects = self
            .keys
            .is_some_and(|(keys, _)| keys.selection.takes_rows());
        match self.selected {
            RowSelected::Row(true) => Some("true"),
            RowSelected::Row(false) if selects => Some("false"),
            _ => None,
        }
    }

    fn role(&self, col: usize) -> &'static str {
        match self.keys {
            _ if self.names == Some(col) => "rowheader",
            Some(_) => "gridcell",
            None => "cell",
        }
    }
}

/// A row to be, that is built when it differs from the last one.
pub(super) struct MemoRow<State, Action, C> {
    pub(super) shape: RowShape,
    pub(super) cells: Vec<C>,
    pub(super) on_event: fn(&mut State, GridEvent) -> Option<Action>,
}

impl<State, Action, C: PartialEq> PartialEq for MemoRow<State, Action, C> {
    fn eq(&self, other: &Self) -> bool {
        self.shape == other.shape
            && self.cells == other.cells
            && std::ptr::fn_addr_eq(self.on_event, other.on_event)
    }
}

impl<State: 'static, Action: 'static, C: GridCell<State, Action>> MemoRow<State, Action, C> {
    pub(super) fn view(&self) -> GridView<State, Action> {
        let tell: Tell<State, Action> = Rc::new(self.on_event);
        assemble(&self.shape, self.cells.iter().map(GridCell::view), &tell)
    }
}

pub(super) fn assemble<State: 'static, Action: 'static>(
    shape: &RowShape,
    cells: impl Iterator<Item = GridView<State, Action>>,
    tell: &Tell<State, Action>,
) -> GridView<State, Action> {
    let (row, height) = (shape.row, shape.height);
    let cells: Vec<GridView<State, Action>> = cells
        .zip(shape.columns.iter())
        .enumerate()
        .map(|(col, (content, (x, width)))| {
            let at = GridFocus::at(Some(row), col);
            let branch = shape.in_tree.filter(|(column, _)| *column == col);
            let content = match branch {
                Some((_, branch)) => branch.cell(content, at, tell),
                None => content,
            };
            let mut cell = placed_with(
                Placement::new(*x, 0.0),
                format!("width: {width}px; height: {height}px;"),
                content,
            )
            .attr("class", "grid-cell")
            .attr("role", shape.role(col))
            .attr("aria-colindex", (col + 1).to_string());
            if let RowSelected::Cells(selected) = &shape.selected {
                cell = cell.attr("aria-selected", selected[col].to_string());
            }
            match shape.keys {
                Some((keys, stop)) => {
                    let kind =
                        branch.map_or(CellKind::Body, |(_, branch)| CellKind::Branch(branch));
                    keys.reachable(cell, (at, kind), stop, tell)
                },
                None => Box::new(cell),
            }
        })
        .collect();
    let mut row_element = placed_with(
        Placement::new(0.0, row as f32 * height),
        format!("width: {}px; height: {height}px;", shape.width),
        cells,
    )
    .attr("class", shape.class())
    .attr("role", "row")
    .attr("aria-rowindex", (row + 2).to_string())
    .attr("data-row", row.to_string());
    if shape.level > 0 || shape.in_tree.is_some() {
        row_element = row_element.attr("aria-level", (shape.level + 1).to_string());
    }
    if let Some((_, branch)) = shape.in_tree {
        let (place, beside) = branch.place;
        row_element = row_element
            .attr("aria-posinset", place.to_string())
            .attr("aria-setsize", beside.to_string());
    }
    if let Some(selected) = shape.says_selected() {
        row_element = row_element.attr("aria-selected", selected);
    }
    Box::new(row_element)
}
