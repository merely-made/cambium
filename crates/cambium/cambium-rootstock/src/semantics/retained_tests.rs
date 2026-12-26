use super::*;
use crate::WindowDom;
use crate::semantics::derived_id;
use crate::semantics::text::TextStyle;
use accesskit::{Node, Role, TextPosition, TextSelection};
use cambium::{CaretAffinity, CaretPosition, CaretSelection};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::{LayoutDomMut, LocalName, Namespace, QualName};

const SHEET: &str = "
    .view { display: block; position: relative; width: 400px; height: 200px; overflow: hidden; }
    .strip { position: absolute; left: 0; top: 0; width: 400px; height: 4000px; }
    .row { position: absolute; left: 0; width: 400px; height: 20px; display: flex; }
    .row span { display: block; width: 60px; height: 20px; }
    .field { display: block; white-space: pre-wrap; font-size: 10px; }";

pub(super) fn name(local: &str) -> QualName {
    QualName::new(None, Namespace::from(""), LocalName::from(local))
}

pub(super) struct Table {
    pub(super) dom: ScriptedDom,
    strip: NodeId,
    rows: Vec<NodeId>,
    next: usize,
    pub(super) layout: OwnedLayout,
    pub(super) retained: RetainedSemantics,
    leaves: LeafRegistry<u64>,
    producers: ProducerRegistry,
    pub(super) focus: Option<u64>,
    selection: Option<FieldSelection>,
}

macro_rules! source {
    ($table:expr, $view:expr) => {
        Source {
            dom: $view,
            layout: &$table.layout,
            focus: $table.focus,
            selection: $table.selection,
            leaves: &$table.leaves,
            producers: &$table.producers,
        }
    };
}

impl Table {
    fn new(rows: usize) -> Self {
        let mut dom = ScriptedDom::new();
        let view = dom.create_element(name("div"));
        dom.set_attribute(view, name("class"), "view");
        dom.set_attribute(view, name("role"), "grid");
        dom.set_attribute(view, name("aria-label"), "Rows");
        let strip = dom.create_element(name("div"));
        dom.set_attribute(strip, name("class"), "strip");
        dom.set_attribute(strip, name("role"), "rowgroup");
        dom.append_child(dom.document(), view);
        dom.append_child(view, strip);
        let mut table_rows = Vec::new();
        for index in 0..rows {
            let row = row(&mut dom, index);
            dom.append_child(strip, row);
            table_rows.push(row);
        }
        Self::showing(dom, strip, table_rows, SHEET)
    }

    /// A page without a table.
    pub(super) fn page(html: &str, sheet: &str) -> Self {
        let mut dom = ScriptedDom::new();
        let root = dom.document();
        dom.set_inner_html(root, html);
        Self::showing(dom, root, Vec::new(), sheet)
    }

    fn showing(mut dom: ScriptedDom, strip: NodeId, rows: Vec<NodeId>, sheet: &str) -> Self {
        dom.drain_mutations(&mut Vec::new());
        let layout = OwnedLayout::new(
            &WindowDom::document(&dom),
            &[sheet],
            400.0,
            300.0,
            &[],
            &Default::default(),
        );
        let leaves = LeafRegistry::default();
        let producers = ProducerRegistry::default();
        let retained = RetainedSemantics::new(&Source {
            dom: &WindowDom::document(&dom),
            layout: &layout,
            focus: None,
            selection: None,
            leaves: &leaves,
            producers: &producers,
        });
        let mut table = Self {
            dom,
            strip,
            next: rows.len(),
            rows,
            layout,
            retained,
            leaves,
            producers,
            focus: None,
            selection: None,
        };
        let drained = table.dom.pending_mutations().0;
        table.layout.begin_a11y_journal(drained);
        table
    }

    fn lay_out_anew(&mut self) {
        let view = WindowDom::document(&self.dom);
        self.layout.rebuild(&view, 400.0, 300.0, &[], false);
    }

    pub(super) fn frame(&mut self) -> Option<SemanticChanges> {
        let mut mutations = Vec::new();
        self.dom.drain_mutations(&mut mutations);
        let view = WindowDom::document(&self.dom);
        if !mutations.is_empty() {
            self.layout.rebuild(&view, 400.0, 300.0, &mutations, true);
        }
        let journal = self.layout.take_a11y_journal();
        self.retained.update(&source!(self, &view), journal);
        self.layout
            .begin_a11y_journal(self.dom.pending_mutations().0);
        self.assert_equal();
        self.retained.changes.clone()
    }

