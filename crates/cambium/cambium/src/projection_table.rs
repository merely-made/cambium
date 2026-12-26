use std::collections::HashMap;

#[cfg(feature = "frozen-table")]
use graphshell_client::frozen_table::{FrozenTable, FrozenTableGroup, FrozenTableRow};
use projection_editor::{DraftEdit, ProjectionEditor};
use sceno::InstanceId;
use scenograph::dataset::ProjectionDataset;
use scenograph::group::GroupBand;
use scenograph::table::CollapsedGroups;
use scenograph::{ProjectionDefinition, ProjectionDraft, SortKey};
use scenomise::projection::{CompileIssue, ProjectionCompiler};
use scenomise::table::TableLayout;

use crate::SelectedItems;
use crate::grid::GridFocus;

fn issue(field: impl Into<String>, message: impl Into<String>) -> CompileIssue {
    CompileIssue {
        field: field.into(),
        message: message.into(),
    }
}

mod bands;
mod cells;
mod keys;
mod view;

pub use bands::{TableBandView, TableHeadingView};

pub use cells::{CellContent, ColumnFacts, TableViewers, Viewer, plain_text};
pub use view::{PROJECTION_TABLE_CSS, projection_table};

#[derive(Clone, Debug)]
pub struct TableColumnView {
    pub field: String,
    pub name: String,
    pub width: f32,
    pub viewer: Viewer,
    pub facts: ColumnFacts,
}

pub struct ProjectionTable {
    editor: ProjectionEditor,
    compiler: ProjectionCompiler,
    viewers: TableViewers,
    dataset: ProjectionDataset,
    rows: Vec<u32>,
    groups: Vec<GroupBand>,
    bands: Vec<bands::Band>,
    collapsed: CollapsedGroups,
    columns: Vec<TableColumnView>,
    row_height: f32,
    header_height: f32,
    pub scroll: f32,
    wheel_carry: f32,
    pub viewport_height: f32,
    focus: GridFocus,
    /// By their places in the dataset.
    selected: SelectedItems<u32>,
    placed: Option<ProjectionDefinition>,
    pub notice: Option<String>,
}

impl ProjectionTable {
    pub fn open(
        draft: ProjectionDraft,
        dataset: ProjectionDataset,
        compiler: ProjectionCompiler,
        viewers: TableViewers,
    ) -> Result<Self, Vec<CompileIssue>> {
        let mut table = Self {
            editor: ProjectionEditor::new(draft),
            compiler,
            viewers,
            dataset,
            rows: Vec::new(),
            groups: Vec::new(),
            bands: Vec::new(),
            collapsed: CollapsedGroups::default(),
            columns: Vec::new(),
            row_height: 0.0,
            header_height: 0.0,
            scroll: 0.0,
            wheel_carry: 0.0,
            viewport_height: 480.0,
            focus: GridFocus::default(),
            selected: SelectedItems::default(),
            placed: None,
            notice: None,
        };
        table.rebuild()?;
        Ok(table)
    }

    fn rebuild(&mut self) -> Result<(), Vec<CompileIssue>> {
        let anchor = self.focus_anchor();
        self.rebuild_rows()?;
        self.rebuild_bands();
        self.restore_focus(anchor);
        Ok(())
    }

