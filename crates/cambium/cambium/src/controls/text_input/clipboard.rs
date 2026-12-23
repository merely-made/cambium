use std::fmt;
use std::sync::{Arc, Mutex};

use backstep::{Clipboard, ClipboardError};

use crate::{Key, KeyEvent, NamedKey};

use super::{TextCommand, TextFieldMode, TextInput};

/// One clipboard in several hands: the host's, a key event's and an edit's.
#[derive(Clone)]
pub struct SharedClipboard(Arc<Mutex<dyn Clipboard + Send>>);

impl SharedClipboard {
    pub fn new(clipboard: impl Clipboard + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(clipboard)))
    }

    /// The same clipboard for text that must not leave its field.
    pub fn without_writing(&self) -> Self {
        struct Reading(SharedClipboard);
        impl Clipboard for Reading {
            fn read_text(&mut self) -> Result<String, ClipboardError> {
                self.0.read_text()
            }
            fn write_text(&mut self, _: &str) -> Result<(), ClipboardError> {
                Err(ClipboardError::Refused)
            }
        }
        Self::new(Reading(self.clone()))
    }
}

impl Clipboard for SharedClipboard {
    fn read_text(&mut self) -> Result<String, ClipboardError> {
        let mut clipboard = self.0.lock().map_err(|_| ClipboardError::Unavailable)?;
        clipboard.read_text()
    }

    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        let mut clipboard = self.0.lock().map_err(|_| ClipboardError::Unavailable)?;
        clipboard.write_text(text)
    }
}

impl PartialEq for SharedClipboard {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for SharedClipboard {}

impl fmt::Debug for SharedClipboard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SharedClipboard")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardCommand {
    Copy,
    Cut,
    Paste,
}

impl ClipboardCommand {
    /// The edit that carries this out. None when there is no text to paste.
    pub fn edit(self, clipboard: &SharedClipboard, mode: TextFieldMode) -> Option<TextCommand> {
        Some(match self {
            Self::Copy => TextCommand::Copy(clipboard.clone()),
            Self::Cut => TextCommand::Cut(clipboard.clone()),
            Self::Paste => {
                let text = clipboard.clone().read_text().ok()?;
                TextCommand::Paste(mode.fit(&text).into_owned())
            },
        })
    }
}

/// Ctrl or Cmd with C, X and V, and where keyboards have the key, those with Insert and Delete.
pub fn clipboard_command_from_key(event: &KeyEvent) -> Option<ClipboardCommand> {
    let mods = event.mods;
    let primary = mods.ctrl || mods.meta;
    if mods.alt {
        return None;
    }
    match &event.key {
        Key::Character(value) if primary => match value.to_ascii_lowercase().as_str() {
            "c" if !mods.shift => Some(ClipboardCommand::Copy),
            "x" if !mods.shift => Some(ClipboardCommand::Cut),
            // With Shift, browsers paste without formatting. There is none here.
            "v" => Some(ClipboardCommand::Paste),
            _ => None,
        },
        Key::Named(NamedKey::Insert) if primary && !mods.shift => Some(ClipboardCommand::Copy),
        Key::Named(NamedKey::Insert) if mods.shift && !primary => Some(ClipboardCommand::Paste),
        Key::Named(NamedKey::Delete) if mods.shift && !primary && !cfg!(target_os = "macos") => {
            Some(ClipboardCommand::Cut)
        },
        _ => None,
    }
}

impl TextInput {
    /// Copies nothing out of a secret field and changes nothing in a read-only one.
    pub fn apply_clipboard(
        &mut self,
        command: ClipboardCommand,
        mode: TextFieldMode,
        clipboard: &mut dyn Clipboard,
    ) -> Result<bool, ClipboardError> {
        match command {
            ClipboardCommand::Copy => self.copy_to(clipboard).map(|_| false),
            ClipboardCommand::Cut => self.cut_to(clipboard),
            ClipboardCommand::Paste if self.read_only => Ok(false),
            ClipboardCommand::Paste => {
                let text = clipboard.read_text()?;
                Ok(self.apply(TextCommand::Paste(mode.fit(&text).into_owned())))
            },
        }
    }