    fn assert_equal(&self) {
        let view = WindowDom::document(&self.dom);
        let full = super::super::project_semantics(
            &view,
            &self.layout,
            &self.leaves,
            &self.producers,
            self.focus,
        );
        let patched = &self.retained.projection;
        let fresh = RetainedSemantics::new(&source!(self, &view)).projection;
        let (want, got) = (named_by_place(&fresh), named_by_place(patched));
        for (id, node) in &want {
            assert_eq!(got.get(id), Some(node), "node {id:?}");
        }
        assert_eq!(got.len(), want.len());
        let (want, got) = (without_text(&full), without_text(patched));
        for (id, node) in &want {
            assert_eq!(got.get(id), Some(node), "node {id:?}");
        }
        assert_eq!(got.len(), want.len());
        assert_eq!(patched.tree.tree, full.tree.tree);
        assert_eq!(patched.tree.focus, full.tree.focus);
        assert_eq!(patched.dom_targets, full.dom_targets);
    }

    /// The names of the cells in the kept tree, as they stand in the page.
    fn names(&self) -> Vec<String> {
        let nodes = self.retained.projection.tree.nodes.iter();
        let mut names: Vec<_> = nodes
            .filter(|(_, node)| node.role() == Role::Cell)
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect();
        names.sort();
        names
    }

    /// Makes a row a field that holds `text`.
    fn write(&mut self, row: NodeId, text: &str) {
        let dom = &mut self.dom;
        for child in dom.dom_children(row).collect::<Vec<_>>() {
            dom.remove(child);
        }
        let child = dom.create_text(text);
        dom.append_child(row, child);
        dom.set_attribute(row, name("role"), "textbox");
        dom.set_attribute(row, name("class"), "row field");
        dom.set_attribute(row, name("data-cambium-text-value"), text);
    }

    fn scroll(&mut self) {
        let leaving = self.rows.remove(0);
        self.dom.remove(leaving);
        let entering = row(&mut self.dom, self.next);
        self.next += 1;
        self.dom.append_child(self.strip, entering);
        self.rows.push(entering);
        let top = format!("top: -{}px", self.next * 3);
        self.dom.set_attribute(self.strip, name("style"), &top);
    }
}

fn caret(byte: usize) -> CaretSelection {
    let at = CaretPosition {
        byte,
        affinity: CaretAffinity::Downstream,
    };
    CaretSelection {
        anchor: at,
        focus: at,
    }
}

/// The nodes with each run named by its place in its field: a patched tree keeps older names.
fn named_by_place(projection: &SemanticProjection) -> HashMap<A11yNodeId, Node> {
    let mut names = HashMap::new();
    for (id, node) in &projection.tree.nodes {
        for (place, child) in node.children().iter().enumerate() {
            if projection.text_runs.contains_key(child) {
                let place = [id.0, place as u64].map(u64::to_le_bytes);
                let name = derived_id(&[b"run", place.as_flattened()]);
                assert_eq!(names.insert(*child, name), None, "{child:?} has two fields");
            }
        }
    }
    assert_eq!(names.len(), projection.text_runs.len());
    let name = |id: A11yNodeId| names.get(&id).copied().unwrap_or(id);
    let place = |position: TextPosition| TextPosition {
        node: name(position.node),
        ..position
    };
    let nodes = projection.tree.nodes.iter().map(|(id, node)| {
        let mut node = node.clone();
        let children: Vec<_> = node.children().iter().map(|id| name(*id)).collect();
        node.set_children(children);
        if let Some(previous) = node.previous_on_line() {
            node.set_previous_on_line(name(previous));
        }
        if let Some(next) = node.next_on_line() {
            node.set_next_on_line(name(next));
        }
        if let Some(selection) = node.text_selection().copied() {
            node.set_text_selection(TextSelection {
                anchor: place(selection.anchor),
                focus: place(selection.focus),
            });
        }
        (name(*id), node)
    });
    nodes.collect()
}

