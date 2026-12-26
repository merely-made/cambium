//! A grid whose rows make a tree.
use super::*;
use crate::ExpandEvent;
use crate::test_page::{Page, PageView};

/// Folders and files, with how many folders each lies in.
const FILES: [(&str, usize); 7] = [
    ("src", 0),
    ("grid", 1),
    ("keys.rs", 2),
    ("lib.rs", 1),
    ("notes", 0),
    ("todo", 1),
    ("readme", 0),
];

fn folder_of(file: usize) -> Option<usize> {
    let level = FILES[file].1;
    (0..file).rev().find(|above| FILES[*above].1 < level)
}

#[derive(Default)]
struct Files {
    at: GridFocus,
    open: Vec<usize>,
    selected: Option<usize>,
    said: Vec<GridAct>,
}

impl Files {
    fn shown(&self) -> Vec<usize> {
        let is_shown = |file: &usize| {
            let mut folders = std::iter::successors(folder_of(*file), |file| folder_of(*file));
            folders.all(|folder| self.open.contains(&folder))
        };
        (0..FILES.len()).filter(is_shown).collect()
    }

    fn branch(&self, file: usize) -> GridBranch {
        let beside: Vec<_> = (0..FILES.len())
            .filter(|other| folder_of(*other) == folder_of(file))
            .collect();
        let is_folder = (0..FILES.len()).any(|other| folder_of(other) == Some(file));
        GridBranch {
            key: FILES[file].0.into(),
            level: FILES[file].1,
            expanded: is_folder.then(|| self.open.contains(&file)),
            place: (
                1 + beside.iter().position(|other| *other == file).unwrap(),
                beside.len(),
            ),
        }
    }

    fn answer(&mut self, GridEvent { at, act }: GridEvent) {
        let file = at.row.map(|row| self.shown()[row]);
        self.at = at;
        match (act, file) {
            (GridAct::Fold, Some(file)) if self.open.contains(&file) => {
                self.open.retain(|open| *open != file);
            },
            (GridAct::Fold, Some(file)) => self.open.push(file),
            (GridAct::Select(..), _) => self.selected = file,
            _ => {},
        }
        self.said.push(act);
    }
}

fn view(files: &Files) -> PageView<Files> {
    let spec = GridSpec {
        columns: vec![
            GridColumn::new("Name", 160.0),
            GridColumn::new("Size", 80.0),
        ],
        ..spec()
    };
    let shown = files.shown();
    let options = GridOptions {
        tree: Some(0),
        focus: Some(files.at),
        selection: GridSelection::Row,
        label: Some("Files".into()),
        row_header: Some(0),
        ..GridOptions::default()
    };
    let band = |row: usize| GridBand::Branch(files.branch(shown[row]));
    let selected = |row: usize| files.selected == Some(shown[row]);
    let cell = |row: usize, col: usize| -> PageView<Files> {
        let words = [FILES[shown[row]].0, "1 KB"][col];
        Box::new(el("span", words))
    };
    DataGrid::new(&spec, shown.len(), 200.0, 0.0)
        .with_options(&options)
        .with_bands(&band)
        .with_selected_rows(&selected)
        .view(cell, |files: &mut Files, event| files.answer(event))
}

fn page(open: &[usize], row: usize) -> Page<Files> {
    let files = Files {
        at: GridFocus::at(Some(row), 0),
        open: open.to_vec(),
        ..Files::default()
    };
    let mut page = Page::new(files, view);
    let stop = page.runner.tab_stops()[0];
    page.focus(stop);
    page
}

impl Page<Files> {
    /// The name of the row with the focus, and its column.
    fn here(&self) -> (&'static str, usize) {
        let at = self.state().at;
        let focus = self.runner.focus().expect("a cell has the focus");
        assert_eq!(self.runner.tab_stops(), [focus]);
        (FILES[self.state().shown()[at.row.unwrap()]].0, at.col)
    }

