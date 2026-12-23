//! Fields whose text is secret or fixed.
use std::borrow::Cow;
use std::fmt;

use genet_text::{BoundaryKind, segments};

use super::core::TextSnapshot;
use super::{Composition, TextCommand, TextInput};

/// What a secret field shows for each character. Screen readers expect this one.
pub const MASK: char = '\u{2022}';

fn graphemes(text: &str) -> usize {
    segments(text, BoundaryKind::ExtendedGrapheme).count()
}

impl TextInput {
    /// A secret field shows a [`MASK`] for each character and counts its positions in that.
    /// Only [`text`](Self::text) gives its text away: a copy, a selection and `Debug` do not.
    pub fn set_secret(&mut self, on: bool) {
        self.secret = on;
    }

    pub fn is_secret(&self) -> bool {
        self.secret
    }

    /// A read-only field still moves its caret, selects and copies, and still takes the edits an
    /// app makes itself.
    pub fn set_read_only(&mut self, on: bool) {
        self.read_only = on;
        if on {
            self.clear_preedit();
        }
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// A copy for a view to draw from, without the history.
    pub(crate) fn picture(&self) -> Self {
        Self {
            text: self.text.clone(),
            caret: self.caret,
            caret_affinity: self.caret_affinity,
            anchor: self.anchor,
            anchor_affinity: self.anchor_affinity,
            composition: self.composition.clone(),
            ghost: self.ghost.clone(),
            secret: self.secret,
            read_only: self.read_only,
            ..Self::default()
        }
    }

    /// The committed text as the field shows it. Every position in bytes counts in this text.
    pub fn shown_text(&self) -> Cow<'_, str> {
        self.shown(&self.text)
    }

    /// The composition as the field shows it.
    pub fn shown_composition(&self) -> Option<Cow<'_, Composition>> {
        let composition = self.composition.as_ref()?;
        if !self.secret {
            return Some(Cow::Borrowed(composition));
        }
        let shown = |byte| self.shown(&composition.text[..byte]).len();
        Some(Cow::Owned(Composition {
            text: self.shown(&composition.text).into_owned(),
            selection: composition
                .selection
                .map(|(anchor, focus)| (shown(anchor), shown(focus))),
        }))
    }

    pub(super) fn shown<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if self.secret {
            Cow::Owned(MASK.to_string().repeat(graphemes(text)))
        } else {
            Cow::Borrowed(text)
        }
    }

    pub(super) fn shown_byte_of(&self, grapheme: usize) -> usize {
        if self.secret {
            grapheme.min(self.grapheme_count()) * MASK.len_utf8()
        } else {
            self.byte_of(grapheme)
        }
    }

    /// The grapheme that starts at a byte of the shown text or holds it.
    pub(super) fn grapheme_at(&self, shown: usize) -> usize {
        if self.secret {
            (shown / MASK.len_utf8()).min(self.grapheme_count())
        } else {
            self.grapheme_of_byte(shown)
        }
    }

    /// A byte of the shown text as one of the text itself.
    pub(super) fn text_byte_of(&self, shown: usize) -> usize {
        if self.secret {
            self.byte_of(self.grapheme_at(shown))
        } else {
            shown
        }
    }

    pub(super) fn permits(&self, command: &TextCommand) -> bool {
        !self.read_only
            || matches!(
                command,
                TextCommand::Move { .. }
                    | TextCommand::SelectAll
                    | TextCommand::SetSelection(_)
                    | TextCommand::CancelComposition
                    | TextCommand::Copy(_)
            )
    }
}

impl fmt::Debug for TextInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = f.debug_struct("TextInput");
        if !self.secret {
            out.field("text", &self.text)
                .field("draft_facets", &self.draft_facets)
                .field("composition", &self.composition)
                .field("ghost", &self.ghost)
                .field("log", &self.log);
        }
        out.field("secret", &self.secret)
            .field("read_only", &self.read_only)
            .field("caret", &(self.caret, self.caret_affinity))
            .field("anchor", &(self.anchor, self.anchor_affinity))
            .field("goal_col", &self.goal_col)
            .field("history", &self.history)
            .finish()
    }
}

impl fmt::Debug for TextSnapshot {
    /// Leaves the text out, since a secret field's history holds these too.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextSnapshot")
            .field("bytes", &self.text.len())
            .field("caret", &self.caret)
            .field("anchor", &self.anchor)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