/// The nodes as they are when the text of fields stays one value.
fn without_text(projection: &SemanticProjection) -> HashMap<A11yNodeId, Node> {
    let nodes = projection.tree.nodes.iter();
    let kept = nodes.filter(|(id, _)| !projection.text_runs.contains_key(id));
    kept.map(|(id, node)| {
        let mut node = node.clone();
        if matches!(node.role(), Role::TextInput | Role::MultilineTextInput) {
            node.set_children(Vec::new());
            node.clear_text_selection();
            node.clear_text_align();
            TextStyle::clear(&mut node);
        }
        (*id, node)
    })
    .collect()
}

fn row(dom: &mut ScriptedDom, index: usize) -> NodeId {
    let row = dom.create_element(name("div"));
    dom.set_attribute(row, name("class"), "row");
    dom.set_attribute(row, name("role"), "row");
    dom.set_attribute(row, name("data-key"), &format!("row-{index}"));
    dom.set_attribute(row, name("id"), &format!("row-{index}"));
    dom.set_attribute(row, name("style"), &format!("top: {}px", index * 20));
    for column in 0..3 {
        let cell = dom.create_element(name("span"));
        dom.set_attribute(cell, name("role"), "cell");
        let text = dom.create_text(&format!("r{index}c{column}"));
        dom.append_child(cell, text);
        dom.append_child(row, cell);
    }
    row
}

fn id(dom: &ScriptedDom, node: NodeId) -> A11yNodeId {
    A11yNodeId(WindowDom::document(dom).opaque_id(node))
}

#[test]
fn a_scroll_batch_patches_the_rows_and_moves_only_the_strip() {
    let mut table = Table::new(12);
    for _ in 0..3 {
        table.scroll();
        let changes = table.frame().expect("a scroll batch patches");
        assert_eq!(changes.added.len(), 4, "{changes:?}");
        assert_eq!(changes.removed.len(), 4, "{changes:?}");
        let strip = id(&table.dom, table.strip);
        assert!(changes.changed.contains(&strip), "{changes:?}");
        for row in &table.rows[..table.rows.len() - 1] {
            assert!(!changes.changed.contains(&id(&table.dom, *row)));
        }
    }
}

#[test]
fn an_attribute_write_on_a_kept_row_changes_that_row() {
    let mut table = Table::new(6);
    let row = table.rows[2];
    table.dom.set_attribute(row, name("aria-label"), "Picked");
    let changes = table.frame().expect("a kept write patches");
    assert_eq!(changes.changed, vec![id(&table.dom, row)]);
    assert!(changes.added.is_empty() && changes.removed.is_empty());
}

#[test]
fn while_a_dialog_is_open_the_tree_holds_nothing_else() {
    let mut table = Table::new(6);
    let (all, asks, beside) = (table.names().len(), table.rows[2], table.rows[4]);
    table.dom.set_attribute(asks, name("role"), "dialog");
    table.frame();
    let modal = name(cambium::MODAL_ATTRIBUTE);
    table.dom.set_attribute(asks, modal.clone(), "true");
    assert!(table.frame().is_none(), "the whole tree is read again");
    assert_eq!(table.names(), ["r2c0", "r2c1", "r2c2"]);
    let node = table.retained.index[&id(&table.dom, asks)];
    assert!(table.retained.projection.tree.nodes[node].1.is_modal());

    let write = table.dom.dom_children(asks).next().unwrap();
    table.dom.set_attribute(write, name("aria-label"), "Yes");
    table.frame().expect("a change in the dialog patches");
    let stays = name(cambium::BESIDE_MODAL_ATTRIBUTE);
    table.dom.set_attribute(beside, stays.clone(), "any");
    table.frame();
    assert_eq!(
        table.names(),
        ["Yes", "r2c1", "r2c2", "r4c0", "r4c1", "r4c2"]
    );
    table.dom.remove_attribute(beside, stays);
    table.frame();
    assert_eq!(table.names(), ["Yes", "r2c1", "r2c2"]);

    table.dom.remove_attribute(asks, modal);
    table.frame();
    assert_eq!(table.names().len(), all);
    let node = table.retained.index[&id(&table.dom, asks)];
    assert!(!table.retained.projection.tree.nodes[node].1.is_modal());
}

