//! Which step a key is, and what several in a row are together.
use super::*;
use crate::{CompositionEvent, Key, KeyEvent, clipboard_command_from_key};

/// What keys go into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TypedInto {
    #[default]
    Nothing,
    Field,
    /// A field that hides its text. Not even how much is typed into it is kept.
    Secret,
}

impl TypedInto {
    /// How many letters a text has. None if the field hides them.
    pub fn letters(self, text: &str) -> Option<u32> {
        (self != Self::Secret).then(|| u32::try_from(text.chars().count()).unwrap_or(u32::MAX))
    }

    /// Whether a letter with these is a command. Ctrl and Alt together are AltGr, which types, and
    /// so does Alt alone on a Mac.
    fn takes_as_command(self, held: Modifiers) -> bool {
        match self {
            Self::Nothing => held.ctrl || held.alt || held.meta,
            _ => held.meta || (held.ctrl && !held.alt),
        }
    }
}

/// Whether a key does something in a field that would tell how long its text is.
fn works_in_text(key: NamedKey) -> bool {
    !matches!(
        key,
        NamedKey::Tab
            | NamedKey::Enter
            | NamedKey::Escape
            | NamedKey::F2
            | NamedKey::F10
            | NamedKey::ContextMenu
            | NamedKey::Alt
    )
}

impl Step {
    /// What a key does. None for one that says nothing alone, such as Shift.
    pub fn of_key(event: &KeyEvent, into: TypedInto) -> Option<Self> {
        let modifiers = event.mods;
        let command = clipboard_command_from_key(event).filter(|_| into != TypedInto::Nothing);
        if let Some(command) = command {
            return Some(Self::Clipboard(command));
        }
        Some(match &event.key {
            Key::Named(NamedKey::Other) => return None,
            Key::Named(key) if into == TypedInto::Secret && works_in_text(*key) => {
                Self::Typing { letters: None }
            },
            Key::Named(NamedKey::Space) if into == TypedInto::Field && !event.is_shortcut() => {
                Self::Typing { letters: Some(1) }
            },
            Key::Named(key) => Self::Key {
                key: *key,
                modifiers,
                times: 1,
            },
            Key::Character(_) if into.takes_as_command(modifiers) => Self::Shortcut {
                modifiers,
                times: 1,
            },
            Key::Character(text) => Self::Typing {
                letters: into.letters(text),
            },
            Key::Composition(said) => return Self::of_composition(said, into),
        })
    }

    /// What an input method brings. None when it only begins or ends.
    pub fn of_composition(said: &CompositionEvent, into: TypedInto) -> Option<Self> {
        match said {
            CompositionEvent::Preedit { text, .. } => Some(Self::Composing {
                letters: into.letters(text),
            }),
            CompositionEvent::Commit(text) => Some(Self::Typing {
                letters: into.letters(text),
            }),
            CompositionEvent::Enabled | CompositionEvent::Disabled => None,
        }
    }

    /// The letter of a shortcut, which only a detailed history keeps.
    pub fn letter_of(event: &KeyEvent, into: TypedInto) -> Option<String> {
        match &event.key {
            Key::Character(letter) if into.takes_as_command(event.mods) => Some(letter.clone()),
            _ => None,
        }
    }

    /// What two steps are together, if the second only goes on with the first.
    pub(super) fn then(self, next: Self) -> Option<Self> {
        let sum = |one: u32, other: u32| one.saturating_add(other);
        Some(match (self, next) {
            (Self::Drag { moves }, Self::Drag { moves: more }) => Self::Drag {
                moves: sum(moves, more),
            },
            (Self::Move { moves }, Self::Move { moves: more }) => Self::Move {
                moves: sum(moves, more),
            },
            (Self::Wheel { turns }, Self::Wheel { turns: more }) => Self::Wheel {
                turns: sum(turns, more),
            },
            (
                Self::Key {
                    key,
                    modifiers,
                    times,
                },
                Self::Key {
                    key: again,
                    modifiers: with,
                    times: more,
                },
            ) if (key, modifiers) == (again, with) => Self::Key {
                key,
                modifiers,
                times: sum(times, more),
            },
            (
                Self::Shortcut { modifiers, times },
                Self::Shortcut {
                    modifiers: with,
                    times: more,
                },
            ) if modifiers == with => Self::Shortcut {
                modifiers,
                times: sum(times, more),
            },
            (Self::Typing { letters }, Self::Typing { letters: more }) => Self::Typing {
                letters: letters.zip(more).map(|(letters, more)| sum(letters, more)),
            },
            (Self::Composing { .. }, Self::Composing { .. } | Self::Typing { .. }) => next,
            // How long each word is stays out of it.
            (Self::Typing { .. }, Self::Composing { .. }) => self,
            (
                Self::Press { button, count },
                Self::Click {
                    button: same,
                    count: again,
                },
            ) if (button, count) == (same, again) => next,
            _ => return None,
        })
    }

    /// Whether the pointer did it, or has to do with where it is.
    pub fn is_by_pointer(self) -> bool {
        matches!(
            self,
            Self::Press { .. }
                | Self::Click { .. }
                | Self::Release(_)
                | Self::Drag { .. }
                | Self::Move { .. }
                | Self::Wheel { .. }
                | Self::Cancel
        )
    }

    /// Whether it tells nothing of how much was typed.
    pub(super) fn hides(self) -> bool {
        matches!(
            self,
            Self::Typing { letters: None } | Self::Composing { letters: None }
        )
    }
}