    fn row(&self, name: &str) -> NodeId {
        let rows = self.all("row");
        let has_name = |row: &NodeId| {
            let cells = self.within(*row);
            let mut names = cells.iter().filter(|cell| self.is(**cell, "rowheader"));
            names.any(|cell| self.text(*cell) == name)
        };
        rows.into_iter().find(has_name).expect("the row is shown")
    }

    fn is(&self, node: NodeId, role: &str) -> bool {
        self.role(node).as_deref() == Some(role)
    }
}

#[test]
fn its_rows_say_where_they_lie_and_whether_they_are_open() {
    let page = page(&[0], 0);
    assert_eq!(page.name(page.the("treegrid")), "Files");
    let says = |name: &str| {
        ["aria-level", "aria-posinset", "aria-setsize"]
            .map(|says| page.attr(page.row(name), says).expect("it says so"))
    };
    assert_eq!(says("src"), ["1", "1", "3"]);
    assert_eq!(says("lib.rs"), ["2", "2", "2"]);
    assert_eq!(says("readme"), ["1", "3", "3"]);
    let expanded = |name| page.attr(page.find("rowheader", name), "aria-expanded");
    let open = ["src", "grid", "lib.rs"].map(expanded);
    assert_eq!(open, [Some("true".into()), Some("false".into()), None]);
}

#[test]
fn the_arrow_keys_open_close_and_lead_up() {
    use NamedKey::{ArrowDown, ArrowLeft, ArrowRight};
    let mut page = page(&[], 0);
    page.press(ArrowRight);
    assert_eq!(
        (page.here(), &page.state().open[..]),
        (("src", 0), &[0][..])
    );
    page.press(ArrowRight);
    assert_eq!(page.here(), ("src", 1), "it is open, so the key goes on");
    page.press(ArrowLeft);
    page.press(ArrowDown);
    page.press(ArrowDown);
    assert_eq!(page.here(), ("lib.rs", 0));
    page.press(ArrowLeft);
    assert_eq!(page.here(), ("src", 0), "the folder that it is in");
    page.press(ArrowLeft);
    assert!(page.state().open.is_empty());
    page.press(ArrowLeft);
    assert_eq!(page.here(), ("src", 0));
}

#[test]
fn enter_opens_a_folder_and_leaves_a_file_to_the_app() {
    let mut page = page(&[], 0);
    page.press(NamedKey::Enter);
    assert_eq!(page.state().open, [0]);
    page.press(NamedKey::End);
    page.press(NamedKey::Enter);
    assert_eq!(
        page.state().said.last(),
        Some(&GridAct::Open),
        "in another column"
    );
    let file = page.find("rowheader", "lib.rs");
    page.focus(file);
    page.press(NamedKey::Enter);
    assert_eq!(page.state().said.last(), Some(&GridAct::Open));
    assert_eq!(page.state().open, [0]);
}

#[test]
fn a_press_on_the_mark_opens_and_one_beside_it_selects() {
    let mut page = page(&[], 0);
    let notes = page.find("rowheader", "notes");
    let mark = page.within(notes).into_iter().find(|node| {
        let class = page.attr(*node, "class").unwrap_or_default();
        class.contains("grid-branch-mark")
    });
    page.click(mark.expect("a mark"));
    assert_eq!(
        (&page.state().open[..], page.state().selected),
        (&[4][..], None)
    );
    page.click(notes);
    assert_eq!(page.state().selected, Some(4));
    assert_eq!(page.state().open, [4]);
}

#[test]
fn a_screen_reader_opens_and_closes_it() {
    let mut page = page(&[], 0);
    let cell = page.find("rowheader", "src");
    for expanded in [true, true, false] {
        let ask = ExpandEvent { expanded };
        page.runner.dispatch_operation(cell, ask);
        assert_eq!(!page.state().open.is_empty(), expanded);
    }
}
