use crate::controls::TextInput;
use crate::controls::TextSnapshot;

pub use backstep::History;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditHistory(History<TextSnapshot>);

impl EditHistory {
    pub fn new() -> Self {
        Self(History::new())
    }

    pub fn with_cap(cap: usize) -> Self {
        Self(History::new().with_cap(cap))
    }

    pub fn snapshot(&mut self, input: &TextInput, coalesce_insert: bool) {
        self.record_snapshot(input.snapshot(), coalesce_insert);
    }

    pub(crate) fn record_snapshot(&mut self, snapshot: TextSnapshot, coalesce_insert: bool) {
        self.0.record(snapshot, coalesce_insert.then_some(()), 0);
    }

    pub fn break_coalesce(&mut self) {
        self.0.break_run();
    }

    pub fn undo(&mut self, input: &mut TextInput) -> bool {
        match self.undo_snapshot(input.snapshot()) {
            Some(previous) => {
                input.restore(previous);
                true
            },
            None => false,
        }
    }

    pub(crate) fn undo_snapshot(&mut self, current: TextSnapshot) -> Option<TextSnapshot> {
        self.0.undo(current)
    }

    pub fn redo(&mut self, input: &mut TextInput) -> bool {
        match self.redo_snapshot(input.snapshot()) {
            Some(next) => {
                input.restore(next);
                true
            },
            None => false,
        }
    }

    pub(crate) fn redo_snapshot(&mut self, current: TextSnapshot) -> Option<TextSnapshot> {
        self.0.redo(current)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn can_undo(&self) -> bool {
        self.0.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.0.can_redo()
    }
}

pub fn pair_close(open: char) -> Option<char> {
    Some(match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        '"' => '"',
        '\'' => '\'',
        '`' => '`',
        '*' => '*',
        '_' => '_',
        '~' => '~',
        _ => return None,
    })
}

pub fn wrap_selection(input: &mut TextInput, open: char) -> bool {
    let Some(close) = pair_close(open) else {
        return false;
    };
    if !input.has_selection() || input.is_secret() || input.is_read_only() {
        return false;
    }
    let (lo, hi) = input.selection_bytes();
    let inner = input.selected_text().to_owned();
    input.insert_str(&format!("{open}{inner}{close}"));
    let start = lo + open.len_utf8();
    let end = start + (hi - lo);
    input.set_caret_byte(start, false);
    input.set_caret_byte(end, true);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, caret_byte: usize) -> TextInput {
        let mut t = TextInput::new(text);
        t.set_caret_byte(caret_byte, false);
        t
    }

    #[test]
    fn undo_redo_round_trips() {
        let mut input = TextInput::new("");
        let mut h = EditHistory::new();
        h.snapshot(&input, false);
        input.insert_str("hello");
        assert!(h.can_undo());
        assert!(h.undo(&mut input));
        assert_eq!(input.text(), "");
        assert!(h.redo(&mut input));
        assert_eq!(input.text(), "hello");
    }

    #[test]
    fn inserts_coalesce_into_one_undo() {
        let mut input = TextInput::new("");
        let mut h = EditHistory::new();
        for ch in ["h", "i"] {
            h.snapshot(&input, true);
            input.insert_str(ch);
        }
        assert!(h.undo(&mut input));
        assert_eq!(input.text(), "");
        assert!(!h.can_undo());
    }

    #[test]
    fn a_new_edit_clears_redo() {
        let mut input = TextInput::new("a");
        let mut h = EditHistory::new();
        h.snapshot(&input, false);
        input.insert_str("b");
        h.undo(&mut input);
        assert!(h.can_redo());
        h.snapshot(&input, false);
        input.insert_str("c");
        assert!(!h.can_redo(), "a new edit drops the redo stack");
    }

    #[test]
    fn wrap_selection_wraps_and_nests() {
        let mut input = at("hello world", 0);
        input.set_caret_byte(0, false);
        input.set_caret_byte(5, true);
        assert!(wrap_selection(&mut input, '*'));
        assert_eq!(input.text(), "*hello* world");
        assert!(wrap_selection(&mut input, '_'));
        assert_eq!(input.text(), "*_hello_* world");
    }

    #[test]
    fn wrap_without_selection_or_pair_is_declined() {
        let mut input = at("hello", 5);
        assert!(!wrap_selection(&mut input, '*'), "no selection");
        input.set_caret_byte(0, false);
        input.set_caret_byte(5, true);
        assert!(!wrap_selection(&mut input, 'x'), "not a pair delimiter");
        assert_eq!(input.text(), "hello");
    }
}
