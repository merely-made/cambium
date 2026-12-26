use crate::arrange::VirtualWindow;

#[derive(Clone, Debug, PartialEq)]
pub struct GridColumn {
    pub title: String,
    pub width: f32,
}

impl GridColumn {
    pub fn new(title: impl Into<String>, width: f32) -> Self {
        Self {
            title: title.into(),
            width,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridSpec {
    pub columns: Vec<GridColumn>,
    pub row_height: f32,
    pub header_height: f32,
    pub overscan: usize,
}

impl GridSpec {
    pub fn col_x(&self, i: usize) -> f32 {
        self.columns.iter().take(i).map(|c| c.width).sum()
    }

    pub fn total_width(&self) -> f32 {
        self.col_x(self.columns.len())
    }

    pub fn window(&self, total_rows: usize, viewport_height: f32, scroll: f32) -> VirtualWindow {
        VirtualWindow {
            total_rows,
            row_height: self.row_height,
            viewport_height,
            scroll,
            overscan: self.overscan,
        }
    }

    pub fn max_scroll(&self, total_rows: usize, viewport_height: f32) -> f32 {
        (total_rows as f32 * self.row_height - viewport_height).max(0.0)
    }

    /// Whether all of a row can be seen, but for a part of a pixel.
    pub fn shows(&self, row: usize, viewport_height: f32, scroll: f32) -> bool {
        (self.scroll_to_show(row, viewport_height, scroll) - scroll).abs() < 0.5
    }

    /// The scroll that shows a row and is nearest to the one there is.
    pub fn scroll_to_show(&self, row: usize, viewport_height: f32, scroll: f32) -> f32 {
        let top = row as f32 * self.row_height;
        let lowest = top + self.row_height - viewport_height;
        scroll.max(lowest).min(top)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn columns_lay_out_by_prefix_sum() {
        let s = spec();
        assert_eq!(s.col_x(0), 0.0);
        assert_eq!(s.col_x(1), 120.0);
        assert_eq!(s.col_x(2), 200.0);
        assert_eq!(s.total_width(), 300.0);
    }

    #[test]
    fn window_and_scroll_clamp_are_consistent() {
        let s = spec();
        let w = s.window(10_000, 300.0, 4800.0);
        assert_eq!(w.range().start, 198);
        assert!(w.range().len() < 25);
        assert_eq!(s.max_scroll(10_000, 300.0), 239_700.0);
        assert_eq!(s.max_scroll(5, 300.0), 0.0, "everything fits: no scroll");
    }

    #[test]
    fn a_row_out_of_sight_is_shown_with_the_least_scrolling() {
        let s = spec();
        for (row, scroll, shown) in [
            (0, 0.0, 0.0),
            (9, 0.0, 0.0),
            (10, 0.0, 24.0),
            (10, 24.0, 24.0),
            (3, 100.0, 72.0),
            (100, 0.0, 2184.0),
        ] {
            assert_eq!(s.scroll_to_show(row, 240.0, scroll), shown, "row {row}");
            assert_eq!(s.shows(row, 240.0, scroll), shown == scroll, "row {row}");
        }
        assert_eq!(
            s.scroll_to_show(4, 10.0, 0.0),
            96.0,
            "too low for a row: its top"
        );
    }
}
