//! Parts of a page that is read from right to left: Left leads on there, and Right back.
use genet_scripted_dom::NodeId;
use layout_dom_api::LayoutDom as _;
use sprigging::{GridColumn, GridSpec};

use crate::divider::{Between, Divider, Share, divider};
use crate::test_page::{Page, PageView};
use crate::{
    Calendar, CommandItem, CommandMenuBarState, DataGrid, Date, GridEvent, GridFocus, GridOptions,
    NamedKey, Orientation, PointerArea, PointerEvent, PointerPhase, ResizeBounds, TabBar, TabItem,
    TreeItem, TreeState, calendar, command_menu_bar, el, lens, map_action, part, resize_handle,
    tab_bar_view, tree_view, with_ids,
};
use NamedKey::{ArrowDown, ArrowLeft, ArrowRight};

struct Desk {
    page: usize,
    /// The tab of a strip that reads from left to right among the others.
    code: usize,
    outline: TreeState<&'static str>,
    cell: GridFocus,
    menus: CommandMenuBarState,
    share: f32,
    size: (u32, u32),
    days: Calendar,
}

fn view(desk: &Desk) -> PageView<Desk> {
    let pages = tab_bar_view(
        TabBar::new(&["One", "Two", "Three"].map(TabItem::new), desk.page),
        |desk: &mut Desk, at| desk.page = at,
        None::<fn(&mut Desk, usize)>,
    );
    let code = tab_bar_view(
        TabBar::new(&["Here", "There", "Beyond"].map(TabItem::new), desk.code),
        |desk: &mut Desk, at| desk.code = at,
        None::<fn(&mut Desk, usize)>,
    );
    let outline = lens(
        |state: &mut TreeState<&'static str>| {
            let notes = TreeItem::new("notes", "Notes");
            tree_view(state, &[TreeItem::new("work", "Work").with_children([notes])])
        },
        |desk: &mut Desk| &mut desk.outline,
    );
    let spec = GridSpec {
        columns: ["Name", "Amount", "Date"]
            .map(|name| GridColumn::new(name, 80.0))
            .into(),
        row_height: 24.0,
        header_height: 28.0,
        overscan: 1,
    };
    let options = GridOptions {
        focus: Some(desk.cell),
        label: Some("Costs".into()),
        ..GridOptions::default()
    };
    let grid = DataGrid::new(&spec, 3, 120.0, 0.0)
        .with_options(&options)
        .view(
            |row, col| Box::new(el("span", format!("{row}, {col}"))),
            |desk: &mut Desk, GridEvent { at, .. }| desk.cell = at,
        );
    let menus = lens(
        |state: &mut CommandMenuBarState| {
            let saved = CommandItem::new("Export").with_children([CommandItem::new("As text")]);
            let file = CommandItem::new("File").with_children([saved]);
            let edit = CommandItem::new("Edit").with_children([CommandItem::new("Undo")]);
            command_menu_bar(state, &[file, edit], false)
        },
        |desk: &mut Desk| &mut desk.menus,
    );
    let line = Divider {
        orientation: Orientation::Vertical,
        share: desk.share,
        least: 0.05,
        steps: (0.01, 0.1),
        between: Between::ALONE,
        label: "Notes".into(),
        controls: part("first"),
        class: "line",
        attrs: Vec::new(),
    };
    let line = divider(line, |desk: &mut Desk, Share(share)| desk.share = share);
    let panes = el("div", (el("div", ()).attr("id", part("first")), line));
    let corner = resize_handle(
        desk.size,
        ResizeBounds::new(360, 240, 960, 720).with_step(20),
        "Resize",
        |desk: &mut Desk, event| desk.size = event.size(),
    );
    let days = lens(
        |days: &mut Calendar| calendar(days, "Day", |_| true),
        |desk: &mut Desk| &mut desk.days,
    );
    let first = (pages, el("div", code).attr("dir", "ltr"), grid);
    let second = (
        map_action(outline, |_: &mut Desk, _| ()),
        map_action(menus, |_: &mut Desk, _| ()),
        map_action(days, |_: &mut Desk, _| ()),
    );
    let desk = el("main", (first, second, panes, corner)).attr("dir", "rtl");
    Box::new(with_ids(desk))
}

fn page() -> Page<Desk> {
    let date = |text| Date::from_iso(text).unwrap();
    let days = Calendar::new(date("2026-01-01"), date("2026-12-31"), None);
    let desk = Desk {
        page: 1,
        code: 1,
        outline: TreeState::new().with_id("outline"),
        cell: GridFocus::at(Some(1), 1),
        menus: CommandMenuBarState::default(),
        share: 0.5,
        size: (520, 260),
        days: days.with_value(Some(date("2026-12-23"))),
    };
    Page::new(desk, view)
}

