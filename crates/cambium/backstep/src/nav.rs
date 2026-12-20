#[derive(Debug, Clone)]
pub struct History {
    entries: Vec<String>,
    cursor: usize,
}

impl History {
    pub fn new(initial: impl Into<String>) -> Self {
        Self {
            entries: vec![initial.into()],
            cursor: 0,
        }
    }

    pub fn current(&self) -> &str {
        &self.entries[self.cursor]
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    pub fn can_back(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_forward(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    pub fn visit(&mut self, url: String) {
        if self.entries[self.cursor] == url {
            return;
        }
        self.entries.truncate(self.cursor + 1);
        self.entries.push(url);
        self.cursor = self.entries.len() - 1;
    }

    pub fn back(&mut self) -> Option<&str> {
        if self.cursor == 0 {
            return None;
        }
        self.cursor -= 1;
        Some(&self.entries[self.cursor])
    }

    pub fn forward(&mut self) -> Option<&str> {
        if self.cursor + 1 >= self.entries.len() {
            return None;
        }
        self.cursor += 1;
        Some(&self.entries[self.cursor])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_starts_with_one_entry_and_no_steps() {
        let h = History::new("mere://welcome");
        assert_eq!(h.current(), "mere://welcome");
        assert!(!h.can_back());
        assert!(!h.can_forward());
    }

    #[test]
    fn history_visit_advances_and_enables_back() {
        let mut h = History::new("a");
        h.visit("b".into());
        assert_eq!(h.current(), "b");
        assert!(h.can_back());
        assert!(!h.can_forward());
    }

    #[test]
    fn history_back_forward_round_trip() {
        let mut h = History::new("a");
        h.visit("b".into());
        assert_eq!(h.back(), Some("a"));
        assert!(!h.can_back());
        assert!(h.can_forward());
        assert_eq!(h.forward(), Some("b"));
        assert!(h.can_back());
        assert!(!h.can_forward());
        assert_eq!(h.forward(), None);
        h.back();
        assert_eq!(h.back(), None);
    }

    #[test]
    fn history_visit_truncates_forward_branch() {
        let mut h = History::new("a");
        h.visit("b".into());
        h.visit("c".into());
        h.back();
        h.visit("d".into());
        assert_eq!(h.current(), "d");
        assert!(h.can_back());
        assert!(!h.can_forward());
        h.back();
        assert_eq!(h.current(), "b");
    }

    #[test]
    fn history_reload_does_not_grow_stack() {
        let mut h = History::new("a");
        h.visit("a".into());
        assert!(!h.can_back());
        assert_eq!(h.current(), "a");
    }
}
