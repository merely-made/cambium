use super::{CaretAffinity, TextInput};
use genet_text::{BoundaryKind, segments};

/// Lines in a page for a field that nobody told how many it shows.
const PAGE: usize = 10;

impl TextInput {
    fn line_starts(&self) -> Vec<usize> {
        let mut starts = vec![0];
        for (i, grapheme) in segments(&self.text, BoundaryKind::ExtendedGrapheme).enumerate() {
            if matches!(grapheme.text, "\n" | "\r\n" | "\r") {
                starts.push(i + 1);
            }
        }
        starts
    }

    fn line_col(&self) -> (usize, usize) {
        let starts = self.line_starts();
        let line = starts.iter().rposition(|&s| s <= self.caret).unwrap_or(0);
        (line, self.caret - starts[line])
    }

    fn offset_at(&self, line: usize, column: usize) -> usize {
        let starts = self.line_starts();
        let line = line.min(starts.len() - 1);
        let start = starts[line];
        let end = starts
            .get(line + 1)
            .map(|&s| s - 1)
            .unwrap_or(self.grapheme_count());
        start.saturating_add(column).min(end)
    }

    pub fn move_up(&mut self, extend: bool) {
        let (line, col) = self.line_col();
        let goal = self.goal_col.unwrap_or(col);
        self.goal_col = Some(goal);
        self.caret = if line == 0 {
            0
        } else {
            self.offset_at(line - 1, goal)
        };
        self.settle(CaretAffinity::Downstream, extend);
    }

    pub fn move_down(&mut self, extend: bool) {
        let (line, col) = self.line_col();
        let goal = self.goal_col.unwrap_or(col);
        self.goal_col = Some(goal);
        let last = self.line_starts().len() - 1;
        self.caret = if line == last {
            self.grapheme_count()
        } else {
            self.offset_at(line + 1, goal)
        };
        self.settle(CaretAffinity::Downstream, extend);
    }

    pub fn page_up(&mut self, extend: bool) {
        for _ in 0..PAGE {
            self.move_up(extend);
        }
    }

    pub fn page_down(&mut self, extend: bool) {
        for _ in 0..PAGE {
            self.move_down(extend);
        }
    }

    pub fn home_line(&mut self, extend: bool) {
        self.reset_goal();
        let (line, _) = self.line_col();
        self.caret = self.offset_at(line, 0);
        self.settle(CaretAffinity::Downstream, extend);
    }

    pub fn end_line(&mut self, extend: bool) {
        self.reset_goal();
        let (line, _) = self.line_col();
        self.caret = self.offset_at(line, usize::MAX);
        self.settle(CaretAffinity::Downstream, extend);
    }
}

#[cfg(test)]
mod tests {
    use super::TextInput;

    fn at(text: &str, caret: usize) -> TextInput {
        let mut t = TextInput::new(text);
        t.set_caret_byte(caret, false);
        t
    }

    #[test]
    fn goal_column_sticks_through_a_short_line() {
        let mut t = at("aaaaa\nbb\nccccc", 3);
        t.move_down(false);
        assert_eq!(t.caret(), 8);
        t.move_down(false);
        assert_eq!(t.caret(), 12);
    }

    #[test]
    fn a_horizontal_move_resets_the_goal_column() {
        let mut t = at("aaaaa\nbb\nccccc", 3);
        t.move_down(false);
        t.move_left(false);
        t.move_down(false);
        assert_eq!(t.caret(), 10);
    }

    #[test]
    fn shift_vertical_extends_the_selection_keeping_the_goal() {
        let mut t = at("aaaaa\nbb\nccccc", 3);
        t.move_down(true);
        assert!(t.has_selection());
        assert_eq!(t.selection(), (3, 8));
        t.move_down(true);
        assert_eq!(t.selection(), (3, 12));
    }

    #[test]
    fn goal_persists_across_a_top_bounce() {
        let mut t = at("aaaaa\nbb\nccccc", 3);
        t.move_up(false);
        assert_eq!(t.caret(), 0);
        t.move_down(false);
        assert_eq!(t.caret(), 8);
    }

    #[test]
    fn vertical_motion_counts_combining_sequences_as_one_column() {
        let mut t = at("e\u{301}x\nz", 4);
        assert_eq!(t.caret(), 2, "caret is after two graphemes");
        t.move_down(false);
        assert_eq!(t.caret(), 4, "short second line clamps at its end");
        t.move_up(false);
        assert_eq!(
            t.caret(),
            2,
            "sticky column returns after the combining mark"
        );
    }
}
