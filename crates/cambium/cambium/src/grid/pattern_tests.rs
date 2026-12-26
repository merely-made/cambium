//! The grid, treegrid and table patterns of the ARIA practices.
use std::cell::RefCell;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use sprigging::GridColumn;

use super::*;
use crate::{GenetAppRunner, Key, KeyEvent, NamedKey, PointerClick, SelectedItems, button};

mod selecting;
mod tables;
mod trees;

const ROWS: usize = 20;
const HEIGHT: f32 = 120.0;

fn spec() -> GridSpec {
    GridSpec {
        columns: vec![
            GridColumn::new("Name", 120.0),
            GridColumn::new("Link", 80.0),
            GridColumn::new("Amount", 160.0),
        ],
        row_height: 24.0,
        header_height: 28.0,
        overscan: 1,
    }
}

/// A grid between two buttons. In each row are a name, a cell that is only a button, and one
/// with words and two buttons.
#[derive(Default)]
struct Sheet {
    at: Option<GridFocus>,
    scroll: f32,
    selection: GridSelection,
    selected: SelectedItems<usize>,
    /// How many of the rows are gone.
    gone: usize,
    fixed_order: bool,
    /// Rows 0 and 3 are headings, and whether each is open.
    headings: Option<[bool; 2]>,
    said: Vec<GridAct>,
    pressed: Vec<String>,
}

impl Sheet {
    fn grid() -> Self {
        Self {
            at: Some(GridFocus::default()),
            ..Self::default()
        }
    }

    fn answer(&mut self, GridEvent { at, act }: GridEvent) {
        if self.at.is_some() {
            self.at = Some(at);
        }
        if let Some(row) = at.row {
            self.scroll = spec().scroll_to_show(row, HEIGHT, self.scroll);
        }
        self.said.push(act);
        match (act, at.row) {
            (GridAct::Select(GridPart::All, _), _) => self.selected.select_all(0..ROWS),
            (GridAct::Select(GridPart::Row, how), Some(row)) => {
                self.selected.select(how, row, 0..ROWS);
            },
            (GridAct::Fold, Some(row)) => {
                let headings = self.headings.as_mut().unwrap();
                headings[row / 3] ^= true;
            },
            _ => {},
        }
    }
}

type Child = GridView<Sheet, ()>;
type Runner = GenetAppRunner<Sheet, fn(&Sheet) -> Child, Child>;

fn page(sheet: &Sheet) -> Child {
    let press = |name: String| {
        let said = name.clone();
        button(name, move |sheet: &mut Sheet, _| {
            sheet.pressed.push(said.clone());
        })
    };
    let options = GridOptions {
        sorted: Some((0, true)),
        focus: sheet.at,
        label: Some("Costs".into()),
        selection: sheet.selection,
        row_header: Some(0),
        fixed_order: sheet.fixed_order,
        group_keys: sheet.headings.map_or(Vec::new(), |_| vec![(2, false)]),
        ..GridOptions::default()
    };
    let selected = |row| sheet.selected.has(&row);
    let selected_cells = |row, col| (row, col) == (1, 1);
    let bands = |row| match sheet.headings {
        Some(open) if row == 0 || row == 3 => GridBand::Heading(GridHeading {
            key: format!("group {row}"),
            label: format!("Group {row}"),
            count: 2,
            level: 0,
            expanded: open[row / 3],
        }),
        _ => GridBand::Row(row),
    };
    let spec = spec();
    let grid = DataGrid::new(&spec, ROWS - sheet.gone, HEIGHT, sheet.scroll)
        .with_options(&options)
        .with_bands(&bands);
    let grid = match sheet.selection {
        GridSelection::Nothing => grid,
        GridSelection::Cells => grid.with_selected_cells(&selected_cells),
        GridSelection::Row | GridSelection::Rows => grid.with_selected_rows(&selected),
    };
    let grid = grid.view(
        |row, col| match col {
            0 => Box::new(el("span", format!("Row {row}"))),
            1 => Box::new(el("span", press(format!("Open {row}")))),
            _ => {
                let buttons = (press(format!("Less {row}")), press(format!("More {row}")));
                Box::new(el("div", (el("span", "12"), buttons)))
            },
        },
        Sheet::answer,
    );
    Box::new(el(
        "main",
        (press("Before".into()), grid, press("After".into())),
    ))
}

fn runner(sheet: Sheet) -> Runner {
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = Runner::new(dom, page, sheet);
    let before = named(&runner, "Before");
    runner.set_focus(Some(before));
    runner
}

