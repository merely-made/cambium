//! Rows of one height under a header, of which only those in sight are drawn.
//!
//! With a place for the focus in its options this is a grid: one Tab stop, and keys that go from
//! cell to cell. Without one it is a table to read, with a button in each header that sorts it.
use std::rc::Rc;

use sprigging::{GridSpec, Placement};

use crate::pod::GenetElement;
use crate::{
    AnyView, GenetCtx, Key, KeyEvent, Keyed, Modifiers, NamedKey, OptionalAction, Pick, WheelEvent,
    arrangement::placed_with, el, memoize, on_key, on_wheel,
};

mod branch;
mod header;
mod heading;
mod keys;
mod navigation;
mod rows;
mod selection;

use branch::Branch;
pub use branch::GridBranch;
pub use heading::{GridBand, GridHeading};
use keys::{CellKeys, Stop, Tell};
pub use navigation::GridNavigation;
use rows::{MemoRow, RowKey, RowSelected, RowShape};
pub use selection::{GridPart, GridSelection};

pub type GridView<State, Action> = Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>;

/// A cell of a grid. Without a row it is one of the header.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridFocus {
    pub row: Option<usize>,
    pub col: usize,
    /// The app wants the focus to go there. When a key leads there, it goes without that.
    pub requested: bool,
}

impl GridFocus {
    pub const fn at(row: Option<usize>, col: usize) -> Self {
        Self {
            row,
            col,
            requested: false,
        }
    }
}

/// What someone did in a grid. Every event names the cell where they are now, so an app keeps
/// that first, scrolls until it can be seen, and then looks at what they did there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridEvent {
    pub at: GridFocus,
    pub act: GridAct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridAct {
    /// Nothing more than going there.
    Go,
    /// Sorts by the column.
    Sort(Modifiers),
    /// Shows or hides the rows that lie under a heading.
    Fold,
    /// Opens what the cell is about, by Enter.
    Open,
    /// Selects the cell, or what it is a part of.
    Select(GridPart, Pick),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridOptions {
    pub sorted: Option<(usize, bool)>,
    pub sort_keys: Vec<(usize, bool)>,
    /// The columns that the headings come from, outermost first. They make the grid a tree.
    pub group_keys: Vec<(usize, bool)>,
    /// The column that shows the tree which [`GridBand::Branch`] rows make. It needs a `focus`.
    pub tree: Option<usize>,
    /// Where Tab stops in the grid.
    pub focus: Option<GridFocus>,
    pub label: Option<String>,
    pub selection: GridSelection,
    /// The column whose cells name their rows.
    pub row_header: Option<usize>,
    /// Pressing a header does nothing.
    pub fixed_order: bool,
}

/// A cell that is only built anew when it is another one.
pub trait GridCell<State, Action>: PartialEq + 'static {
    fn view(&self) -> GridView<State, Action>;
}

/// Says which rows or cells are selected.
#[derive(Clone, Copy)]
enum Selected<'a> {
    Nothing,
    Rows(&'a dyn Fn(usize) -> bool),
    Cells(&'a dyn Fn(usize, usize) -> bool),
}

#[derive(Clone, Copy)]
pub struct DataGrid<'a> {
    spec: &'a GridSpec,
    rows: usize,
    height: f32,
    scroll: f32,
    options: Option<&'a GridOptions>,
    band: Option<&'a dyn Fn(usize) -> GridBand>,
    class: Option<&'a dyn Fn(usize) -> Option<String>>,
    selected: Selected<'a>,
}

impl<'a> DataGrid<'a> {
    /// `height` is how much can be seen of the rows, and `scroll` how much of them lies above.
    pub fn new(spec: &'a GridSpec, rows: usize, height: f32, scroll: f32) -> Self {
        Self {
            spec,
            rows,
            height,
            scroll,
            options: None,
            band: None,
            class: None,
            selected: Selected::Nothing,
        }
    }

    pub fn with_options(self, options: &'a GridOptions) -> Self {
        Self {
            options: Some(options),
            ..self
        }
    }

    /// Names the rows, so that each keeps its elements when their order changes, and tells
    /// headings from other rows.
    pub fn with_bands(self, band: &'a dyn Fn(usize) -> GridBand) -> Self {
        Self {
            band: Some(band),
            ..self
        }
    }

    pub fn with_row_class(self, class: &'a dyn Fn(usize) -> Option<String>) -> Self {
        Self {
            class: Some(class),
            ..self
        }
    }

    pub fn with_selected_rows(self, selected: &'a dyn Fn(usize) -> bool) -> Self {
        Self {
            selected: Selected::Rows(selected),
            ..self
        }
    }