#[test]
fn a_dialog_keeps_the_language_of_what_it_lies_in() {
    let html = "<main lang=de><p>Seite</p><div role=dialog aria-label=Frage MODAL=true>\
        <button>Ja</button></div></main>";
    let html = html.replace("MODAL", cambium::MODAL_ATTRIBUTE);
    let mut table = Table::page(&html, "main, div, p { display: block; }");
    let language = |table: &Table| {
        let mut nodes = table.retained.projection.tree.nodes.iter();
        let dialog = nodes.find(|(_, node)| node.role() == Role::Dialog);
        dialog.expect("a dialog").1.language().map(str::to_owned)
    };
    assert_eq!(language(&table).as_deref(), Some("de"));
    let main = table.dom.dom_children(table.strip).next().unwrap();
    table.dom.set_attribute(main, name("lang"), "fr");
    table.frame();
    assert_eq!(language(&table).as_deref(), Some("fr"));
}

#[test]
fn a_focus_move_changes_the_two_rows() {
    let mut table = Table::new(6);
    for row in table.rows.clone() {
        table.dom.set_attribute(row, name("tabindex"), "0");
    }
    table.frame();
    let (a, b) = (table.rows[1], table.rows[3]);
    table.focus = Some(id(&table.dom, a).0);
    table.frame().expect("a focus move patches");
    table.focus = Some(id(&table.dom, b).0);
    let changes = table.frame().expect("a focus move patches");
    assert_eq!(table.retained.projection.tree.focus, id(&table.dom, b));
    for row in [a, b] {
        assert!(
            changes.changed.contains(&id(&table.dom, row)),
            "{changes:?}"
        );
    }
}

#[test]
fn an_unchanged_frame_patches_nothing() {
    let mut table = Table::new(6);
    let changes = table.frame().expect("nothing to refuse");
    assert_eq!(changes, SemanticChanges::default());
}

#[test]
fn a_host_read_attribute_on_a_kept_node_composes_everything() {
    let mut table = Table::new(6);
    for name_read in ["data-cambium-set-value", "data-key", "role"] {
        let row = table.rows[1];
        table.dom.set_attribute(row, name(name_read), "true");
        assert_eq!(table.frame(), None, "{name_read}");
    }
}

#[test]
fn a_text_edit_changes_the_cell_and_what_is_named_by_it() {
    let mut table = Table::new(6);
    let row = table.rows[0];
    let cell = table.dom.dom_children(row).next().unwrap();
    let text = table.dom.dom_children(cell).next().unwrap();
    table.dom.set_text(text, "edited");
    let changes = table.frame().expect("an edit of text patches");
    let changed: HashSet<_> = changes.changed.into_iter().collect();
    assert_eq!(
        changed,
        HashSet::from([row, cell].map(|node| id(&table.dom, node)))
    );
}

#[test]
fn typing_in_a_field_changes_the_field_and_one_run() {
    let mut table = Table::new(6);
    let field = table.rows[1];
    table.write(field, "one\ntwo\nthree");
    table.frame();
    let text = table.dom.dom_children(field).next().unwrap();
    table.dom.set_text(text, "one\ntwos\nthree");
    table
        .dom
        .set_attribute(field, name("data-cambium-text-value"), "one\ntwos\nthree");
    let changes = table.frame().expect("typing patches");
    assert!(
        changes.added.is_empty() && changes.removed.is_empty(),
        "{changes:?}"
    );
    let runs = &table.retained.projection.text_runs;
    let (runs, others): (Vec<_>, Vec<_>) =
        changes.changed.iter().partition(|id| runs.contains_key(id));
    assert_eq!((runs.len(), others), (1, vec![&id(&table.dom, field)]));
}

#[test]
fn moving_the_caret_changes_only_the_field() {
    let mut table = Table::new(6);
    let field = table.rows[1];
    table.write(field, "one\ntwo");
    table.dom.set_attribute(field, name("tabindex"), "0");
    table.focus = Some(id(&table.dom, field).0);
    table.frame();
    for byte in [0, 3, 4, 7] {
        table.selection = Some(FieldSelection {
            field,
            selection: caret(byte),
        });
        let changes = table.frame().expect("a caret move patches");
        assert_eq!(changes.changed, vec![id(&table.dom, field)]);
        assert!(changes.added.is_empty() && changes.removed.is_empty());
    }
}

