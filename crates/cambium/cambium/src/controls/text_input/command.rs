use std::borrow::Cow;

use crate::propagation::EditProgress;
use crate::{CompositionEvent, Key, KeyEvent, Modifiers, NamedKey};

use super::{CaretSelection, SharedClipboard, TextInput, clipboard_command_from_key};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextFieldMode {
    #[default]
    SingleLine,
    Multiline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaretMove {
    GraphemeLeft,
    GraphemeRight,
    WordLeft,
    WordRight,
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    LineHome,
    LineEnd,
    BufferHome,
    BufferEnd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextCommand {
    Insert(String),
    ReplaceAll(String),
    Backspace,
    Delete,
    DeleteWordLeft,
    DeleteWordRight,
    Move {
        movement: CaretMove,
        extend: bool,
    },
    SelectAll,
    SetSelection(CaretSelection),
    SetComposition {
        text: String,
        selection: Option<(usize, usize)>,
    },
    CommitComposition(String),
    CancelComposition,
    AcceptGhost,
    Undo,
    Redo,
    /// Puts the selected text on the clipboard.
    Copy(SharedClipboard),
    /// The same, and removes it once it is there.
    Cut(SharedClipboard),
    /// Inserts text from a clipboard as an undo step of its own.
    Paste(String),
}

impl TextCommand {
    fn for_mode(self, mode: TextFieldMode) -> Self {
        match self {
            Self::Insert(text) => Self::Insert(mode.fit(&text).into_owned()),
            Self::ReplaceAll(text) => Self::ReplaceAll(mode.fit(&text).into_owned()),
            Self::Paste(text) => Self::Paste(mode.fit(&text).into_owned()),
            other => other,
        }
    }
}

impl TextFieldMode {
    /// Text from outside with the line breaks this kind of field can hold, as browsers do it:
    /// each becomes a line feed, or a space in a single line, which drops those at the end.
    pub fn fit(self, text: &str) -> Cow<'_, str> {
        let (text, breaks, with) = match self {
            Self::SingleLine => (text.trim_end_matches(['\r', '\n']), &['\r', '\n'][..], " "),
            Self::Multiline => (text, &['\r'][..], "\n"),
        };
        if text.contains(breaks) {
            Cow::Owned(text.replace("\r\n", with).replace(breaks, with))
        } else {
            Cow::Borrowed(text)
        }
    }
}

fn caret_move(key: NamedKey, mods: Modifiers, mode: TextFieldMode) -> Option<CaretMove> {
    let lines = mode == TextFieldMode::Multiline;
    let primary = mods.ctrl || mods.meta;
    let word = mods.ctrl || mods.alt;
    Some(match key {
        // Command and an arrow, as on macOS. Elsewhere the system keeps these keys to itself.
        NamedKey::ArrowLeft if mods.meta && lines => CaretMove::LineHome,
        NamedKey::ArrowLeft if mods.meta => CaretMove::BufferHome,
        NamedKey::ArrowRight if mods.meta && lines => CaretMove::LineEnd,
        NamedKey::ArrowRight if mods.meta => CaretMove::BufferEnd,
        NamedKey::ArrowUp if mods.meta && lines => CaretMove::BufferHome,
        NamedKey::ArrowDown if mods.meta && lines => CaretMove::BufferEnd,
        NamedKey::ArrowLeft if word => CaretMove::WordLeft,
        NamedKey::ArrowLeft => CaretMove::GraphemeLeft,
        NamedKey::ArrowRight if word => CaretMove::WordRight,
        NamedKey::ArrowRight => CaretMove::GraphemeRight,
        NamedKey::ArrowUp if lines => CaretMove::LineUp,
        NamedKey::ArrowDown if lines => CaretMove::LineDown,
        NamedKey::PageUp if lines && !primary => CaretMove::PageUp,
        NamedKey::PageDown if lines && !primary => CaretMove::PageDown,
        NamedKey::Home if lines && !primary => CaretMove::LineHome,
        NamedKey::Home => CaretMove::BufferHome,
        NamedKey::End if lines && !primary => CaretMove::LineEnd,
        NamedKey::End => CaretMove::BufferEnd,
        _ => return None,
    })
}

pub fn text_command_from_key(event: &KeyEvent, mode: TextFieldMode) -> Option<TextCommand> {
    if event.carries_edit() {
        return event.take_edit().map(|edit| edit.for_mode(mode));
    }
    if let Some(clipboard) = event.clipboard()
        && let Some(command) = clipboard_command_from_key(event)
    {
        return command.edit(clipboard, mode);
    }
    let extend = event.mods.shift;
    let primary = event.mods.ctrl || event.mods.meta;
    let word = event.mods.ctrl || event.mods.alt;
    match &event.key {
        Key::Composition(CompositionEvent::Enabled) => None,
        Key::Composition(CompositionEvent::Preedit { text, selection }) => {
            Some(TextCommand::SetComposition {
                text: text.clone(),
                selection: *selection,
            })
        },
        // Windows says this when a composition was given up. Nothing may take the selection's place.
        Key::Composition(CompositionEvent::Commit(text)) if text.is_empty() => {
            Some(TextCommand::CancelComposition)
        },
        Key::Composition(CompositionEvent::Commit(text)) => {
            Some(TextCommand::CommitComposition(mode.fit(text).into_owned()))
        },
        Key::Composition(CompositionEvent::Disabled) => Some(TextCommand::CancelComposition),
        Key::Character(value) if primary && value.eq_ignore_ascii_case("a") => {
            Some(TextCommand::SelectAll)
        },
        Key::Character(value) if primary && value.eq_ignore_ascii_case("z") && event.mods.shift => {
            Some(TextCommand::Redo)
        },
        Key::Character(value) if primary && value.eq_ignore_ascii_case("z") => {
            Some(TextCommand::Undo)
        },
        Key::Character(value) if primary && value.eq_ignore_ascii_case("y") => {
            Some(TextCommand::Redo)
        },
        Key::Character(_) if primary || event.mods.alt => None,
        Key::Character(value) => Some(TextCommand::Insert(value.clone())),
        Key::Named(NamedKey::Space) => Some(TextCommand::Insert(" ".to_owned())),
        Key::Named(NamedKey::Enter) if mode == TextFieldMode::Multiline => {
            Some(TextCommand::Insert("\n".to_owned()))
        },
        Key::Named(NamedKey::Backspace) if word => Some(TextCommand::DeleteWordLeft),
        Key::Named(NamedKey::Backspace) => Some(TextCommand::Backspace),
        Key::Named(NamedKey::Delete) if word => Some(TextCommand::DeleteWordRight),
        Key::Named(NamedKey::Delete) => Some(TextCommand::Delete),
        Key::Named(key) => caret_move(*key, event.mods, mode)
            .map(|movement| TextCommand::Move { movement, extend }),
    }
}

impl TextInput {
    pub fn apply(&mut self, command: TextCommand) -> bool {
        if !self.permits(&command) {
            return false;
        }
        // A cut is logged as the deletion it makes. A copy changes nothing.
        if let Some(log) = &mut self.log
            && !matches!(command, TextCommand::Copy(_) | TextCommand::Cut(_))
        {
            log.push(command.clone());
            if matches!(command, TextCommand::Undo | TextCommand::Redo) {
                return false;
            }
        }
        match command {
            TextCommand::Undo => {
                let current = self.snapshot();
                let Some(previous) = self.history.undo_snapshot(current) else {
                    return false;
                };
                self.restore(previous);
                true
            },
            TextCommand::Redo => {
                let current = self.snapshot();
                let Some(next) = self.history.redo_snapshot(current) else {
                    return false;
                };
                self.restore(next);
                true
            },
            TextCommand::SetComposition { text, selection } => {
                let before = self.composition.clone();
                self.set_composition(text, selection);
                self.composition != before
            },
            TextCommand::CancelComposition => {
                let changed = self.composition.is_some();
                self.clear_preedit();
                changed
            },
            TextCommand::Move { movement, extend } => {
                let before = self.caret_selection();
                self.clear_preedit();
                self.history.break_coalesce();
                match movement {
                    CaretMove::GraphemeLeft => self.move_left(extend),
                    CaretMove::GraphemeRight => self.move_right(extend),
                    CaretMove::WordLeft => self.move_word_left(extend),
                    CaretMove::WordRight => self.move_word_right(extend),
                    CaretMove::LineUp => self.move_up(extend),
                    CaretMove::LineDown => self.move_down(extend),
                    CaretMove::PageUp => self.page_up(extend),
                    CaretMove::PageDown => self.page_down(extend),
                    CaretMove::LineHome => self.home_line(extend),
                    CaretMove::LineEnd => self.end_line(extend),
                    CaretMove::BufferHome => self.home(extend),
                    CaretMove::BufferEnd => self.end(extend),
                }
                self.caret_selection() != before
            },
            TextCommand::SelectAll => {
                let before = self.caret_selection();
                self.clear_preedit();
                self.history.break_coalesce();
                self.select_all();
                self.caret_selection() != before
            },
            TextCommand::SetSelection(selection) => {
                let before = self.caret_selection();
                self.clear_preedit();
                self.history.break_coalesce();
                self.set_caret_selection(selection);
                self.caret_selection() != before
            },
            TextCommand::CommitComposition(text) => {
                self.apply_committed_edit(false, move |input| {
                    input.clear_preedit();
                    input.insert_str(&text);
                })
            },
            TextCommand::Insert(text) => {
                let coalesce = !self.has_selection() && !text.contains('\n');
                self.apply_committed_edit(coalesce, move |input| {
                    input.clear_preedit();
                    input.insert_str(&text);
                })
            },
            TextCommand::Copy(mut clipboard) => {
                let _ = self.copy_to(&mut clipboard);
                false
            },
            TextCommand::Cut(mut clipboard) => self.cut_to(&mut clipboard).unwrap_or(false),
            TextCommand::Paste(text) => {
                self.history.break_coalesce();
                let changed = self.apply_committed_edit(false, move |input| {
                    input.clear_preedit();
                    input.insert_str(&text);
                });
                self.history.break_coalesce();
                changed
            },
            TextCommand::ReplaceAll(text) => {
                if self.text == text && self.composition.is_none() {
                    return false;
                }
                self.history.break_coalesce();
                self.apply_committed_edit(false, move |input| {
                    input.clear_preedit();
                    input.select_all();
                    input.insert_str(&text);
                })
            },
            TextCommand::Backspace => self.apply_committed_edit(false, |input| input.backspace()),
            TextCommand::Delete => self.apply_committed_edit(false, |input| input.delete()),
            TextCommand::DeleteWordLeft => {
                self.apply_committed_edit(false, |input| input.delete_word_left())
            },
            TextCommand::DeleteWordRight => {
                self.apply_committed_edit(false, |input| input.delete_word_right())
            },
            TextCommand::AcceptGhost => {
                self.apply_committed_edit(false, |input| input.accept_ghost())
            },
        }
    }

    pub fn ghost(&self) -> &str {
        &self.ghost
    }

    pub fn set_ghost(&mut self, text: impl Into<String>) {
        self.ghost = text.into();
    }

    pub fn clear_ghost(&mut self) {
        self.ghost.clear();
    }

    pub fn record_commands(&mut self, on: bool) {
        match (on, self.log.is_some()) {
            (true, false) => self.log = Some(Vec::new()),
            (false, true) => self.log = None,
            _ => {},
        }
    }

    pub fn has_commands(&self) -> bool {
        self.log.as_ref().is_some_and(|log| !log.is_empty())
    }

    pub fn take_commands(&mut self) -> Vec<TextCommand> {
        self.log.as_mut().map(std::mem::take).unwrap_or_default()
    }

    pub fn apply_key(&mut self, event: &KeyEvent, mode: TextFieldMode) -> bool {
        let Some(command) = text_command_from_key(event, mode) else {
            return false;
        };
        let changed = self.apply(command);
        if event.carries_edit() && !changed {
            event.prop.set_edit(EditProgress::Unchanged);
        }
        changed
    }

    pub fn replace_range(
        &mut self,
        range: std::ops::Range<usize>,
        text: &str,
        selection: CaretSelection,
    ) -> bool {
        let range = self.text_byte_of(range.start)..self.text_byte_of(range.end);
        if range.start > range.end
            || range.end > self.text.len()
            || !self.text.is_char_boundary(range.start)
            || !self.text.is_char_boundary(range.end)
        {
            return false;
        }
        self.history.break_coalesce();
        let changed = self.apply_committed_edit(false, move |input| {
            input.clear_preedit();
            input.reset_goal();
            input.text.replace_range(range, text);
            input.set_caret_selection(selection);
        });
        self.history.break_coalesce();
        changed
    }

    pub(super) fn apply_committed_edit(
        &mut self,
        coalesce_insert: bool,
        edit: impl FnOnce(&mut TextInput),
    ) -> bool {
        let before = self.snapshot();
        let composition_before = self.composition.clone();
        let ghost_before = self.ghost.clone();
        edit(self);
        let committed_changed = self.snapshot() != before;
        if committed_changed {
            self.history.record_snapshot(before, coalesce_insert);
        } else {
            self.history.break_coalesce();
        }
        committed_changed || self.composition != composition_before || self.ghost != ghost_before
    }
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
