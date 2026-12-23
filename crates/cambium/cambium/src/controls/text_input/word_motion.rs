use std::ops::Range;

use genet_text::{BoundaryKind, segments};

use super::{CaretAffinity, TextInput};

/// The words that moving by word stops at, in bytes. White space belongs to none.
pub fn word_ranges(text: &str) -> impl Iterator<Item = Range<usize>> {
    segments(text, BoundaryKind::Word).filter_map(|segment| {
        let start = segment.start.utf8_bytes;
        let blank = segment.text.chars().all(char::is_whitespace);
        (!blank).then(|| start..start + segment.text.len())
    })
}

impl TextInput {
    fn word_grapheme_of_byte(&self, byte: usize) -> usize {
        self.grapheme_of_byte(byte)
    }

    fn word_boundary_right(&self, from: usize) -> usize {
        if self.secret {
            return self.text.len();
        }
        word_ranges(&self.text)
            .find(|word| word.end > from)
            .map_or(self.text.len(), |word| word.end)
    }

    fn word_boundary_left(&self, from: usize) -> usize {
        if self.secret {
            return 0;
        }
        word_ranges(&self.text)
            .take_while(|word| word.start < from)
            .last()
            .map_or(0, |word| word.start)
    }

    pub fn move_word_left(&mut self, extend: bool) {
        self.reset_goal();
        self.caret = self.word_grapheme_of_byte(self.word_boundary_left(self.byte_of(self.caret)));
        self.settle(CaretAffinity::Downstream, extend);
    }

    pub fn move_word_right(&mut self, extend: bool) {
        self.reset_goal();
        self.caret = self.word_grapheme_of_byte(self.word_boundary_right(self.byte_of(self.caret)));
        self.settle(CaretAffinity::Downstream, extend);
    }

    pub fn delete_word_left(&mut self) {
        self.reset_goal();
        if self.has_selection() {
            self.delete_selection();
            return;
        }
        let from = self.byte_of(self.caret);
        let target = self.word_boundary_left(from);
        if target < from {
            self.text.replace_range(target..from, "");
            self.caret = self.word_grapheme_of_byte(target);
            self.settle(CaretAffinity::Downstream, false);
        }
    }

    pub fn delete_word_right(&mut self) {
        self.reset_goal();
        if self.has_selection() {
            self.delete_selection();
            return;
        }
        let from = self.byte_of(self.caret);
        let target = self.word_boundary_right(from);
        if target > from {
            self.text.replace_range(from..target, "");
            self.settle(CaretAffinity::Downstream, false);
        }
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
    fn word_motion_skips_whitespace_and_stops_at_word_edges() {
        let mut t = at("foo bar baz", 0);
        t.move_word_right(false);
        assert_eq!(t.caret(), 3);
        t.move_word_right(false);
        assert_eq!(t.caret(), 7);
        t.move_word_left(false);
        assert_eq!(t.caret(), 4);
        t.move_word_left(false);
        assert_eq!(t.caret(), 0);
    }

    #[test]
    fn dotted_token_is_one_word_uax29() {
        let mut t = at("see foo.bar end", 0);
        t.move_word_right(false);
        assert_eq!(t.caret(), 3);
        t.move_word_right(false);
        assert_eq!(t.caret(), 11);
    }

    #[test]
    fn shift_word_right_extends_the_selection() {
        let mut t = at("foo bar", 0);
        t.move_word_right(true);
        assert!(t.has_selection());
        assert_eq!(t.selection(), (0, 3));
    }

    #[test]
    fn kill_word_left_removes_the_preceding_word() {
        let mut t = TextInput::new("foo bar baz");
        t.delete_word_left();
        assert_eq!(t.text(), "foo bar ");
        assert_eq!(t.caret(), 8);
    }

    #[test]
    fn kill_word_right_removes_the_following_word() {
        let mut t = at("foo bar baz", 0);
        t.delete_word_right();
        assert_eq!(t.text(), " bar baz");
        assert_eq!(t.caret(), 0);
    }

    #[test]
    fn word_motion_handles_multibyte_utf8() {
        let mut t = at("héllo wörld", 0);
        t.move_word_right(false);
        assert_eq!(t.caret(), 5);
        t.move_word_right(false);
        assert_eq!(t.caret(), 11);
        t.move_word_left(false);
        assert_eq!(t.caret(), 6);
    }

    #[test]
    fn word_motion_counts_a_combining_sequence_as_one_grapheme() {
        let mut t = at("e\u{301}lan fin", 0);
        t.move_word_right(false);
        assert_eq!(t.caret(), 4, "e + combining acute is one caret stop");
        t.move_word_left(false);
        assert_eq!(t.caret(), 0);
    }

    #[test]
    fn kill_word_deletes_the_selection_when_one_exists() {
        let mut t = at("foo bar baz", 0);
        t.move_word_right(true);
        t.move_word_right(true);
        assert_eq!(t.selection(), (0, 7));
        t.delete_word_left();
        assert_eq!(t.text(), " baz");
        assert_eq!(t.caret(), 0);
    }
}
