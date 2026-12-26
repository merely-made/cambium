use super::*;

#[test]
fn table_with_sort_buttons() {
    let mut runner = runner(Sheet::default());
    let count = |runner: &Runner, role| with(runner, "role", role).len();
    assert_eq!((count(&runner, "table"), count(&runner, "grid")), (1, 0));
    assert_eq!(count(&runner, "columnheader"), 3);
    assert_eq!(count(&runner, "gridcell"), 0);
    let rows = count(&runner, "row") - 1;
    assert_eq!(
        (count(&runner, "cell"), count(&runner, "rowheader")),
        (2 * rows, rows)
    );
    // Tab goes through its header, and then through the buttons in its cells.
    press(&mut runner, "Tab Tab");
    assert_eq!(place(&runner).unwrap(), ((1, 2), "button".into()));
    assert_eq!(text(&runner, runner.focus().unwrap()), "Link");
    press(&mut runner, "Enter Shift+Space Down");
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let sorts = [GridAct::Sort(Modifiers::default()), GridAct::Sort(shift)];
    assert_eq!(runner.state().said, sorts);
    assert_eq!(place(&runner).unwrap().0, (1, 2), "arrows are not its keys");
    press(&mut runner, "Tab Tab");
    assert_eq!(runner.focus(), Some(named(&runner, "Open 0")));
    // A press on a header is told once, wherever it comes down.
    let header = with(&runner, "role", "columnheader")[0];
    let button = runner.dom().borrow().dom_children(header).next().unwrap();
    for pressed in [header, button] {
        runner.update(|sheet| sheet.said.clear());
        click(&mut runner, pressed, shift);
        assert_eq!(runner.state().said, [GridAct::Sort(shift)]);
    }
}

#[test]
fn table_in_a_fixed_order() {
    let mut runner = runner(Sheet {
        fixed_order: true,
        ..Sheet::default()
    });
    press(&mut runner, "Tab");
    assert_eq!(runner.focus(), Some(named(&runner, "Open 0")));
    let header = with(&runner, "role", "columnheader")[0];
    click(&mut runner, header, Modifiers::default());
    assert!(runner.state().said.is_empty());
}

#[test]
fn treegrid_keys() {
    // Whether each heading is open afterwards, and where the focus is.
    let cases: &[(&str, [bool; 2], (usize, usize))] = &[
        ("", [true, false], (2, 1)),
        ("Left", [false, false], (2, 1)),
        ("Left Left", [false, false], (2, 1)),
        ("Right", [true, false], (2, 1)),
        ("Enter", [false, false], (2, 1)),
        ("Space", [false, false], (2, 1)),
        ("Down Down Down Right", [true, true], (5, 1)),
        ("Down Down Down Space Space", [true, false], (5, 1)),
    ];
    for (keys, open, at) in cases {
        let mut runner = runner(Sheet {
            headings: Some([true, false]),
            ..Sheet::grid()
        });
        press(&mut runner, "Tab Down");
        press(&mut runner, keys);
        assert_eq!(runner.state().headings, Some(*open), "{keys}");
        assert_eq!(place(&runner).unwrap().0, *at, "{keys}");
        let focus = runner.focus().unwrap();
        assert_eq!(attr(&runner, focus, "role").as_deref(), Some("rowheader"));
        let heading = (at.0 - 2) / 3;
        let says = attr(&runner, focus, "aria-expanded");
        assert_eq!(says, Some(open[heading].to_string()), "{keys}");
    }
    // Someone keeps to their column on the way past a heading.
    let mut runner = runner(Sheet {
        headings: Some([true, true]),
        ..Sheet::grid()
    });
    press(&mut runner, "Tab End Down Down");
    assert_eq!(place(&runner).unwrap(), ((3, 3), "gridcell".into()));
}

#[test]
fn treegrid_attributes() {
    let sheet = |at| Sheet {
        headings: Some([true, false]),
        at,
        ..Sheet::default()
    };
    let runner_ = runner(sheet(Some(GridFocus::default())));
    let levels = |level| with(&runner_, "aria-level", level).len();
    let rows = with(&runner_, "role", "row").len() - 1;
    assert_eq!(with(&runner_, "role", "treegrid").len(), 1);
    assert_eq!((levels("1"), levels("2")), (2, rows - 2));
    let open = with(&runner_, "aria-expanded", "true");
    assert_eq!(
        attr(&runner_, open[0], "role").as_deref(),
        Some("rowheader")
    );
    assert_eq!(
        attr(&runner_, open[0], "aria-colspan").as_deref(),
        Some("3")
    );

    // In a table to read, the heading holds a button for it.
    let mut table = runner(sheet(None));
    let button = with(&table, "aria-expanded", "false")[0];
    assert_eq!(attr(&table, button, "role").as_deref(), Some("button"));
    table.set_focus(Some(button));
    press(&mut table, "Enter");
    assert_eq!(table.state().headings, Some([true, true]));
    click(&mut table, button, Modifiers::default());
    assert_eq!(table.state().headings, Some([true, false]));
}