    pub(super) fn copy_to(&self, clipboard: &mut dyn Clipboard) -> Result<bool, ClipboardError> {
        if self.secret || !self.has_selection() {
            return Ok(false);
        }
        clipboard.write_text(self.selected_text()).map(|()| true)
    }

    /// Removes the text only once the clipboard has it.
    pub(super) fn cut_to(&mut self, clipboard: &mut dyn Clipboard) -> Result<bool, ClipboardError> {
        Ok(!self.read_only && self.copy_to(clipboard)? && self.apply(TextCommand::Backspace))
    }
}

#[cfg(test)]
mod tests {
    use backstep::{MemoryClipboard, NoClipboard};

    use super::*;
    use crate::{Modifiers, text_command_from_key};

    const LINE: TextFieldMode = TextFieldMode::SingleLine;
    const PLAIN: Modifiers = Modifiers {
        shift: false,
        ctrl: false,
        alt: false,
        meta: false,
    };
    const CTRL: Modifiers = Modifiers {
        ctrl: true,
        ..PLAIN
    };
    const SHIFT: Modifiers = Modifiers {
        shift: true,
        ..PLAIN
    };

    fn primary(key: &str) -> KeyEvent {
        KeyEvent::with_mods(Key::Character(key.to_owned()), CTRL)
    }

    fn holding(text: Option<&str>) -> SharedClipboard {
        SharedClipboard::new(MemoryClipboard(text.map(str::to_owned)))
    }

    #[test]
    fn primary_c_x_v_map_to_clipboard_commands() {
        assert_eq!(
            clipboard_command_from_key(&primary("c")),
            Some(ClipboardCommand::Copy)
        );
        assert_eq!(
            clipboard_command_from_key(&primary("X")),
            Some(ClipboardCommand::Cut)
        );
        assert_eq!(
            clipboard_command_from_key(&primary("v")),
            Some(ClipboardCommand::Paste)
        );
        assert_eq!(clipboard_command_from_key(&primary("a")), None);
        let plain = KeyEvent::with_mods(Key::Character("c".to_owned()), Modifiers::default());
        assert_eq!(clipboard_command_from_key(&plain), None);
    }

    #[test]
    fn copy_cut_paste_round_trip_through_the_host_clipboard() {
        let mut clipboard = MemoryClipboard::default();
        let mut input = TextInput::new("hello world");
        input.apply(TextCommand::SelectAll);
        assert_eq!(
            input.apply_clipboard(
                ClipboardCommand::Copy,
                TextFieldMode::SingleLine,
                &mut clipboard
            ),
            Ok(false)
        );
        assert_eq!(clipboard.0.as_deref(), Some("hello world"));
        assert_eq!(
            input.apply_clipboard(
                ClipboardCommand::Cut,
                TextFieldMode::SingleLine,
                &mut clipboard
            ),
            Ok(true)
        );
        assert_eq!(input.text(), "");
        for _ in 0..2 {
            assert_eq!(
                input.apply_clipboard(
                    ClipboardCommand::Paste,
                    TextFieldMode::SingleLine,
                    &mut clipboard
                ),
                Ok(true)
            );
        }
        assert_eq!(input.text(), "hello worldhello world");
        assert!(input.apply(TextCommand::Undo));
        assert_eq!(input.text(), "hello world");
    }

    #[test]
    fn a_refused_clipboard_leaves_the_buffer_alone() {
        let mut input = TextInput::new("keep");
        input.apply(TextCommand::SelectAll);
        assert_eq!(
            input.apply_clipboard(
                ClipboardCommand::Cut,
                TextFieldMode::SingleLine,
                &mut NoClipboard
            ),
            Err(ClipboardError::Refused)
        );
        assert_eq!(input.text(), "keep");
        assert!(input.has_selection());
        assert_eq!(
            input.apply_clipboard(
                ClipboardCommand::Paste,
                TextFieldMode::SingleLine,
                &mut NoClipboard
            ),
            Err(ClipboardError::Refused)
        );
        assert_eq!(input.text(), "keep");
    }

    #[test]
    fn copy_without_a_selection_does_not_touch_the_clipboard() {
        let mut clipboard = MemoryClipboard(Some("before".to_owned()));
        let mut input = TextInput::new("text");
        assert_eq!(
            input.apply_clipboard(
                ClipboardCommand::Copy,
                TextFieldMode::SingleLine,
                &mut clipboard
            ),
            Ok(false)
        );
        assert_eq!(clipboard.0.as_deref(), Some("before"));
    }