fn attr(runner: &Runner, node: NodeId, name: &str) -> Option<String> {
    let dom = runner.dom();
    let dom = dom.borrow();
    dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
        .map(str::to_owned)
}

fn text(runner: &Runner, node: NodeId) -> String {
    let dom = runner.dom();
    let dom = dom.borrow();
    let mut out = String::new();
    let mut left = vec![node];
    while let Some(node) = left.pop() {
        out.push_str(dom.text(node).unwrap_or_default());
        let mut children: Vec<_> = dom.dom_children(node).collect();
        children.reverse();
        left.extend(children);
    }
    out
}

fn all(runner: &Runner, wanted: impl Fn(&Runner, NodeId) -> bool) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut left = vec![runner.root()];
    while let Some(node) = left.pop() {
        if wanted(runner, node) {
            found.push(node);
        }
        let mut children: Vec<_> = runner.dom().borrow().dom_children(node).collect();
        children.reverse();
        left.extend(children);
    }
    found
}

fn with(runner: &Runner, name: &str, value: &str) -> Vec<NodeId> {
    all(runner, |runner, node| {
        attr(runner, node, name).as_deref() == Some(value)
    })
}

/// The button with this name.
fn named(runner: &Runner, name: &str) -> NodeId {
    let is_button = |runner: &Runner, node| {
        let dom = runner.dom();
        let dom = dom.borrow();
        dom.element_name(node)
            .is_some_and(|it| &*it.local == "button")
            && text(runner, node) == name
    };
    all(runner, is_button)[0]
}

fn event(name: &str) -> KeyEvent {
    let mut mods = Modifiers::default();
    let mut name = name;
    while let Some((modifier, rest)) = name.split_once('+') {
        match modifier {
            "Ctrl" => mods.ctrl = true,
            "Shift" => mods.shift = true,
            "Alt" => mods.alt = true,
            _ => mods.meta = true,
        }
        name = rest;
    }
    let key = match name {
        "Down" => NamedKey::ArrowDown,
        "Up" => NamedKey::ArrowUp,
        "Left" => NamedKey::ArrowLeft,
        "Right" => NamedKey::ArrowRight,
        "Home" => NamedKey::Home,
        "End" => NamedKey::End,
        "PageDown" => NamedKey::PageDown,
        "PageUp" => NamedKey::PageUp,
        "Enter" => NamedKey::Enter,
        "Space" => NamedKey::Space,
        "Escape" => NamedKey::Escape,
        "F2" => NamedKey::F2,
        letter => return KeyEvent::with_mods(Key::Character(letter.into()), mods),
    };
    KeyEvent::with_mods(Key::Named(key), mods)
}

fn press(runner: &mut Runner, keys: &str) {
    for key in keys.split_whitespace() {
        match key {
            "Tab" => runner.focus_traverse(true),
            "Shift+Tab" => runner.focus_traverse(false),
            _ => {
                runner.dispatch_key(event(key));
            },
        }
    }
}

fn click(runner: &mut Runner, node: NodeId, mods: Modifiers) {
    runner.dispatch_click(node, PointerClick::at((1.0, 1.0)).with_modifiers(mods));
}

/// The cell around the focus, by the numbers that it and its row are published with, and what
/// has the focus in it.
fn place(runner: &Runner) -> Option<((usize, usize), String)> {
    let focus = runner.focus()?;
    let up = |node| runner.dom().borrow().parent(node);
    let around: Vec<_> = std::iter::successors(Some(focus), |node| up(*node)).collect();
    let number = |name| {
        let found = around.iter().find_map(|node| attr(runner, *node, name));
        found.and_then(|number| number.parse().ok())
    };
    let cell = (number("aria-rowindex")?, number("aria-colindex")?);
    let what = attr(runner, focus, "role").unwrap_or_else(|| text(runner, focus));
    Some((cell, what))
}

/// What Tab stops at from the button before the grid to the one after it.
fn stops(runner: &Runner) -> usize {
    runner.tab_stops().len() - 2
}

