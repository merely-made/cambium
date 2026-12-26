//! How keys go through the cells of a grid. Every grid keeps to these rules.
use super::GridFocus;
use crate::{Key, KeyEvent, NamedKey};

/// The way through a grid of so many rows and columns, with its header above the first row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridNavigation {
    pub rows: usize,
    pub columns: usize,
    /// How many rows Page Up and Page Down go. A grid goes as many as can be seen in it at once.
    pub page: usize,
    /// Left goes on and Right goes back.
    pub right_to_left: bool,
}

impl GridNavigation {
    pub const fn new(rows: usize, columns: usize) -> Self {
        Self {
            rows,
            columns,
            page: 10,
            right_to_left: false,
        }
    }

    pub const fn with_page(self, page: usize) -> Self {
        Self { page, ..self }
    }

    /// The cell itself, or the one nearest to its place in a grid that has fewer now.
    pub fn nearest(&self, cell: GridFocus) -> GridFocus {
        let last = self.rows.checked_sub(1);
        GridFocus {
            row: cell.row.zip(last).map(|(row, last)| row.min(last)),
            col: cell.col.min(self.columns.saturating_sub(1)),
            ..cell
        }
    }

    /// Where a key leads from a cell. That is the cell itself at an edge, so that the key does
    /// nothing else either. `None` says that the key is no way through a grid.
    pub fn go(&self, event: &KeyEvent, from: GridFocus) -> Option<GridFocus> {
        let Key::Named(key) = event.key else {
            return None;
        };
        if event.mods.alt || event.mods.meta {
            return None;
        }
        let GridFocus { row, col, .. } = self.nearest(from);
        let last_row = self.rows.checked_sub(1);
        let last_col = self.columns.saturating_sub(1);
        let page = self.page.max(1);
        let down = |by: usize| {
            let there = row.map_or(by - 1, |row| row.saturating_add(by));
            last_row.map(|last| there.min(last))
        };
        let (row, col) = match (key, event.mods.ctrl) {
            (NamedKey::Home, true) => (None, 0),
            (NamedKey::End, true) => (last_row, last_col),
            (_, true) => return None,
            (NamedKey::Home, _) => (row, 0),
            (NamedKey::End, _) => (row, last_col),
            (NamedKey::ArrowUp, _) => (row.and_then(|row| row.checked_sub(1)), col),
            (NamedKey::ArrowDown, _) => (down(1), col),
            (NamedKey::PageUp, _) => (row.map(|row| row.saturating_sub(page)), col),
            (NamedKey::PageDown, _) => (down(page), col),
            (NamedKey::ArrowLeft | NamedKey::ArrowRight, _) => {
                let on = matches!(key, NamedKey::ArrowRight) != self.right_to_left;
                let col = if on {
                    (col + 1).min(last_col)
                } else {
                    col.saturating_sub(1)
                };
                (row, col)
            },
            _ => return None,
        };
        Some(GridFocus::at(row, col))
    }
}