    #[test]
    fn both_sets_of_keys_reach_the_clipboard_that_comes_with_them() {
        let named = |key, mods| KeyEvent::with_mods(Key::Named(key), mods);
        let cut = if cfg!(target_os = "macos") {
            primary("x")
        } else {
            named(NamedKey::Delete, SHIFT)
        };
        let paste_plain = KeyEvent::with_mods(
            Key::Character("V".to_owned()),
            Modifiers {
                shift: true,
                ..CTRL
            },
        );
        for [copy, cut, paste] in [
            [primary("c"), primary("x"), primary("v")],
            [
                named(NamedKey::Insert, CTRL),
                cut,
                named(NamedKey::Insert, SHIFT),
            ],
            [primary("C"), primary("X"), paste_plain],
        ] {
            let mut clipboard = holding(None);
            let mut input = TextInput::new("one");
            let mut press = |input: &mut TextInput, key: &KeyEvent, clipboard: &SharedClipboard| {
                input.apply_key(&key.clone().with_clipboard(clipboard.clone()), LINE)
            };
            input.apply(TextCommand::SelectAll);
            assert!(!press(&mut input, &copy, &clipboard), "{copy:?}");
            assert_eq!(clipboard.read_text().as_deref(), Ok("one"));
            clipboard.write_text("other").unwrap();
            assert!(press(&mut input, &cut, &clipboard), "{cut:?}");
            assert_eq!(clipboard.read_text().as_deref(), Ok("one"));
            assert_eq!(input.text(), "");
            clipboard.write_text("two\r\nlines").unwrap();
            assert!(press(&mut input, &paste, &clipboard), "{paste:?}");
            assert_eq!(input.text(), "two lines");
        }
    }

    #[test]
    fn without_a_clipboard_or_text_in_it_these_keys_leave_the_field_alone() {
        let mut input = TextInput::new("one");
        input.apply(TextCommand::SelectAll);
        for key in ["c", "x", "v"] {
            assert_eq!(text_command_from_key(&primary(key), LINE), None);
            assert!(!input.apply_key(&primary(key), LINE));
        }
        let empty = primary("v").with_clipboard(holding(None));
        assert_eq!(text_command_from_key(&empty, LINE), None);
        assert_eq!(input.selected_text(), "one");
        let delete = KeyEvent::with_mods(Key::Named(NamedKey::Delete), SHIFT);
        assert_eq!(
            text_command_from_key(&delete, LINE),
            Some(TextCommand::Delete)
        );
    }

    #[test]
    fn a_cut_that_the_clipboard_refuses_keeps_the_text() {
        let mut input = TextInput::new("one");
        input.apply(TextCommand::SelectAll);
        let clipboard = holding(Some("before")).without_writing();
        for key in ["c", "x"] {
            assert!(!input.apply_key(&primary(key).with_clipboard(clipboard.clone()), LINE));
        }
        assert_eq!((input.text(), input.selected_text()), ("one", "one"));
        assert!(input.apply_key(&primary("v").with_clipboard(clipboard), LINE));
        assert_eq!(input.text(), "before");
    }

    #[test]
    fn a_paste_is_undone_apart_from_the_typing_around_it() {
        let mut input = TextInput::new("");
        for edit in [
            TextCommand::Insert("a".into()),
            TextCommand::Insert("b".into()),
            TextCommand::Paste("cd".into()),
            TextCommand::Insert("e".into()),
            TextCommand::Insert("f".into()),
        ] {
            assert!(input.apply(edit));
        }
        for before in ["abcd", "ab", ""] {
            assert!(input.apply(TextCommand::Undo));
            assert_eq!(input.text(), before);
        }
    }

    #[test]
    fn a_recorder_sees_what_changed_and_no_clipboard() {
        let clipboard = holding(Some("new"));
        let mut input = TextInput::new("one");
        input.apply(TextCommand::SelectAll);
        input.record_commands(true);
        for key in ["c", "x", "v"] {
            input.apply_key(&primary(key).with_clipboard(clipboard.clone()), LINE);
        }
        assert_eq!(
            input.take_commands(),
            [TextCommand::Backspace, TextCommand::Paste("one".into())]
        );
    }
}
