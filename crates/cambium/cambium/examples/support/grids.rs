//! Grids: rows to select with controls in their cells, rows under headings, and cells to select.
use cambium::{
    AnyView, Checked, DataGrid, GenetCtx, GenetElement, GridAct, GridBand, GridEvent, GridFocus,
    GridHeading, GridOptions, GridPart, GridSelection, GridView, Key, KeyEvent, NamedKey,
    SelectedItems, View, button, checkbox_with, clickable, el,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom as _;
use sprigging::{GridColumn, GridSpec};

use super::{CatalogRunner, assert_attr, attr, find_id, find_where};

type Cell = Box<dyn AnyView<Grids, (), GenetCtx, GenetElement>>;

const TASKS: [&str; 7] = [
    "Paint the shed",
    "Order seeds",
    "Mend the gate",
    "Call the vet",
    "Sharpen tools",
    "Clear the gutter",
    "Prune the vines",
];
const SEASONS: [(&str, [&str; 2]); 3] = [
    ("Spring", ["Sow", "Graft"]),
    ("Summer", ["Water", "Harvest"]),
    ("Winter", ["Mulch", "Plan"]),
];

pub struct Grids {
    at: GridFocus,
    scroll: f32,
    chosen: SelectedItems<usize>,
    done: [bool; 7],
    hours: [u32; 7],
    opened: Option<usize>,
    seasons_at: GridFocus,
    open: [bool; 3],
    sums_at: GridFocus,
    sum: (usize, usize),
}

impl Default for Grids {
    fn default() -> Self {
        let mut chosen = SelectedItems::default();
        chosen.select_all([1, 2]);
        Self {
            at: GridFocus::at(Some(1), 0),
            scroll: 0.0,
            chosen,
            done: [true, false, false, true, false, false, false],
            hours: [6, 1, 2, 1, 3, 2, 4],
            opened: None,
            seasons_at: GridFocus::at(Some(0), 0),
            open: [true, false, true],
            sums_at: GridFocus::at(Some(1), 1),
            sum: (1, 1),
        }
    }
}

const ROW: f32 = 30.0;

fn spec(columns: &[(&str, f32)]) -> GridSpec {
    let columns = columns.iter();
    GridSpec {
        columns: columns
            .map(|(title, width)| GridColumn::new(*title, *width))
            .collect(),
        row_height: ROW,
        header_height: ROW,
        overscan: 1,
    }
}

fn text(words: impl Into<String>) -> GridView<Grids, ()> {
    Box::new(el::<_, Grids, ()>("span", words.into()))
}

/// Each row can be selected, by the pointer and by Space. In its cells are a check box alone, a
/// link alone, and words with two buttons.
fn tasks(grids: &Grids) -> GridView<Grids, ()> {
    let spec = spec(&[
        ("Task", 140.0),
        ("Done", 60.0),
        ("Notes", 70.0),
        ("Hours", 120.0),
    ]);
    let height = 4.0 * ROW;
    let options = GridOptions {
        focus: Some(grids.at),
        label: Some("Tasks".into()),
        selection: GridSelection::Rows,
        row_header: Some(0),
        ..GridOptions::default()
    };
    let cell = |row: usize, col| -> Cell {
        let hours = move |name: &str, by: i32| {
            button(name.to_owned(), move |grids: &mut Grids, _| {
                grids.hours[row] = grids.hours[row].saturating_add_signed(by);
            })
            .attr("aria-label", format!("{name} hours for {}", TASKS[row]))
        };
        match col {
            0 => text(TASKS[row]),
            1 => {
                let done = Checked::from(grids.done[row]);
                let set = move |grids: &mut Grids, on| grids.done[row] = on;
                Box::new(checkbox_with(format!("{} is done", TASKS[row]), done, set))
            },
            2 => {
                let link = el::<_, Grids, ()>("span", "Notes").attr("role", "link");
                Box::new(clickable(
                    link.attr("class", "catalog-link"),
                    move |grids: &mut Grids, _| grids.opened = Some(row),
                ))
            },
            _ => {
                let words = el("span", grids.hours[row].to_string());
                let buttons = (hours("Less", -1), hours("More", 1));
                Box::new(el("div", (words, buttons)).attr("class", "catalog-cell"))
            },
        }
    };
    DataGrid::new(&spec, TASKS.len(), height, grids.scroll)
        .with_options(&options)
        .with_selected_rows(&|row| grids.chosen.has(&row))
        .view(cell, move |grids: &mut Grids, GridEvent { at, act }| {
            grids.at = at;
            if let Some(row) = at.row {
                let top = row as f32 * ROW;
                grids.scroll = grids.scroll.max(top + ROW - height).min(top);
            }
            match (act, at.row) {
                (GridAct::Select(GridPart::All, _), _) => {
                    grids.chosen.select_all(0..TASKS.len());
                },
                (GridAct::Select(_, how), Some(row)) => {
                    grids.chosen.select(how, row, 0..TASKS.len());
                },
                _ => {},
            }
        })
}

/// The rows of the seasons: a heading, and its work while it is open.
fn season_rows(open: [bool; 3]) -> Vec<(usize, Option<usize>)> {
    let season = |at: usize| {
        let work = (0..2).filter(move |_| open[at]).map(Some);
        std::iter::once(None)
            .chain(work)
            .map(move |work| (at, work))
    };
    (0..3).flat_map(season).collect()
}

fn seasons(grids: &Grids) -> GridView<Grids, ()> {
    let spec = spec(&[("Work", 140.0), ("Beds", 80.0)]);
    let rows = season_rows(grids.open);
    let options = GridOptions {
        group_keys: vec![(0, false)],
        focus: Some(grids.seasons_at),
        label: Some("Work by season".into()),
        ..GridOptions::default()
    };
    let bands = |row: usize| {
        let (season, work) = rows[row];
        let (name, works) = SEASONS[season];
        match work {
            Some(work) => GridBand::Id(works[work].into()),
            None => GridBand::Heading(GridHeading {
                key: name.into(),
                label: name.into(),
                count: works.len(),
                level: 0,
                expanded: grids.open[season],
            }),
        }
    };
    let cell = |row: usize, col| match (rows[row], col) {
        ((season, Some(work)), 0) => text(SEASONS[season].1[work]),
        ((season, _), _) => text((season + 2).to_string()),
    };
    DataGrid::new(&spec, rows.len(), 8.0 * ROW, 0.0)
        .with_options(&options)
        .with_bands(&bands)
        .view(cell, |grids: &mut Grids, GridEvent { at, act }| {
            grids.seasons_at = at;
            if let (GridAct::Fold, Some(row)) = (act, at.row) {
                let (season, _) = season_rows(grids.open)[row];
                grids.open[season] ^= true;
            }
        })
}

fn sums(grids: &Grids) -> GridView<Grids, ()> {
    let spec = spec(&[("May", 60.0), ("June", 60.0), ("July", 60.0)]);
    let options = GridOptions {
        focus: Some(grids.sums_at),
        label: Some("Rain".into()),
        selection: GridSelection::Cells,
        fixed_order: true,
        ..GridOptions::default()
    };
    DataGrid::new(&spec, 3, 3.0 * ROW, 0.0)
        .with_options(&options)
        .with_selected_cells(&|row, col| grids.sum == (row, col))
        .view(
            |row, col| text(format!("{} mm", 11 * row + 7 * col)),
            |grids: &mut Grids, GridEvent { at, act }| {
                grids.sums_at = at;
                if let (GridAct::Select(GridPart::Cell, _), Some(row)) = (act, at.row) {
                    grids.sum = (row, at.col);
                }
            },
        )
}

pub fn view(grids: &mut Grids) -> impl View<Grids, (), GenetCtx, Element = GenetElement> + use<> {
    let row = |id: &str, grid| {
        let row = el::<_, Grids, ()>("div", grid).attr("class", "catalog-row");
        row.attr("id", format!("catalog-grid-{id}"))
    };
    el(
        "section",
        (
            el::<_, Grids, ()>("h2", "Grids").attr("class", "catalog-label"),
            row("tasks", tasks(grids)),
            row("seasons", seasons(grids)),
            row("sums", sums(grids)),
        ),
    )
    .attr("id", "grids-section")
    .attr("class", "catalog-section")
}

fn words(dom: &ScriptedDom, node: NodeId) -> String {
    let own = dom.text(node).unwrap_or_default().to_owned();
    dom.dom_children(node)
        .fold(own, |all, child| all + &words(dom, child))
}

/// The first element with a role in here, whose words or name these are.
fn named(dom: &ScriptedDom, within: NodeId, role: &str, name: &str) -> NodeId {
    let found = find_where(dom, within, &|dom, node| {
        attr(dom, node, "role") == Some(role)
            && (attr(dom, node, "aria-label") == Some(name) || words(dom, node) == name)
    });
    found.unwrap_or_else(|| panic!("no {role} is called {name}"))
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    let root = find_id(dom, root, "grids-section");
    let tasks = named(dom, root, "grid", "Tasks");
    assert_attr(dom, tasks, "aria-multiselectable", "true");
    assert_attr(dom, tasks, "aria-rowcount", "8");
    let name = named(dom, tasks, "rowheader", "Order seeds");
    assert_attr(dom, name, "tabindex", "0");
    let seasons = named(dom, root, "treegrid", "Work by season");
    for (name, expanded) in [("Spring2 rows", "true"), ("Summer2 rows", "false")] {
        let heading = named(dom, seasons, "rowheader", name);
        assert_attr(dom, heading, "aria-expanded", expanded);
    }
    let sums = named(dom, root, "grid", "Rain");
    let sum = named(dom, sums, "gridcell", "18 mm");
    assert_attr(dom, sum, "aria-selected", "true");
}

pub fn run_interactions(runner: &mut CatalogRunner, grids: fn(&CatalogRunner) -> &Grids) {
    let root = find_id(&runner.dom().borrow(), runner.root(), "grids-section");
    let press = |runner: &mut CatalogRunner, keys: &[NamedKey]| {
        for key in keys {
            runner.dispatch_key(KeyEvent::new(Key::Named(*key)));
        }
    };
    let seeds = named(&runner.dom().borrow(), root, "rowheader", "Order seeds");
    runner.set_focus(Some(seeds));
    // Along the row: the check box, the link, and into the cell with two buttons.
    press(
        runner,
        &[NamedKey::Space, NamedKey::ArrowRight, NamedKey::Space],
    );
    assert!(!grids(runner).chosen.has(&1) && grids(runner).done[1]);
    press(runner, &[NamedKey::ArrowRight, NamedKey::Enter]);
    assert_eq!(grids(runner).opened, Some(1));
    press(runner, &[NamedKey::ArrowRight, NamedKey::Enter]);
    runner.focus_traverse(true);
    press(
        runner,
        &[NamedKey::Enter, NamedKey::Escape, NamedKey::ArrowDown],
    );
    assert_eq!(grids(runner).hours[1], 2);
    assert_eq!(grids(runner).at, GridFocus::at(Some(2), 3));

    let summer = named(&runner.dom().borrow(), root, "rowheader", "Summer2 rows");
    runner.set_focus(Some(summer));
    press(runner, &[NamedKey::ArrowRight, NamedKey::ArrowDown]);
    assert_eq!(grids(runner).open, [true; 3]);
    let water = named(&runner.dom().borrow(), root, "gridcell", "Water");
    assert_eq!(runner.focus(), Some(water));

    let sum = named(&runner.dom().borrow(), root, "gridcell", "18 mm");
    runner.set_focus(Some(sum));
    press(runner, &[NamedKey::ArrowDown, NamedKey::Space]);
    assert_eq!(grids(runner).sum, (2, 1));
}