    fn rebuild_rows(&mut self) -> Result<(), Vec<CompileIssue>> {
        let definition = self.editor.draft().to_definition().map_err(|issues| {
            issues
                .into_iter()
                .map(|found| issue(found.field, found.message))
                .collect::<Vec<_>>()
        })?;
        let reading_only = self.placed.as_ref().is_some_and(|placed| {
            let mut reading = placed.reading.clone();
            reading.sort.clone_from(&definition.reading.sort);
            reading.filter.clone_from(&definition.reading.filter);
            reading.group.clone_from(&definition.reading.group);
            placed.reading != definition.reading
                && ProjectionDefinition {
                    reading,
                    ..placed.clone()
                } == definition
        });
        if reading_only {
            let reading = self.compiler.table_reading(&definition, &self.dataset)?;
            self.rows = reading.rows.into_iter().map(|index| index as u32).collect();
            self.groups = reading.groups;
            self.placed = Some(definition);
            return Ok(());
        }
        let compiled = self.compiler.compile(&definition, &self.dataset)?;
        let layout = TableLayout::of(&compiled, &definition).ok_or_else(|| {
            vec![issue(
                "arrangement.kind",
                "the table realization draws only the table arrangement",
            )]
        })?;
        let mut columns = Vec::with_capacity(layout.columns.len());
        let mut issues = Vec::new();
        for (index, column) in layout.columns.iter().enumerate() {
            let viewer_id = definition
                .fields
                .get(index)
                .map_or(scenograph::fields::DEFAULT_VIEWER, |field| {
                    field.viewer_id()
                });
            let Some(viewer) = self.viewers.get(viewer_id) else {
                issues.push(issue(
                    format!("fields[{index}].viewer"),
                    format!(
                        "the field {:?} asks for the viewer {viewer_id:?}, which this table cannot draw",
                        column.name
                    ),
                ));
                continue;
            };
            let facts = ColumnFacts::of(
                self.dataset
                    .occurrences
                    .iter()
                    .map(|occurrence| occurrence.values.get(&column.field)),
            );
            columns.push(TableColumnView {
                field: column.field.clone(),
                name: column.name.clone(),
                width: column.width,
                viewer,
                facts,
            });
        }
        if !issues.is_empty() {
            return Err(issues);
        }
        let index: HashMap<&str, u32> = self
            .dataset
            .occurrences
            .iter()
            .enumerate()
            .map(|(at, occurrence)| (occurrence.occurrence_id.as_str(), at as u32))
            .collect();
        let rows = (0..compiled.occurrence_by_instance.len())
            .map(|rank| {
                let id = &compiled.occurrence_by_instance[&InstanceId(rank as u32)];
                index[id.as_str()]
            })
            .collect();
        self.rows = rows;
        self.groups = if definition.reading.group.is_empty() {
            Vec::new()
        } else {
            self.compiler
                .table_reading(&definition, &self.dataset)?
                .groups
        };
        self.placed = Some(definition);
        self.columns = columns;
        self.row_height = layout.table.row_height;
        self.header_height = layout.table.header;
        Ok(())
    }

    pub fn draft(&self) -> &ProjectionDraft {
        self.editor.draft()
    }

    pub fn editor(&self) -> &ProjectionEditor {
        &self.editor
    }

    pub fn columns(&self) -> &[TableColumnView] {
        &self.columns
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn source_row_count(&self) -> usize {
        self.dataset.occurrences.len()
    }

    pub fn row_height(&self) -> f32 {
        self.row_height
    }

    pub fn header_height(&self) -> f32 {
        self.header_height
    }

    pub fn focus(&self) -> GridFocus {
        self.focus
    }

    pub fn caption(&self) -> &str {
        let draft = self.editor.draft();
        if draft.appearance.title.trim().is_empty() {
            &draft.label
        } else {
            &draft.appearance.title
        }
    }

    pub fn row_id(&self, rank: usize) -> Option<&str> {
        let at = *self.rows.get(rank)?;
        Some(self.dataset.occurrences[at as usize].occurrence_id.as_str())
    }

    pub fn cell(&self, rank: usize, col: usize) -> CellContent {
        let (Some(at), Some(column)) = (self.rows.get(rank), self.columns.get(col)) else {
            return CellContent::Empty;
        };
        let values = &self.dataset.occurrences[*at as usize].values;
        (column.viewer)(values.get(&column.field), &column.facts)
    }

    pub fn sorted(&self) -> Option<(usize, bool)> {
        let reading = &self.editor.draft().reading;
        let key = reading.group.first().or_else(|| reading.sort.first())?;
        let col = self.columns.iter().position(|c| c.field == key.field)?;
        Some((col, key.descending))
    }

    pub fn sort_columns(&self) -> Vec<(usize, bool)> {
        let reading = &self.editor.draft().reading;
        self.key_columns(
            reading
                .sort
                .iter()
                .filter(|key| !reading.group.iter().any(|g| g.field == key.field)),
        )
    }

    pub fn group_columns(&self) -> Vec<(usize, bool)> {
        self.key_columns(self.editor.draft().reading.group.iter())
    }

    fn key_columns<'a>(&self, keys: impl Iterator<Item = &'a SortKey>) -> Vec<(usize, bool)> {
        keys.filter_map(|key| {
            let col = self.columns.iter().position(|c| c.field == key.field)?;
            Some((col, key.descending))
        })
        .collect()
    }

