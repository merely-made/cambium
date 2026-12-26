use super::*;
use crate::tags::custom_leaf;
use crate::{DomHandle, GenetAppRunner, PointerClick};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use sprigging::GridColumn;
use std::cell::RefCell;
use std::rc::Rc;

fn spec() -> GridSpec {
    GridSpec {
        columns: vec![
            GridColumn::new("name", 120.0),
            GridColumn::new("value", 80.0),
            GridColumn::new("trend", 100.0),
        ],
        row_height: 24.0,
        header_height: 28.0,
        overscan: 2,
    }
}

struct GridState {
    scroll: f32,
    descending: bool,
    rows: usize,
}

fn view(state: &GridState) -> GridView<GridState, ()> {
    let rows = state.rows;
    let descending = state.descending;
    data_grid(
        &spec(),
        rows,
        300.0,
        state.scroll,
        move |r, c| {
            let i = if descending { rows - 1 - r } else { r };
            if c == 2 {
                Box::new(custom_leaf::<GridState, ()>(1000 + i as u64, 96, 16))
            } else {
                Box::new(el::<_, GridState, ()>("span", format!("r{i}c{c}")))
            }
        },
        |s: &mut GridState, _col| s.descending = !s.descending,
        |r| (r == 0).then(|| "grid-row-selected".to_string()),
    )
}

fn class_of(dom: &ScriptedDom, node: NodeId) -> String {
    dom.attribute(node, &Namespace::from(""), &LocalName::from("class"))
        .unwrap_or_default()
        .to_string()
}

fn find_all(dom: &ScriptedDom, node: NodeId, class: &str, out: &mut Vec<NodeId>) {
    if class_of(dom, node).split_whitespace().any(|c| c == class) {
        out.push(node);
    }
    for child in dom.dom_children(node) {
        find_all(dom, child, class, out);
    }
}

fn texts_under(dom: &ScriptedDom, node: NodeId, out: &mut String) {
    if let Some(t) = dom.text(node) {
        out.push_str(t);
    }
    for child in dom.dom_children(node) {
        texts_under(dom, child, out);
    }
}

#[test]
fn grid_virtualizes_rows_under_a_sticky_header() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        view,
        GridState {
            scroll: 0.0,
            descending: false,
            rows: 10_000,
        },
    );
    let root = runner.root();
    {
        let d = dom.borrow();
        let mut headers = Vec::new();
        find_all(&d, root, "grid-header-cell", &mut headers);
        assert_eq!(headers.len(), 3, "one header cell per column");
        let mut rows = Vec::new();
        find_all(&d, root, "grid-row", &mut rows);
        assert!(
            rows.len() < 25,
            "10k rows materialize a window, got {}",
            rows.len()
        );
        let mut selected = Vec::new();
        find_all(&d, root, "grid-row-selected", &mut selected);
        assert_eq!(selected.len(), 1, "row_class marks exactly row 0 selected");
        assert!(
            class_of(&d, selected[0]).contains("grid-row"),
            "hook appends to the zebra base"
        );
        let mut leaves = Vec::new();
        find_all(&d, root, "grid-cell", &mut leaves);
        assert_eq!(
            leaves.len(),
            rows.len() * 3,
            "three cells per materialized row"
        );
    }

    runner.update(|s| s.scroll = 4800.0);
    let d = dom.borrow();
    let mut rows = Vec::new();
    find_all(&d, root, "grid-row", &mut rows);
    assert!(rows.len() < 25, "window stays a sliver after scroll");
    let first_row_class = d
        .attribute(rows[0], &Namespace::from(""), &LocalName::from("data-row"))
        .unwrap_or_default();
    assert_eq!(
        first_row_class, "198",
        "window starts at scroll/24 minus overscan"
    );
    let mut text = String::new();
    texts_under(&d, rows[0], &mut text);
    assert!(
        text.contains("r198c0"),
        "cell content reflects the row: {text}"
    );
}