    pub fn with_selected_cells(self, selected: &'a dyn Fn(usize, usize) -> bool) -> Self {
        Self {
            selected: Selected::Cells(selected),
            ..self
        }
    }

    pub fn view<State, Action, OA>(
        self,
        cell: impl Fn(usize, usize) -> GridView<State, Action>,
        on_event: impl Fn(&mut State, GridEvent) -> OA + 'static,
    ) -> GridView<State, Action>
    where
        State: 'static,
        Action: 'static,
        OA: OptionalAction<Action>,
    {
        let tell: Tell<State, Action> =
            Rc::new(move |state: &mut State, event| on_event(state, event).action());
        let columns = self.spec.columns.len();
        let row = |shape: RowShape| {
            rows::assemble(&shape, (0..columns).map(|col| cell(shape.row, col)), &tell)
        };
        self.frame(row, &tell)
    }

    /// As [`Self::view`], but a row is only built anew when it or one of its cells is another.
    pub fn view_cells<State, Action, C>(
        self,
        cell: impl Fn(usize, usize) -> C,
        on_event: fn(&mut State, GridEvent) -> Option<Action>,
    ) -> GridView<State, Action>
    where
        State: 'static,
        Action: 'static,
        C: GridCell<State, Action>,
    {
        let tell: Tell<State, Action> = Rc::new(on_event);
        let columns = self.spec.columns.len();
        let row = |shape: RowShape| {
            let cells = (0..columns).map(|col| cell(shape.row, col)).collect();
            let row = MemoRow {
                shape,
                cells,
                on_event,
            };
            Box::new(memoize(row, MemoRow::view)) as GridView<State, Action>
        };
        self.frame(row, &tell)
    }

    /// Has the wheel scroll this grid's `view`, and in a table the keys too, for which it takes
    /// the focus. `scrolled` gets how much of the rows lies above then. Past the first and the last
    /// row both go on to what is around the grid.
    pub fn with_scrolling<State: 'static, Action: 'static>(
        self,
        view: GridView<State, Action>,
        scrolled: impl Fn(&mut State, f32) + 'static,
    ) -> GridView<State, Action> {
        let (scroll, most) = (self.scroll, self.spec.max_scroll(self.rows, self.height));
        let row = self.spec.row_height;
        let page = (self.height - row).max(row);
        let go = Rc::new(move |state: &mut State, to: f32| {
            let to = to.clamp(0.0, most);
            let goes = to != scroll;
            if goes {
                scrolled(state, to);
            }
            goes
        });
        let by_key = Rc::clone(&go);
        let view = on_wheel(view, move |state: &mut State, wheel: WheelEvent| {
            if go(state, scroll + wheel.delta.1) {
                wheel.prevent_default();
            }
        });
        let has_cells = self.options.is_some_and(|options| options.focus.is_some());
        if has_cells || most == 0.0 {
            return Box::new(view);
        }
        Box::new(on_key(view, move |state: &mut State, event: KeyEvent| {
            let to = match event.key {
                _ if event.is_shortcut() || event.prop.default_prevented() => return,
                Key::Named(NamedKey::ArrowDown) => scroll + row,
                Key::Named(NamedKey::ArrowUp) => scroll - row,
                Key::Named(NamedKey::PageDown) => scroll + page,
                Key::Named(NamedKey::PageUp) => scroll - page,
                Key::Named(NamedKey::Home) => 0.0,
                Key::Named(NamedKey::End) => most,
                _ => return,
            };
            if by_key(state, to) {
                event.prevent_default();
            }
        }))
    }