    pub fn click_header(&mut self, col: usize, now_ms: u64) {
        self.press_header(col, false, now_ms);
    }

    pub fn press_header(&mut self, col: usize, add: bool, now_ms: u64) {
        if col < self.columns.len() {
            self.focus_cell(None, col);
            self.sort_by_column(col, add, now_ms);
        }
    }

    fn sort_by_column(&mut self, col: usize, add: bool, now_ms: u64) {
        let Some(field) = self.columns.get(col).map(|c| c.field.clone()) else {
            return;
        };
        let current = &self.editor.draft().reading.sort;
        let keys = if add {
            scenograph::sort::header_add(current, &field)
        } else {
            scenograph::sort::header_click(current, &field)
        };
        self.apply_sort(keys, now_ms);
    }

    pub fn apply_sort(&mut self, keys: Vec<SortKey>, now_ms: u64) {
        self.editor.reduce(DraftEdit::SetSort(keys), now_ms);
        self.recompile_or_step_back();
    }

    pub fn apply_filter(&mut self, conditions: Vec<scenograph::filter::Condition>, now_ms: u64) {
        self.editor
            .reduce(DraftEdit::SetFilter(conditions), now_ms);
        self.recompile_or_step_back();
    }

    pub fn apply_group(&mut self, keys: Vec<SortKey>, now_ms: u64) {
        self.editor.reduce(DraftEdit::SetGroup(keys), now_ms);
        self.recompile_or_step_back();
    }

    pub fn undo(&mut self) -> bool {
        let undone = self.editor.undo();
        if undone {
            self.recompile_or_step_back();
        }
        undone
    }

    pub fn redo(&mut self) -> bool {
        let redone = self.editor.redo();
        if redone {
            self.recompile_or_step_back();
        }
        redone
    }

    fn recompile_or_step_back(&mut self) {
        match self.rebuild() {
            Ok(()) => self.notice = None,
            Err(issues) => {
                self.editor.undo();
                let _ = self.rebuild();
                self.notice = issues.first().map(|issue| issue.message.clone());
            },
        }
    }

    pub fn body_height(&self) -> f32 {
        let row = self.row_height.max(1.0);
        (self.viewport_height / row).floor().max(1.0) * row
    }

    pub fn max_scroll(&self) -> f32 {
        (self.bands.len() as f32 * self.row_height - self.body_height()).max(0.0)
    }

    pub fn scroll_to(&mut self, target: f32) {
        let row = self.row_height.max(1.0);
        self.scroll = ((target / row).round() * row).clamp(0.0, self.max_scroll());
    }

    pub fn scroll_by(&mut self, dy: f32) {
        let row = self.row_height.max(1.0);
        self.wheel_carry += dy;
        let rows = (self.wheel_carry / row).trunc();
        self.wheel_carry -= rows * row;
        let before = self.scroll;
        self.scroll_to(self.scroll + rows * row);
        if rows != 0.0 && self.scroll == before {
            self.wheel_carry = 0.0;
        }
    }

    #[cfg(feature = "frozen-table")]
    pub fn frozen(&self) -> FrozenTable {
        let rows = (0..self.rows.len())
            .map(|rank| {
                let occurrence = &self.dataset.occurrences[self.rows[rank] as usize];
                FrozenTableRow {
                    source: occurrence.source.clone(),
                    cells: (0..self.columns.len())
                        .map(|col| self.cell(rank, col).words())
                        .collect(),
                }
            })
            .collect();
        FrozenTable {
            caption: self.caption().to_owned(),
            columns: self.columns.iter().map(|c| c.name.clone()).collect(),
            sorted: self.sorted(),
            rows,
            groups: self
                .groups
                .iter()
                .enumerate()
                .map(|(index, band)| FrozenTableGroup {
                    position: band.start,
                    level: band.level,
                    label: self.heading_label(index),
                    count: band.count,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod group_tests;

#[cfg(test)]
mod key_tests;