impl Page<Desk> {
    fn press_all(&mut self, keys: &[NamedKey]) {
        for &key in keys {
            self.press(key);
        }
    }

    /// The name of what has the focus, or of what is active in it.
    fn on(&self) -> String {
        let focus = self.runner.focus().expect("something has the focus");
        let active = self.named_by(focus, "aria-activedescendant");
        self.name(active.first().copied().unwrap_or(focus))
    }

    fn with_class(&self, class: &str) -> NodeId {
        let found = self
            .runner
            .dom()
            .borrow()
            .first_with_class(self.runner.root(), class);
        found.unwrap_or_else(|| panic!("something is a {class}"))
    }

    /// Presses the pointer on a part, takes it `by` pixels to the right and lets go.
    fn drag(&mut self, part: NodeId, from: f32, by: f32) {
        let pointer = |phase, along| {
            let area = PointerArea {
                local: (along, 50.0),
                size: (1010.0, 100.0),
            };
            let local = (5.0 + along - from, 5.0);
            PointerEvent::new(phase, local, (10.0, 10.0)).with_area(Some(area))
        };
        self.runner
            .dispatch_pointer_down(part, pointer(PointerPhase::Down, from));
        self.runner
            .dispatch_pointer_move(pointer(PointerPhase::Move, from + by));
        self.runner
            .dispatch_pointer_up(pointer(PointerPhase::Up, from + by));
    }
}

#[test]
fn keys_lead_through_a_strip_as_it_reads() {
    let mut page = page();
    page.focus(page.find("tab", "Two"));
    page.press(ArrowLeft);
    assert_eq!(page.state().page, 2);
    page.press_all(&[ArrowRight, ArrowRight]);
    assert_eq!(page.state().page, 0);
    page.focus(page.find("tab", "There"));
    page.press(ArrowRight);
    assert_eq!(page.state().code, 2, "a part with its own direction");
}

#[test]
fn left_opens_an_item_and_right_closes_it() {
    let mut page = page();
    page.focus(page.all("treeitem")[0]);
    page.press(ArrowLeft);
    assert!(page.state().outline.is_expanded(&"work"));
    page.press(ArrowLeft);
    assert_eq!(page.runner.focus(), Some(page.all("treeitem")[1]));
    page.press_all(&[ArrowRight, ArrowRight]);
    assert!(!page.state().outline.is_expanded(&"work"));
}

#[test]
fn left_goes_to_the_next_column_and_the_next_day() {
    let mut page = page();
    let cell = page.within(page.runner.root()).into_iter().find(|&node| {
        page.role(node).as_deref() == Some("gridcell") && page.text(node) == "1, 1"
    });
    page.focus(cell.expect("a cell in the middle"));
    for (key, col) in [(ArrowLeft, 2), (ArrowRight, 1), (ArrowRight, 0)] {
        page.press(key);
        assert_eq!(page.state().cell.col, col, "{key:?}");
    }
    page.focus(page.find("gridcell", "Wednesday 23 December 2026"));
    for (key, day) in [(ArrowLeft, "2026-12-24"), (ArrowRight, "2026-12-23")] {
        page.press(key);
        assert_eq!(page.state().days.active(), Date::from_iso(day).unwrap());
    }
}

#[test]
fn left_leads_to_the_menu_beside_and_into_the_one_within() {
    let mut page = page();
    page.focus(page.find("menuitem", "File"));
    page.press(ArrowLeft);
    assert_eq!(page.on(), "Edit");
    page.press_all(&[ArrowRight, ArrowDown]);
    assert_eq!(page.on(), "Export");
    page.press(ArrowLeft);
    assert_eq!(page.on(), "As text", "a menu in the menu");
    page.press(ArrowRight);
    assert_eq!(page.on(), "Export");
}

#[test]
fn what_stands_first_grows_to_the_left() {
    let mut page = page();
    let line = page.with_class("line");
    page.focus(line);
    page.press(ArrowLeft);
    let share = |page: &Page<Desk>| (page.state().share * 100.0).round();
    assert_eq!(share(&page), 51.0);
    page.press(ArrowRight);
    assert_eq!(share(&page), 50.0);
    page.drag(line, 505.0, -200.0);
    assert_eq!(share(&page), 70.0);

    let corner = page.with_class("resize-handle");
    page.drag(corner, 500.0, -40.0);
    assert_eq!(page.state().size, (560, 260));
    page.focus(page.with_class("resize-handle-side"));
    page.press(ArrowRight);
    assert_eq!(page.state().size, (540, 260));
}
