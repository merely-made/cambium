//! What is selected in a grid.

/// What someone can select in a grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridSelection {
    #[default]
    Nothing,
    /// One row at a time.
    Row,
    Rows,
    /// Cells, and with them whole rows and columns.
    Cells,
}

impl GridSelection {
    pub(super) fn takes_several(self) -> bool {
        matches!(self, Self::Rows | Self::Cells)
    }

    pub(super) fn takes_rows(self) -> bool {
        matches!(self, Self::Row | Self::Rows)
    }
}

/// What is selected with a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridPart {
    Cell,
    Row,
    Column,
    All,
}
