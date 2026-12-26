use std::collections::HashSet;

use scenograph::SelectionMode;

use crate::grid::{GridAct, GridEvent, GridFocus, GridPart, GridSelection};

use super::{ProjectionTable, bands::Band};

impl ProjectionTable {
    /// Does what someone did in the table's grid.
    pub fn answer(&mut self, GridEvent { at, act }: GridEvent) {
        self.focus = at;
        self.reveal_focus();
        match (act, at.row) {
            (GridAct::Sort(mods), _) => self.sort_by_column(at.col, mods.shift, 0),
            (GridAct::Fold, Some(band)) => {
                self.toggle_band(band);
            },
            (GridAct::Select(GridPart::All, _), _) => {
                let rows = self.shown_rows().collect::<Vec<_>>();
                self.selected.select_all(rows);
            },
            (GridAct::Select(_, how), Some(band)) => {
                if let Some(Band::Row(rank)) = self.bands.get(band) {
                    let row = self.rows[*rank as usize];
                    let mut selected = std::mem::take(&mut self.selected);
                    selected.select(how, row, self.shown_rows());
                    self.selected = selected;
                }
            },
            _ => {},
        }
    }

    /// The rows that lie under no closed heading, in their order.
    fn shown_rows(&self) -> impl Iterator<Item = u32> + '_ {
        self.bands.iter().filter_map(|band| match band {
            Band::Row(rank) => Some(self.rows[*rank as usize]),
            Band::Heading(_) => None,
        })
    }

    /// The names of the selected rows. The recipe says how many can be selected.
    pub fn selected(&self) -> impl Iterator<Item = &str> {
        let occurrences = &self.dataset.occurrences;
        let rows = self.selected.ids();
        rows.map(|row| occurrences[*row as usize].occurrence_id.as_str())
    }

    /// Selects the rows with these names and no others.
    pub fn set_selected<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) {
        let ids: HashSet<&str> = ids.into_iter().collect();
        let rows = self.dataset.occurrences.iter().enumerate();
        let rows = rows.filter(|(_, row)| ids.contains(row.occurrence_id.as_str()));
        let rows: Vec<u32> = rows.map(|(at, _)| at as u32).collect();
        self.selected.clear();
        self.selected.select_all(rows);
    }

    pub(super) fn selection(&self) -> GridSelection {
        match self.draft().interaction.selection {
            SelectionMode::None => GridSelection::Nothing,
            SelectionMode::Single => GridSelection::Row,
            SelectionMode::Multiple => GridSelection::Rows,
        }
    }

    pub(super) fn is_selected(&self, band: usize) -> bool {
        matches!(self.bands.get(band), Some(Band::Row(rank)) if self.selected.has(&self.rows[*rank as usize]))
    }

    pub fn focus_cell(&mut self, row: Option<usize>, col: usize) {
        self.focus = GridFocus {
            row: row.filter(|r| *r < self.bands.len()),
            col: col.min(self.columns.len().saturating_sub(1)),
            requested: true,
        };
        self.reveal_focus();
    }

    fn reveal_focus(&mut self) {
        if let Some(row) = self.focus.row {
            let shown = self
                .spec()
                .scroll_to_show(row, self.body_height(), self.scroll);
            self.scroll_to(shown);
        }
    }

    pub(super) fn focus_anchor(&self) -> Option<FocusAnchor> {
        match self.bands.get(self.focus.row?)? {
            Band::Row(rank) => self
                .row_id(*rank as usize)
                .map(|id| FocusAnchor::Row(id.to_owned())),
            Band::Heading(group) => self
                .groups
                .get(*group as usize)
                .map(|group| FocusAnchor::Heading(group.path.clone())),
        }
    }

    pub(super) fn restore_focus(&mut self, anchor: Option<FocusAnchor>) {
        let Some(anchor) = anchor else {
            return;
        };
        let found = self.bands.iter().position(|band| match (band, &anchor) {
            (Band::Row(rank), FocusAnchor::Row(id)) => self.row_id(*rank as usize) == Some(id),
            (Band::Heading(group), FocusAnchor::Heading(path)) => self
                .groups
                .get(*group as usize)
                .is_some_and(|group| &group.path == path),
            _ => false,
        });
        if let Some(band) = found {
            self.focus.row = Some(band);
            self.reveal_focus();
        }
    }
}

pub(super) enum FocusAnchor {
    Row(String),
    Heading(scenograph::group::GroupPath),
}