#[test]
fn a_window_shift_keeps_the_surviving_rows() {
    use layout_dom_api::{DomMutation, LayoutDomMut as _};
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        view,
        GridState {
            scroll: 240.0,
            descending: false,
            rows: 10_000,
        },
    );
    let root = runner.root();
    let rows_by_index = |d: &ScriptedDom| {
        let mut rows = Vec::new();
        find_all(d, root, "grid-row", &mut rows);
        rows.into_iter()
            .map(|node| {
                let index = d
                    .attribute(node, &Namespace::from(""), &LocalName::from("data-row"))
                    .unwrap_or_default()
                    .to_string();
                (index, node)
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    let before = rows_by_index(&dom.borrow());
    let mut existing = std::collections::HashSet::new();
    {
        let d = dom.borrow();
        let mut pending: Vec<_> = before.values().copied().collect();
        while let Some(node) = pending.pop() {
            existing.insert(node);
            pending.extend(d.dom_children(node));
        }
    }
    dom.borrow_mut().drain_mutations(&mut Vec::new());
    runner.update(|s| s.scroll = 264.0);
    let mut mutations = Vec::new();
    dom.borrow_mut().drain_mutations(&mut mutations);
    let after = rows_by_index(&dom.borrow());
    let kept: Vec<_> = before.keys().filter(|k| after.contains_key(*k)).collect();
    assert_eq!(
        kept.len(),
        before.len() - 1,
        "one row leaves, the rest stay"
    );
    for index in kept {
        assert_eq!(before[index], after[index], "row {index} kept its node");
    }
    let rewrites = mutations
        .iter()
        .filter(|m| match m {
            DomMutation::AttributeChanged { node, .. }
            | DomMutation::CharacterDataChanged { node } => existing.contains(node),
            _ => false,
        })
        .count();
    assert_eq!(rewrites, 0, "no surviving row is rewritten: {mutations:?}");
}

#[test]
fn header_click_flips_the_sort() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        view,
        GridState {
            scroll: 0.0,
            descending: false,
            rows: 100,
        },
    );
    let root = runner.root();
    let (header, first_row) = {
        let d = dom.borrow();
        let mut headers = Vec::new();
        find_all(&d, root, "grid-header-cell", &mut headers);
        let mut rows = Vec::new();
        find_all(&d, root, "grid-row", &mut rows);
        (headers[0], rows[0])
    };
    {
        let d = dom.borrow();
        let mut text = String::new();
        texts_under(&d, first_row, &mut text);
        assert!(text.contains("r0c0"), "ascending starts at row 0: {text}");
    }

    runner.dispatch_click(header, PointerClick::at((1.0, 1.0)));

    let d = dom.borrow();
    let mut rows = Vec::new();
    find_all(&d, root, "grid-row", &mut rows);
    let mut text = String::new();
    texts_under(&d, rows[0], &mut text);
    assert!(
        text.contains("r99c0"),
        "descending shows the mirrored index in the same window: {text}",
    );
}

