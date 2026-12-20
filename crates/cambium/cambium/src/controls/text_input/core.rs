use std::sync::Arc;

use genet_text::{BoundaryKind, segments};

use super::TextCommand;
use crate::editor::EditHistory;

const CARET_MARKER: char = '|';

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaretAffinity {
    #[default]
    Downstream,
    Upstream,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaretPosition {
    pub byte: usize,
    pub affinity: CaretAffinity,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaretSelection {
    pub anchor: CaretPosition,
    pub focus: CaretPosition,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Composition {
    pub text: String,
    pub selection: Option<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TextSnapshot {
    text: String,
    draft_facets: Option<Arc<[u8]>>,
    caret: usize,
    anchor: usize,
    caret_affinity: CaretAffinity,
    anchor_affinity: CaretAffinity,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextInput {
    pub(super) text: String,
    pub(super) draft_facets: Option<Arc<[u8]>>,
    pub(super) caret: usize,
    pub(super) caret_affinity: CaretAffinity,
    pub(super) anchor: usize,
    pub(super) anchor_affinity: CaretAffinity,
    pub(super) composition: Option<Composition>,
    pub(super) ghost: String,
    pub(super) goal_col: Option<usize>,
    pub(super) history: EditHistory,
    pub(super) log: Option<Vec<TextCommand>>,
}

impl TextInput {
    pub fn new(text: impl Into<String>) -> Self {
        Self::new_draft(text, None)
    }

    pub fn new_draft(text: impl Into<String>, facets: Option<Arc<[u8]>>) -> Self {
        let text = text.into();
        let caret = segments(&text, BoundaryKind::ExtendedGrapheme).count();
        Self {
            text,
            draft_facets: facets,
            caret,
            caret_affinity: CaretAffinity::Downstream,
            anchor: caret,
            anchor_affinity: CaretAffinity::Downstream,
            composition: None,
            ghost: String::new(),
            goal_col: None,
            history: EditHistory::new(),
            log: None,
        }
    }

    pub(super) fn reset_goal(&mut self) {
        self.goal_col = None;
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn preedit(&self) -> &str {
        self.composition
            .as_ref()
            .map_or("", |composition| composition.text.as_str())
    }

    pub fn composition(&self) -> Option<&Composition> {
        self.composition.as_ref()
    }

    pub fn set_preedit(&mut self, text: impl Into<String>) {
        let text = text.into();
        let end = text.len();
        self.set_composition(text, Some((end, end)));
    }

    pub fn set_composition(&mut self, text: impl Into<String>, selection: Option<(usize, usize)>) {
        let text = text.into();
        let selection = selection.and_then(|(anchor, focus)| {
            let snap = |byte: usize| {
                let byte = byte.min(text.len());
                (0..=byte)
                    .rev()
                    .find(|&candidate| text.is_char_boundary(candidate))
                    .unwrap_or(0)
            };
            Some((snap(anchor), snap(focus)))
        });
        self.composition = (!text.is_empty()).then_some(Composition { text, selection });
    }

    pub fn clear_preedit(&mut self) {
        self.composition = None;
    }

    pub fn select_all(&mut self) {
        self.reset_goal();
        self.anchor = 0;
        self.anchor_affinity = CaretAffinity::Downstream;
        self.caret = self.grapheme_count();
        self.caret_affinity = CaretAffinity::Upstream;
    }

    pub fn accept_ghost(&mut self) {
        if self.ghost.is_empty() {
            return;
        }
        self.reset_goal();
        self.text.push_str(&self.ghost);
        self.ghost.clear();
        self.caret = self.grapheme_count();
        self.caret_affinity = CaretAffinity::Upstream;
        self.anchor = self.caret;
        self.anchor_affinity = self.caret_affinity;
    }

    pub fn render_text(&self) -> String {
        let Some(composition) = &self.composition else {
            return self.text.clone();
        };
        let (lo, hi) = self.selection();
        let start = self.byte_of(lo);
        let end = self.byte_of(hi);
        let mut s = String::with_capacity(self.text.len() - (end - start) + composition.text.len());
        s.push_str(&self.text[..start]);
        s.push_str(&composition.text);
        s.push_str(&self.text[end..]);
        s
    }

    pub fn caret_byte_in_render(&self) -> usize {
        let (lo, _) = self.selection();
        let start = self.byte_of(lo);
        let Some(composition) = &self.composition else {
            return self.byte_of(self.caret);
        };
        let within = composition
            .selection
            .map_or(composition.text.len(), |(_, focus)| focus);
        start + within.min(composition.text.len())
    }

    pub fn render_parts(&self) -> (String, String, String) {
        if self.composition.is_none() {
            let split = self.byte_of(self.caret);
            return (
                self.text[..split].to_string(),
                String::new(),
                self.text[split..].to_string(),
            );
        }
        let (lo, hi) = self.selection();
        let start = self.byte_of(lo);
        let end = self.byte_of(hi);
        (
            self.text[..start].to_string(),
            self.preedit().to_owned(),
            self.text[end..].to_string(),
        )
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn caret_position(&self) -> CaretPosition {
        CaretPosition {
            byte: self.byte_of(self.caret),
            affinity: self.caret_affinity,
        }
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    pub fn caret_selection(&self) -> CaretSelection {
        CaretSelection {
            anchor: CaretPosition {
                byte: self.byte_of(self.anchor),
                affinity: self.anchor_affinity,
            },
            focus: self.caret_position(),
        }
    }

    pub fn has_selection(&self) -> bool {
        self.anchor != self.caret
    }

    pub fn selection(&self) -> (usize, usize) {
        (self.anchor.min(self.caret), self.anchor.max(self.caret))
    }

    pub fn selected_text(&self) -> &str {
        let (lo, hi) = self.selection_bytes();
        &self.text[lo..hi]
    }

    pub fn selection_bytes(&self) -> (usize, usize) {
        let (lo, hi) = self.selection();
        (self.byte_of(lo), self.byte_of(hi))
    }

    pub(super) fn grapheme_count(&self) -> usize {
        segments(&self.text, BoundaryKind::ExtendedGrapheme).count()
    }

    pub(super) fn byte_of(&self, i: usize) -> usize {
        segments(&self.text, BoundaryKind::ExtendedGrapheme)
            .nth(i)
            .map(|segment| segment.start.utf8_bytes)
            .unwrap_or(self.text.len())
    }

    pub(super) fn grapheme_of_byte(&self, byte: usize) -> usize {
        let byte = byte.min(self.text.len());
        segments(&self.text, BoundaryKind::ExtendedGrapheme)
            .take_while(|segment| segment.end.utf8_bytes <= byte)
            .count()
    }

    pub(super) fn delete_selection(&mut self) {
        if !self.has_selection() {
            return;
        }
        let (lo, hi) = self.selection();
        let start = self.byte_of(lo);
        let end = self.byte_of(hi);
        self.text.replace_range(start..end, "");
        self.caret = lo;
        self.caret_affinity = CaretAffinity::Downstream;
        self.anchor = lo;
        self.anchor_affinity = self.caret_affinity;
    }

    pub fn insert_str(&mut self, s: &str) {
        self.reset_goal();
        self.delete_selection();
        let at = self.byte_of(self.caret);
        self.text.insert_str(at, s);
        self.caret += segments(s, BoundaryKind::ExtendedGrapheme).count();
        self.caret_affinity = CaretAffinity::Downstream;
        self.anchor = self.caret;
        self.anchor_affinity = self.caret_affinity;
    }

    pub fn backspace(&mut self) {
        self.reset_goal();
        if self.has_selection() {
            self.delete_selection();
            return;
        }
        if self.caret == 0 {
            return;
        }
        let start = self.byte_of(self.caret - 1);
        let end = self.byte_of(self.caret);
        self.text.replace_range(start..end, "");
        self.caret -= 1;
        self.caret_affinity = CaretAffinity::Downstream;
        self.anchor = self.caret;
        self.anchor_affinity = self.caret_affinity;
    }

    pub fn delete(&mut self) {
        self.reset_goal();
        if self.has_selection() {
            self.delete_selection();
            return;
        }
        if self.caret >= self.grapheme_count() {
            return;
        }
        let start = self.byte_of(self.caret);
        let end = self.byte_of(self.caret + 1);
        self.text.replace_range(start..end, "");
        self.caret_affinity = CaretAffinity::Downstream;
        self.anchor = self.caret;
        self.anchor_affinity = self.caret_affinity;
    }

    pub fn move_left(&mut self, extend: bool) {
        self.reset_goal();
        if !extend && self.has_selection() {
            self.caret = self.selection().0;
        } else {
            self.caret = self.caret.saturating_sub(1);
        }
        self.caret_affinity = CaretAffinity::Downstream;
        if !extend {
            self.anchor = self.caret;
            self.anchor_affinity = self.caret_affinity;
        }
    }

    pub fn move_right(&mut self, extend: bool) {
        self.reset_goal();
        if !extend && self.has_selection() {
            self.caret = self.selection().1;
        } else if self.caret < self.grapheme_count() {
            self.caret += 1;
        }
        self.caret_affinity = CaretAffinity::Downstream;
        if !extend {
            self.anchor = self.caret;
            self.anchor_affinity = self.caret_affinity;
        }
    }

    pub fn home(&mut self, extend: bool) {
        self.reset_goal();
        self.caret = 0;
        self.caret_affinity = CaretAffinity::Downstream;
        if !extend {
            self.anchor = 0;
            self.anchor_affinity = self.caret_affinity;
        }
    }

    pub fn end(&mut self, extend: bool) {
        self.reset_goal();
        self.caret = self.grapheme_count();
        self.caret_affinity = CaretAffinity::Upstream;
        if !extend {
            self.anchor = self.caret;
            self.anchor_affinity = self.caret_affinity;
        }
    }

    pub fn set_caret_byte(&mut self, byte: usize, extend: bool) {
        self.set_caret_position(
            CaretPosition {
                byte,
                affinity: CaretAffinity::Downstream,
            },
            extend,
        );
    }

    pub fn set_caret_position(&mut self, position: CaretPosition, extend: bool) {
        self.reset_goal();
        let byte = position.byte.min(self.text.len());
        let byte = if byte == self.text.len() {
            byte
        } else {
            segments(&self.text, BoundaryKind::ExtendedGrapheme)
                .map(|segment| segment.start.utf8_bytes)
                .take_while(|candidate| *candidate <= byte)
                .last()
                .unwrap_or(0)
        };
        self.caret = self.grapheme_of_byte(byte);
        self.caret_affinity = position.affinity;
        if !extend {
            self.anchor = self.caret;
            self.anchor_affinity = self.caret_affinity;
        }
    }

    pub fn set_caret_selection(&mut self, selection: CaretSelection) {
        self.set_caret_position(selection.anchor, false);
        self.set_caret_position(selection.focus, true);
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub(crate) fn snapshot(&self) -> TextSnapshot {
        TextSnapshot {
            text: self.text.clone(),
            draft_facets: self.draft_facets.clone(),
            caret: self.caret,
            anchor: self.anchor,
            caret_affinity: self.caret_affinity,
            anchor_affinity: self.anchor_affinity,
        }
    }

    pub(crate) fn restore(&mut self, snapshot: TextSnapshot) {
        self.text = snapshot.text;
        self.draft_facets = snapshot.draft_facets;
        self.caret = snapshot.caret;
        self.anchor = snapshot.anchor;
        self.caret_affinity = snapshot.caret_affinity;
        self.anchor_affinity = snapshot.anchor_affinity;
        self.composition = None;
        self.ghost.clear();
        self.goal_col = None;
    }

    pub fn display(&self) -> String {
        let at = self.byte_of(self.caret);
        let mut shown = self.text.clone();
        shown.insert(at, CARET_MARKER);
        shown
    }
}

#[cfg(test)]
#[path = "core_tests.rs"]
mod boundary_tests;
