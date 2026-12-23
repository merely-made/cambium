pub mod clipboard;
pub mod nav;

pub use clipboard::{
    Clipboard, ClipboardError, ClipboardEvent, ClipboardRequest, MemoryClipboard, NoClipboard,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History<S, K = ()> {
    undo: Vec<S>,
    redo: Vec<S>,
    run: Option<(K, u64)>,
    cap: usize,
    window_ms: Option<u64>,
    saved: Option<usize>,
}

impl<S, K> Default for History<S, K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S, K> History<S, K> {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            run: None,
            cap: 200,
            window_ms: None,
            saved: Some(0),
        }
    }

    pub fn with_cap(mut self, cap: usize) -> Self {
        self.cap = cap;
        self
    }

    pub fn with_window(mut self, window_ms: u64) -> Self {
        self.window_ms = Some(window_ms);
        self
    }

    pub fn record(&mut self, snapshot: S, key: Option<K>, now_ms: u64)
    where
        K: PartialEq,
    {
        if let (Some(key), Some((run_key, last))) = (&key, &mut self.run)
            && key == run_key
            && self
                .window_ms
                .is_none_or(|window| now_ms.saturating_sub(*last) <= window)
        {
            *last = now_ms;
            return;
        }
        if self.saved.is_some_and(|saved| saved > self.undo.len()) {
            self.saved = None;
        }
        self.undo.push(snapshot);
        self.redo.clear();
        if self.cap != 0 && self.undo.len() > self.cap {
            self.undo.remove(0);
            self.saved = match self.saved {
                Some(0) | None => None,
                Some(saved) => Some(saved - 1),
            };
        }
        self.run = key.map(|key| (key, now_ms));
    }

    pub fn break_run(&mut self) {
        self.run = None;
    }

    pub fn undo(&mut self, current: S) -> Option<S> {
        let previous = self.undo.pop()?;
        self.redo.push(current);
        self.run = None;
        Some(previous)
    }

    pub fn redo(&mut self, current: S) -> Option<S> {
        let next = self.redo.pop()?;
        self.undo.push(current);
        self.run = None;
        Some(next)
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.run = None;
        self.saved = Some(0);
    }

    pub fn mark_saved(&mut self) {
        self.saved = Some(self.undo.len());
    }

    pub fn forget_saved(&mut self) {
        self.saved = None;
    }

    pub fn is_dirty(&self) -> bool {
        self.saved != Some(self.undo.len())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> History<u32, &'static str> {
        History::new().with_window(400)
    }

    #[test]
    fn same_key_within_the_window_is_one_step() {
        let mut h = doc();
        h.record(0, Some("x"), 1_000);
        h.record(1, Some("x"), 1_300);
        h.record(2, Some("x"), 1_600);
        assert_eq!(h.undo(3), Some(0));
        assert!(!h.can_undo());
    }

    #[test]
    fn a_new_key_starts_a_step() {
        let mut h = doc();
        h.record(0, Some("x"), 1_000);
        h.record(1, Some("y"), 1_100);
        assert_eq!(h.undo(2), Some(1));
        assert_eq!(h.undo(1), Some(0));
    }

    #[test]
    fn a_lapsed_window_starts_a_step() {
        let mut h = doc();
        h.record(0, Some("x"), 1_000);
        h.record(1, Some("x"), 1_401);
        assert_eq!(h.undo(2), Some(1));
        assert_eq!(h.undo(1), Some(0));
    }

    #[test]
    fn no_key_and_break_run_never_coalesce() {
        let mut h = doc();
        h.record(0, None, 1_000);
        h.record(1, None, 1_000);
        h.record(2, Some("x"), 1_000);
        h.break_run();
        h.record(3, Some("x"), 1_000);
        assert_eq!(h.undo(4), Some(3));
        assert_eq!(h.undo(3), Some(2));
        assert_eq!(h.undo(2), Some(1));
        assert_eq!(h.undo(1), Some(0));
    }

    #[test]
    fn undoing_back_to_the_save_reads_clean() {
        let mut h = doc();
        assert!(!h.is_dirty(), "a fresh document is clean");
        h.record(0, None, 0);
        h.mark_saved();
        h.record(1, None, 0);
        assert!(h.is_dirty());
        assert_eq!(h.undo(2), Some(1));
        assert!(!h.is_dirty(), "back at the save");
        assert_eq!(h.undo(1), Some(0));
        assert!(h.is_dirty(), "before the save");
        assert_eq!(h.redo(0), Some(1));
        assert!(!h.is_dirty());
    }

    #[test]
    fn a_new_edit_after_undoing_past_the_save_stays_dirty() {
        let mut h = doc();
        h.record(0, None, 0);
        h.record(1, None, 0);
        h.mark_saved();
        h.undo(2);
        h.undo(1);
        h.record(0, None, 0);
        h.record(5, None, 0);
        assert!(h.is_dirty(), "the saved state is unreachable");
        h.undo(6);
        assert!(h.is_dirty());
    }

    #[test]
    fn a_saved_entry_past_the_cap_stays_dirty() {
        let mut h: History<u32> = History::new().with_cap(2);
        h.mark_saved();
        h.record(0, None, 0);
        h.record(1, None, 0);
        h.record(2, None, 0);
        while h.undo(9).is_some() {}
        assert!(h.is_dirty(), "the base fell off the cap");
        h.mark_saved();
        assert!(!h.is_dirty());
    }

    #[test]
    fn saves_shift_with_the_cap() {
        let mut h: History<u32> = History::new().with_cap(2);
        h.record(0, None, 0);
        h.mark_saved();
        h.record(1, None, 0);
        h.record(2, None, 0);
        assert_eq!(h.undo(3), Some(2));
        assert_eq!(h.undo(2), Some(1));
        assert!(!h.is_dirty(), "the saved state is still reachable");
    }
}
