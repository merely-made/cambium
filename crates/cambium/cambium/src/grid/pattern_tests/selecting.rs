use super::*;

#[test]
fn grid_rows_are_selected() {
    let cases: &[(GridSelection, &str, &[usize])] = &[
        (GridSelection::Row, "Down Space", &[0]),
        (GridSelection::Row, "Down Space Down Space", &[1]),
        (GridSelection::Row, "Down Space Shift+Down", &[0]),
        (GridSelection::Row, "Down Ctrl+a", &[]),
        (GridSelection::Rows, "Down Space Down Space", &[0, 1]),
        (GridSelection::Rows, "Down Space Space", &[]),
        (
            GridSelection::Rows,
            "Down Ctrl+Space Down Ctrl+Space",
            &[0, 1],
        ),
        (
            GridSelection::Rows,
            "Down Space Down Down Shift+Space",
            &[0, 1, 2],
        ),
        (
            GridSelection::Rows,
            "Down Space Shift+Down Shift+Down",
            &[0, 1, 2],
        ),
        (
            GridSelection::Rows,
            "Down Space Shift+Down Shift+Down Shift+Up",
            &[0, 1],
        ),
        (GridSelection::Rows, "Down Shift+Right", &[]),
        (
            GridSelection::Rows,
            "Down Space Shift+PageDown",
            &[0, 1, 2, 3, 4, 5],
        ),
        // The button in the cell keeps Space for itself.
        (GridSelection::Rows, "Down Right Space Down", &[]),
    ];
    for (selection, keys, selected) in cases {
        let mut runner = runner(Sheet {
            selection: *selection,
            ..Sheet::grid()
        });
        press(&mut runner, "Tab");
        press(&mut runner, keys);
        let have: Vec<_> = runner.state().selected.ids().copied().collect();
        assert_eq!(have, *selected, "{selection:?}: {keys}");
        let rows = with(&runner, "role", "row");
        for row in &rows[1..] {
            let number: usize = attr(&runner, *row, "data-row").unwrap().parse().unwrap();
            let says = attr(&runner, *row, "aria-selected");
            let is = selected.contains(&number);
            assert_eq!(says, Some(is.to_string()), "{selection:?}: {keys}");
            let class = attr(&runner, *row, "class").unwrap();
            assert_eq!(class.contains("grid-row-selected"), is);
        }
        let grid = with(&runner, "role", "grid")[0];
        let several = (*selection == GridSelection::Rows).then(|| "true".to_owned());
        assert_eq!(attr(&runner, grid, "aria-multiselectable"), several);
    }
    let mut runner = runner(Sheet {
        selection: GridSelection::Rows,
        ..Sheet::grid()
    });
    press(&mut runner, "Tab Down Ctrl+a");
    assert_eq!(runner.state().selected.ids().len(), ROWS);
}

#[test]
fn grid_cells_are_selected() {
    use GridPart::{All, Cell, Column, Row};
    use Pick::{Only, Through, Toggle};
    let cases = [
        ("Space", Cell, Toggle),
        ("Shift+Space", Row, Only),
        ("Ctrl+Space", Column, Only),
        ("Ctrl+a", All, Only),
        ("Meta+a", All, Only),
        ("Shift+Down", Cell, Through),
        ("Shift+Right", Cell, Through),
    ];
    for (key, part, how) in cases {
        let mut runner = runner(Sheet {
            selection: GridSelection::Cells,
            ..Sheet::grid()
        });
        press(&mut runner, "Tab Down");
        press(&mut runner, key);
        let told = runner.state().said.last();
        assert_eq!(told, Some(&GridAct::Select(part, how)), "{key}");
        let cell = named(&runner, "Open 1");
        let cell = runner.dom().borrow().parent(cell).unwrap();
        let cell = runner.dom().borrow().parent(cell).unwrap();
        assert_eq!(
            attr(&runner, cell, "aria-selected").as_deref(),
            Some("true")
        );
        assert_eq!(with(&runner, "aria-selected", "true"), [cell]);
        let others = with(&runner, "role", "gridcell").len() - 1;
        let unselected = with(&runner, "aria-selected", "false");
        assert_eq!(
            unselected.len(),
            others + others.div_ceil(2),
            "and those of names"
        );
    }
}

#[test]
fn grid_rows_are_selected_by_the_pointer() {
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let plain = Modifiers::default();
    let cases: &[(GridSelection, &[(usize, Modifiers)], &[usize])] = &[
        (GridSelection::Row, &[(0, plain), (2, plain)], &[2]),
        (GridSelection::Row, &[(0, plain), (2, ctrl)], &[2]),
        (GridSelection::Rows, &[(0, plain), (2, plain)], &[2]),
        (GridSelection::Rows, &[(0, plain), (2, ctrl)], &[0, 2]),
        (
            GridSelection::Rows,
            &[(0, plain), (2, ctrl), (0, ctrl)],
            &[2],
        ),
        (GridSelection::Rows, &[(1, plain), (3, shift)], &[1, 2, 3]),
        (
            GridSelection::Rows,
            &[(1, plain), (3, shift), (0, shift)],
            &[0, 1],
        ),
        (GridSelection::Nothing, &[(1, plain)], &[]),
    ];
    let mut press = runner(Sheet {
        selection: GridSelection::Rows,
        ..Sheet::grid()
    });
    let button = named(&press, "More 1");
    click(&mut press, button, plain);
    assert_eq!(press.state().pressed, ["More 1"]);
    assert_eq!(
        press.state().selected.ids().len(),
        0,
        "a button's press is its own"
    );
    for (selection, clicks, selected) in cases {
        let mut runner = runner(Sheet {
            selection: *selection,
            ..Sheet::grid()
        });
        for (row, mods) in *clicks {
            let name = with(&runner, "role", "rowheader")[*row];
            click(&mut runner, name, *mods);
            assert_eq!(place(&runner).unwrap().0, (row + 2, 1));
        }
        let have: Vec<_> = runner.state().selected.ids().copied().collect();
        assert_eq!(have, *selected, "{selection:?}: {clicks:?}");
    }
}