#[test]
fn a_keyed_plain_grid_keeps_row_nodes_across_a_reorder() {
    use layout_dom_api::{DomMutation, LayoutDomMut as _};
    struct Items {
        order: Vec<usize>,
    }
    fn keyed(state: &Items) -> GridView<Items, ()> {
        let order = state.order.clone();
        let keys = order.clone();
        DataGrid::new(&spec(), order.len(), 300.0, 0.0)
            .with_bands(&move |r| GridBand::Id(format!("item{}", keys[r])))
            .view(
                move |r, c| Box::new(el::<_, Items, ()>("span", format!("item{}c{c}", order[r]))),
                |_: &mut Items, _| {},
            )
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        keyed as fn(&Items) -> GridView<Items, ()>,
        Items {
            order: (0..8).collect(),
        },
    );
    let root = runner.root();
    let rows_by_text = |d: &ScriptedDom| {
        let mut rows = Vec::new();
        find_all(d, root, "grid-row", &mut rows);
        rows.into_iter()
            .map(|node| {
                let mut text = String::new();
                texts_under(d, node, &mut text);
                (text, node)
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    let before = rows_by_text(&dom.borrow());
    assert_eq!(before.len(), 8);
    dom.borrow_mut().drain_mutations(&mut Vec::new());
    runner.update(|s| s.order.reverse());
    let mut mutations = Vec::new();
    dom.borrow_mut().drain_mutations(&mut mutations);
    let after = rows_by_text(&dom.borrow());
    for (text, node) in &after {
        assert_eq!(before.get(text), Some(node), "{text} kept its node");
    }
    let written = mutations
        .iter()
        .filter(|m| matches!(m, DomMutation::CharacterDataChanged { .. }))
        .count();
    assert_eq!(written, 0, "no row's text is written again");
}

thread_local! {
    static CELL_VIEWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(PartialEq)]
struct CountedCell(String);

impl GridCell<Banded, ()> for CountedCell {
    fn view(&self) -> GridView<Banded, ()> {
        CELL_VIEWS.with(|n| n.set(n.get() + 1));
        Box::new(el::<_, Banded, ()>("span", self.0.clone()))
    }
}

struct Banded {
    scroll: f32,
    edited: Option<usize>,
}

fn banded(state: &Banded) -> GridView<Banded, ()> {
    let edited = state.edited;
    DataGrid::new(&spec(), 100, 300.0, state.scroll)
        .with_bands(&|r| GridBand::Id(format!("row{r}")))
        .view_cells(
            |r, c| {
                let mark = if edited == Some(r) { "!" } else { "" };
                CountedCell(format!("r{r}c{c}{mark}"))
            },
            |_: &mut Banded, _| None,
        )
}

fn cell_views() -> usize {
    CELL_VIEWS.with(|n| n.replace(0))
}

#[test]
fn a_banded_grid_rebuilds_only_rows_that_changed() {
    let columns = spec().columns.len();
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        banded as fn(&Banded) -> GridView<Banded, ()>,
        Banded {
            scroll: 0.0,
            edited: None,
        },
    );
    let root = runner.root();
    let built = cell_views();
    assert!(
        built > 0 && built % columns == 0,
        "the window is built: {built}"
    );
    let rows_before = {
        let mut rows = Vec::new();
        find_all(&dom.borrow(), root, "grid-row", &mut rows);
        rows
    };

    runner.update(|s| s.scroll = 5.0);
    assert_eq!(cell_views(), 0, "no unchanged row is rebuilt");
    let mut rows_after = Vec::new();
    find_all(&dom.borrow(), root, "grid-row", &mut rows_after);
    assert_eq!(rows_before, rows_after, "the rows keep their nodes");

    runner.update(|s| s.scroll = 24.0);
    assert_eq!(cell_views(), columns, "only the entering row is built");

    runner.update(|s| s.edited = Some(3));
    assert_eq!(cell_views(), columns, "only the edited row is rebuilt");
    let mut text = String::new();
    texts_under(&dom.borrow(), root, &mut text);
    assert!(text.contains("r3c0!"), "the edit is drawn: {text}");
}

#[test]
fn the_wheel_and_the_keys_scroll_a_table_and_go_on_past_its_ends() {
    use NamedKey::{ArrowDown, ArrowUp, End, Home, PageDown, PageUp};
    fn scrolls(state: &GridState) -> GridView<GridState, ()> {
        let spec = spec();
        let grid = DataGrid::new(&spec, state.rows, 300.0, state.scroll);
        let words = |row, col| -> GridView<GridState, ()> {
            Box::new(el::<_, GridState, ()>("span", format!("r{row}c{col}")))
        };
        let rows = grid.view(words, |_: &mut GridState, _| {});
        grid.with_scrolling(rows, |state, scroll| state.scroll = scroll)
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let state = GridState {
        scroll: 0.0,
        descending: false,
        rows: 20,
    };
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), scrolls, state);
    let mut headers = Vec::new();
    find_all(&dom.borrow(), runner.root(), "grid-header-cell", &mut headers);
    // 480 px of rows, of which 300 are in sight.
    for (turned, scroll, is_taken) in [
        (-40.0, 0.0, false),
        (100.0, 100.0, true),
        (100.0, 180.0, true),
        (100.0, 180.0, false),
        (-30.0, 150.0, true),
    ] {
        let wheel = WheelEvent::new((0.0, turned), (0.0, 0.0), (300.0, 300.0));
        runner.dispatch_wheel(headers[0], wheel);
        let found = (runner.state().scroll, runner.default_prevented());
        assert_eq!(found, (scroll, is_taken), "{turned}");
    }
    let table = runner.dom().borrow().dom_children(runner.root()).next();
    runner.set_focus(table);
    assert_eq!(runner.focus(), table, "Tab gets to it");
    for (key, scroll, is_taken) in [
        (ArrowUp, 126.0, true),
        (Home, 0.0, true),
        (PageUp, 0.0, false),
        (ArrowDown, 24.0, true),
        (PageDown, 180.0, true),
        (End, 180.0, false),
    ] {
        runner.dispatch_key(KeyEvent::new(Key::Named(key)));
        let found = (runner.state().scroll, runner.default_prevented());
        assert_eq!(found, (scroll, is_taken), "{key:?}");
    }
}