#[test]
fn a_whole_layout_in_between_still_patches_and_a_new_sheet_does_not() {
    let mut table = Table::new(6);
    table.lay_out_anew();
    let changes = table.frame().expect("a whole layout patches");
    assert_eq!(changes, SemanticChanges::default());
    table.layout.replace_sheets(&[SHEET]);
    table.lay_out_anew();
    assert_eq!(table.frame(), None);
}

const EDITS: [(&str, &[&str]); 30] = [
    ("inert", &[""]),
    ("hidden", &[""]),
    ("data-cambium-parked", &["true"]),
    ("aria-hidden", &["true", "false"]),
    ("aria-disabled", &["true", "false"]),
    ("disabled", &[""]),
    ("data-cambium-secret", &[""]),
    ("aria-expanded", &["true", "false"]),
    ("aria-readonly", &["true"]),
    ("aria-valuenow", &["1", "2"]),
    ("aria-label", &["Picked", "Kept"]),
    ("tabindex", &["0", "-1"]),
    ("role", &["button", "row", "slider", "textbox", "group"]),
    ("data-cambium-on-expand", &["true"]),
    ("data-cambium-on-step", &["true"]),
    ("data-cambium-on-context-menu", &["true"]),
    ("data-cambium-set-value", &["true"]),
    ("data-cambium-step", &["0.5", "-1"]),
    ("data-cambium-text-value", &["one", "two"]),
    ("id", &["row-1", "row-9"]),
    ("aria-controls", &["row-1", "row-2 row-5 row-9"]),
    ("aria-activedescendant", &["row-1", "row-9"]),
    ("aria-labelledby", &["row-2", "row-9 row-3"]),
    ("aria-errormessage", &["row-4"]),
    ("aria-level", &["1", "3"]),
    ("aria-posinset", &["2"]),
    ("aria-setsize", &["40", "-1"]),
    ("aria-invalid", &["true", "false", "spelling"]),
    ("aria-live", &["polite", "off"]),
    ("lang", &["de", "en"]),
];

#[test]
fn edits_and_moves_in_any_order_match_the_whole_tree() {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut pick = |count: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % count as u64) as usize
    };
    let mut table = Table::new(8);
    let mut patched = 0;
    for step in 0..800 {
        if step % 4 == 0 {
            let row = table.rows[pick(table.rows.len())];
            let lines = [
                "",
                "one",
                "two three",
                "\u{5d0}\u{5d1} mixed",
                "e\u{301}\n",
                "\r\n",
            ];
            let text: String = (0..pick(5)).map(|_| lines[pick(lines.len())]).collect();
            let known = {
                let value = LocalName::from("data-cambium-text-value");
                table
                    .dom
                    .attribute(row, &Namespace::from(""), &value)
                    .is_some()
            };
            let child = table.dom.dom_children(row).next();
            match child.filter(|child| known && table.dom.text(*child).is_some()) {
                Some(child) => {
                    table.dom.set_text(child, &text);
                    let value = name("data-cambium-text-value");
                    table.dom.set_attribute(row, value, &text);
                },
                None if step % 16 == 0 => table.write(row, &text),
                None => {},
            }
            let byte = (0..=pick(text.len() + 1))
                .rev()
                .find(|at| text.is_char_boundary(*at));
            table.selection = Some(FieldSelection {
                field: row,
                selection: caret(byte.unwrap()),
            });
            patched += usize::from(table.frame().is_some());
        }
        let row = table.rows[pick(table.rows.len())];
        let node = match pick(8) {
            0 => table.strip,
            1 | 2 => {
                let children: Vec<_> = table.dom.dom_children(row).collect();
                let cells = children
                    .into_iter()
                    .filter(|cell| table.dom.text(*cell).is_none());
                cells.last().unwrap_or(row)
            },
            _ => row,
        };
        let (attribute, values) = EDITS[pick(EDITS.len())];
        match pick(6) {
            0 => {
                let before = table.rows[pick(table.rows.len())];
                if before != row {
                    table.dom.insert_before(table.strip, row, Some(before));
                }
            },
            1 | 2 => table.dom.remove_attribute(node, name(attribute)),
            _ => {
                let value = values[pick(values.len())];
                table.dom.set_attribute(node, name(attribute), value);
            },
        }
        patched += usize::from(table.frame().is_some());
    }
    assert!(patched > 80, "{patched} of 800 edits were patched");
}
