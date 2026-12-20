use crate::grid::GridFocus;
use crate::{Key, NamedKey};

use super::{ProjectionTable, bands::Band};

impl ProjectionTable {
    pub fn navigate(&mut self, key: &Key, control: bool) -> bool {
        let Key::Named(named) = key else {
            return false;
        };
        if matches!(named, NamedKey::Enter | NamedKey::Space) {
            return self.focus.row.is_some_and(|row| self.toggle_band(row));
        }
        let last_row = self.bands.len().checked_sub(1);
        let last_col = self.columns.len().saturating_sub(1);
        let page = ((self.body_height() / self.row_height.max(1.0)).round() as usize).max(1);
        let GridFocus { row, col, .. } = self.focus;
        let (row, col) = match named {
            NamedKey::ArrowLeft => (row, col.saturating_sub(1)),
            NamedKey::ArrowRight => (row, (col + 1).min(last_col)),
            NamedKey::ArrowUp => (row.and_then(|r| r.checked_sub(1)), col),
            NamedKey::ArrowDown => match (row, last_row) {
                (_, None) => (None, col),
                (None, Some(_)) => (Some(0), col),
                (Some(r), Some(last)) => (Some((r + 1).min(last)), col),
            },
            NamedKey::Home if control => (None, 0),
            NamedKey::End if control => (last_row, last_col),
            NamedKey::Home => (row, 0),
            NamedKey::End => (row, last_col),
            NamedKey::PageUp => (row.and_then(|r| r.checked_sub(page).or(Some(0))), col),
            NamedKey::PageDown => match (row, last_row) {
                (_, None) => (None, col),
                (r, Some(last)) => (Some(r.map_or(page - 1, |r| r + page).min(last)), col),
            },
            _ => return false,
        };
        self.focus = GridFocus {
            row,
            col,
            requested: true,
        };
        self.reveal_focus();
        true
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
        let Some(row) = self.focus.row else {
            return;
        };
        let top = row as f32 * self.row_height;
        let bottom = top + self.row_height;
        if top < self.scroll {
            self.scroll_to(top);
        } else if bottom > self.scroll + self.body_height() {
            self.scroll_to(bottom - self.body_height());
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
