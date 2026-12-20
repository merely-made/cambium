use crate::{CaretSelection, TextCommand};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditOutcome {
    pub state_changed: bool,
    pub source_changed: bool,
}

pub trait BlockEditor: Send {
    fn source(&self) -> &str;
    fn selection(&self) -> CaretSelection;
    fn apply(&mut self, command: TextCommand) -> EditOutcome;
    fn is_dirty(&self) -> bool;
    fn accept_saved_source(&mut self, source: &str);
}

pub trait EditorFactory {
    fn open(&self, id: &str, source: &str) -> Box<dyn BlockEditor>;
}

impl<F> EditorFactory for F
where
    F: Fn(&str, &str) -> Box<dyn BlockEditor>,
{
    fn open(&self, id: &str, source: &str) -> Box<dyn BlockEditor> {
        self(id, source)
    }
}