    fn frame<State: 'static, Action: 'static>(
        self,
        row: impl Fn(RowShape) -> GridView<State, Action>,
        tell: &Tell<State, Action>,
    ) -> GridView<State, Action> {
        let Self {
            spec,
            rows: count,
            height,
            scroll,
            ..
        } = self;
        let plain = GridOptions::default();
        let options = self.options.unwrap_or(&plain);
        let width = spec.total_width();
        let page = (height / spec.row_height.max(1.0)) as usize;
        let keys = CellKeys {
            ways: GridNavigation::new(count, spec.columns.len()).with_page(page),
            selection: options.selection,
            sorts: !options.fixed_order,
        };
        let stop = options.focus.map(|focus| {
            let cell = keys.ways.nearest(focus);
            let in_sight = cell.row.is_none_or(|row| spec.shows(row, height, scroll));
            Stop { cell, in_sight }
        });

        // The row with the focus stays, however far it is scrolled away.
        let drawn = spec.window(count, height, scroll).range();
        let focused = stop.and_then(|stop| stop.cell.row);
        let column = stop.map_or(0, |stop| stop.cell.col);
        let is_tree = options.tree.is_some() || !options.group_keys.is_empty();
        let above = focused.filter(|row| *row < drawn.start);
        let below = focused.filter(|row| *row >= drawn.end);
        let columns: Rc<[(f32, f32)]> = (0..spec.columns.len())
            .map(|col| (spec.col_x(col), spec.columns[col].width))
            .collect();
        let rows: Keyed<RowKey, GridView<State, Action>> = above
            .into_iter()
            .chain(drawn)
            .chain(below)
            .map(|at| {
                let extra = self.class.and_then(|class| class(at));
                let stop = stop.map(|stop| Some(stop).filter(|stop| stop.cell.row == Some(at)));
                let mut level = options.group_keys.len();
                let mut in_tree = None;
                let key = match self.band.map_or(GridBand::Row(at), |band| band(at)) {
                    GridBand::Heading(heading) => {
                        let key = RowKey::Heading(heading.key.clone());
                        let keys = stop.map(|stop| (keys, stop));
                        let place = (at, GridFocus::at(Some(at), column));
                        return (key, heading::row(spec, place, heading, keys, extra, tell));
                    },
                    GridBand::Row(row) => RowKey::Row(row),
                    GridBand::Id(id) => RowKey::Id(id),
                    GridBand::Branch(branch) => {
                        level = branch.level;
                        in_tree = options.tree.map(|column| {
                            let has_keys = stop.is_some_and(|stop| stop.is_some());
                            let branch = Branch {
                                level,
                                expanded: branch.expanded,
                                place: branch.place,
                                parent: has_keys.then(|| self.above(at, level)).flatten(),
                            };
                            (column, branch)
                        });
                        RowKey::Id(branch.key)
                    },
                };
                let shape = RowShape {
                    row: at,
                    height: spec.row_height,
                    width,
                    columns: Rc::clone(&columns),
                    extra,
                    level,
                    in_tree,
                    names: options.row_header,
                    selected: match self.selected {
                        Selected::Nothing => RowSelected::Unsaid,
                        Selected::Rows(selected) => RowSelected::Row(selected(at)),
                        Selected::Cells(selected) => {
                            let cells = (0..spec.columns.len()).map(|col| selected(at, col));
                            RowSelected::Cells(cells.collect())
                        },
                    },
                    keys: stop.map(|stop| (keys, stop)),
                };
                (key, row(shape))
            })
            .collect();

        let strip = placed_with(
            Placement::new(0.0, -scroll),
            format!("width: {width}px; height: 0px;"),
            rows,
        );
        let body = el::<_, State, Action>("div", strip.attr("class", "grid-rows"))
            .attr("class", "grid-body")
            .attr(
                "style",
                format!(
                    "position: relative; overflow-x: hidden; overflow-y: hidden; width: {width}px; height: {height}px;"
                ),
            );
        let header = header::row(spec, options, stop.map(|stop| (keys, stop)), tell);
        let role = match stop {
            None => "table",
            Some(_) if is_tree => "treegrid",
            Some(_) => "grid",
        };
        let mut grid = el::<_, State, Action>("div", (header, body))
            .attr("class", "grid")
            .attr("role", role)
            .attr("aria-rowcount", (count + 1).to_string())
            .attr("aria-colcount", spec.columns.len().to_string())
            .attr("style", format!("display: block; width: {width}px;"));
        if options.selection.takes_several() && stop.is_some() {
            grid = grid.attr("aria-multiselectable", "true");
        }
        if let Some(label) = &options.label {
            grid = grid.attr("aria-label", label.clone());
        }
        Box::new(grid)
    }

    /// The row of the tree that a row at this level lies under.
    fn above(&self, row: usize, level: usize) -> Option<usize> {
        let band = self.band?;
        (0..row).rev().find(|above| match band(*above) {
            GridBand::Branch(branch) => branch.level < level,
            GridBand::Row(_) | GridBand::Id(_) | GridBand::Heading(_) => false,
        })
    }
}

/// A table to read. Its headers sort it.
pub fn data_grid<State, Action>(
    spec: &GridSpec,
    total_rows: usize,
    viewport_height: f32,
    scroll: f32,
    cell: impl Fn(usize, usize) -> GridView<State, Action>,
    on_header_click: impl Fn(&mut State, usize) + 'static,
    row_class: impl Fn(usize) -> Option<String>,
) -> GridView<State, Action>
where
    State: 'static,
    Action: 'static,
{
    DataGrid::new(spec, total_rows, viewport_height, scroll)
        .with_row_class(&row_class)
        .view(cell, move |state: &mut State, GridEvent { at, act }| {
            if matches!(act, GridAct::Sort(_)) {
                on_header_click(state, at.col);
            }
        })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod pattern_tests;