#[test]
fn grid_keys() {
    use GridAct::{Go, Open, Sort};
    let sort = Sort(Modifiers::default());
    // Keys from the first header on: the place by its numbers, and what the app heard last.
    let cases: &[(&str, (usize, usize), Option<GridAct>)] = &[
        ("", (1, 1), None),
        ("Down", (2, 1), Some(Go)),
        ("Right", (1, 2), Some(Go)),
        ("Right Right", (1, 3), Some(Go)),
        ("Right Right Left", (1, 2), Some(Go)),
        ("Down Down Down Up", (3, 1), Some(Go)),
        ("Down Up", (1, 1), Some(Go)),
        ("End", (1, 3), Some(Go)),
        ("Down End", (2, 3), Some(Go)),
        ("Down End Home", (2, 1), Some(Go)),
        ("Ctrl+End", (21, 3), Some(Go)),
        ("Ctrl+End Ctrl+Home", (1, 1), Some(Go)),
        ("PageDown", (6, 1), Some(Go)),
        ("PageDown PageDown", (11, 1), Some(Go)),
        ("PageDown PageDown PageUp", (6, 1), Some(Go)),
        ("Down Down PageUp", (2, 1), Some(Go)),
        // At an edge there is nothing to tell.
        ("Up", (1, 1), None),
        ("Left", (1, 1), None),
        ("PageUp", (1, 1), None),
        ("Enter", (1, 1), Some(sort)),
        ("Space", (1, 1), Some(sort)),
        ("Down Enter", (2, 1), Some(Open)),
        // Without a selection, Space is not a key of the grid.
        ("Down Space", (2, 1), Some(Go)),
        // Shortcuts are for the app.
        ("Alt+Down", (1, 1), None),
        ("Meta+Right", (1, 1), None),
        ("Ctrl+Down", (1, 1), None),
    ];
    for (keys, at, told) in cases {
        let mut runner = runner(Sheet::grid());
        press(&mut runner, "Tab");
        press(&mut runner, keys);
        let (cell, _) = place(&runner).expect("the focus is in the grid");
        assert_eq!(cell, *at, "{keys}");
        assert_eq!(runner.state().said.last(), told.as_ref(), "{keys}");
        assert_eq!(stops(&runner), 1, "{keys}");
        press(&mut runner, "Tab");
        assert_eq!(runner.focus(), Some(named(&runner, "After")), "{keys}");
        press(&mut runner, "Shift+Tab");
        assert_eq!(place(&runner).unwrap().0, *at, "{keys}: back to the cell");
    }
}

#[test]
fn grid_keys_at_the_edges_go_no_further() {
    let mut runner = runner(Sheet::grid());
    press(&mut runner, "Tab");
    for key in ["Up", "Left", "Home", "PageUp", "Ctrl+Home"] {
        let outcome = {
            runner.dispatch_key(event(key));
            runner.outcome()
        };
        assert!(outcome.was_taken(), "{key} would scroll what is around");
    }
    assert!(runner.state().said.is_empty());
}

#[test]
fn grid_cells_with_controls() {
    // Where the keys lead, what has the focus there, and what was pressed.
    let cases: &[(&str, (usize, usize), &str, &[&str])] = &[
        // A cell that is only a button hands its focus on, and the grid's keys go on.
        ("Down Right", (2, 2), "Open 0", &[]),
        ("Down Right Down", (3, 2), "Open 1", &[]),
        ("Down Right Left", (2, 1), "rowheader", &[]),
        ("Down Right Enter", (2, 2), "Open 0", &["Open 0"]),
        ("Down Right Space", (2, 2), "Open 0", &["Open 0"]),
        (
            "Down Right Enter Down Enter",
            (3, 2),
            "Open 1",
            &["Open 0", "Open 1"],
        ),
        // Any other cell keeps it until someone goes in.
        ("Down End", (2, 3), "gridcell", &[]),
        ("Down End Enter", (2, 3), "Less 0", &[]),
        ("Down End F2", (2, 3), "Less 0", &[]),
        ("Down End Enter Enter", (2, 3), "Less 0", &["Less 0"]),
        ("Down End Enter Down", (2, 3), "Less 0", &[]),
        ("Down End Enter Tab", (2, 3), "More 0", &[]),
        ("Down End Enter Tab Shift+Tab", (2, 3), "Less 0", &[]),
        ("Down End Enter Tab Escape", (2, 3), "gridcell", &[]),
        ("Down End Enter Escape Down", (3, 3), "gridcell", &[]),
    ];
    for (keys, at, what, pressed) in cases {
        let mut runner = runner(Sheet::grid());
        press(&mut runner, "Tab");
        press(&mut runner, keys);
        let (cell, focus) = place(&runner).unwrap();
        assert_eq!((cell, focus.as_str()), (*at, *what), "{keys}");
        assert_eq!(runner.state().pressed, *pressed, "{keys}");
    }
    let mut runner = runner(Sheet::grid());
    press(&mut runner, "Tab Down End Enter Tab Tab");
    assert_eq!(runner.focus(), Some(named(&runner, "After")));
    press(&mut runner, "Shift+Tab");
    let (cell, focus) = place(&runner).unwrap();
    assert_eq!((cell, focus.as_str()), ((2, 3), "gridcell"), "closed again");
}

#[test]
fn a_press_brings_the_focus_and_the_app_hears_where() {
    let mut runner = runner(Sheet::grid());
    let cells = with(&runner, "role", "gridcell");
    click(&mut runner, cells[3], Modifiers::default());
    assert_eq!(place(&runner).unwrap().0, (3, 3));
    assert_eq!(runner.state().at, Some(GridFocus::at(Some(1), 2)));
    assert_eq!(runner.state().said, [GridAct::Go]);
    // On a control in a cell that is not the stop yet.
    let more = named(&runner, "More 2");
    click(&mut runner, more, Modifiers::default());
    assert_eq!(place(&runner).unwrap(), ((4, 3), "More 2".into()));
    assert_eq!(runner.state().at, Some(GridFocus::at(Some(2), 2)));
    assert_eq!(runner.state().pressed, ["More 2"]);
    assert_eq!(stops(&runner), 3, "the cell and its two buttons");
    press(&mut runner, "Escape Up");
    assert_eq!(place(&runner).unwrap(), ((3, 3), "gridcell".into()));
    let header = with(&runner, "role", "columnheader")[1];
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    click(&mut runner, header, shift);
    assert_eq!(runner.state().said.last(), Some(&GridAct::Sort(shift)));
    assert_eq!(place(&runner).unwrap().0, (1, 2));
}

#[test]
fn the_focused_row_stays_when_it_is_scrolled_away() {
    let mut runner = runner(Sheet::grid());
    press(&mut runner, "Tab Down Down");
    let cell = runner.focus();
    runner.update(|sheet| sheet.scroll = 240.0);
    assert_eq!(runner.focus(), cell);
    let rows = with(&runner, "role", "row");
    let numbers = rows.iter().map(|row| attr(&runner, *row, "aria-rowindex"));
    let numbers: Vec<_> = numbers.flatten().collect();
    let shown = ["1", "3", "11", "12", "13", "14", "15", "16", "17", "18"];
    assert_eq!(numbers[..9], shown[..9]);
    // A key goes on from there, and Tab comes back there.
    press(&mut runner, "Shift+Tab");
    runner.update(|sheet| sheet.said.clear());
    press(&mut runner, "Tab");
    assert_eq!(place(&runner).unwrap().0, (3, 1));
    assert_eq!(runner.state().said, [GridAct::Go], "so the app shows it");
    assert_eq!(runner.state().scroll, 24.0);
    press(&mut runner, "Down");
    assert_eq!(place(&runner).unwrap().0, (4, 1));
}

#[test]
fn the_focus_stays_in_a_grid_whose_rows_go() {
    let mut runner = runner(Sheet::grid());
    press(&mut runner, "Tab Ctrl+End");
    assert_eq!(place(&runner).unwrap().0, (21, 3));
    runner.update(|sheet| {
        sheet.gone = 15;
        sheet.said.clear();
    });
    assert_eq!(
        place(&runner).unwrap().0,
        (6, 3),
        "on the last row there is"
    );
    assert_eq!(runner.state().at, Some(GridFocus::at(Some(4), 2)));
    assert_eq!(runner.state().scroll, 96.0, "and the app shows it");
    runner.update(|sheet| sheet.gone = ROWS);
    assert_eq!(place(&runner).unwrap().0, (1, 3), "on the header");
    // An app can also ask for a cell.
    let mut asked = GridFocus::at(Some(7), 0);
    asked.requested = true;
    runner.update(|sheet| {
        sheet.gone = 0;
        sheet.at = Some(asked);
    });
    assert_eq!(place(&runner).unwrap().0, (9, 1));
}

#[test]
fn grid_attributes() {
    let runner = runner(Sheet::grid());
    let grid = with(&runner, "role", "grid")[0];
    for (name, value) in [
        ("aria-label", "Costs"),
        ("aria-rowcount", "21"),
        ("aria-colcount", "3"),
    ] {
        assert_eq!(attr(&runner, grid, name).as_deref(), Some(value), "{name}");
    }
    let headers = with(&runner, "role", "columnheader");
    let sorts = headers.iter().map(|node| attr(&runner, *node, "aria-sort"));
    let sorts: Vec<_> = sorts.flatten().collect();
    assert_eq!(sorts, ["descending", "none", "none"]);
    assert!(with(&runner, "aria-selected", "false").is_empty());
    assert!(with(&runner, "aria-level", "1").is_empty());
    assert_eq!(with(&runner, "tabindex", "0"), [headers[0]]);
}
