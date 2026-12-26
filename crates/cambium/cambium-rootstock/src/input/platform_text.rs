//! What a platform's own text input needs to know of the focused field, and what it brings.
use super::focused_text::focus_is_secret;
use super::*;
use crate::WindowDom;
use cambium::{
    ClipboardCommand, CompositionEvent, DispatchOutcome, SharedClipboard, TextFieldMode,
};
use genet_text::{BoundaryKind, segments};
use layout_dom_api::LayoutDom as _;
use std::ops::Range;

mod purpose;

pub use purpose::{FieldUse, TextPurpose, field_use};

/// The field that has the focus, for a platform that keeps one of its own beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct FocusedField {
    /// The field's opaque id in its window.
    pub node: u64,
    /// What the field shows, so masks in place of a secret, and nothing of a composition.
    pub text: String,
    /// Counted in the bytes of that text.
    pub selection: CaretSelection,
}

/// Text that an input method has not finished, and the field that it is meant for.
pub(crate) struct Composing {
    node: NodeId,
    text: String,
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// The opaque id of what has the focus.
    pub fn focused_id(&self) -> Option<u64> {
        let runner = self.s.runner.as_ref()?;
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = WindowDom::new(&dom, runner.mount());
        runner.focus().map(|node| view.opaque_id(node))
    }

    pub fn is_composing(&self) -> bool {
        self.s.composing.is_some()
    }

    /// None for a text that the app itself hides, because its positions count in what it hides.
    pub fn focused_field(&self) -> Option<FocusedField> {
        let runner = self.s.runner.as_ref()?;
        let slot = (self.hooks.focused_text)(runner)?;
        let input = (slot.get)(runner.state());
        if focus_is_secret(runner) && !input.is_secret() {
            return None;
        }
        let dom = runner.dom();
        let dom = dom.borrow();
        Some(FocusedField {
            node: WindowDom::new(&dom, runner.mount()).opaque_id(slot.node),
            text: input.shown_text().into_owned(),
            selection: input.caret_selection(),
        })
    }

    fn text_input_wanted(&self) -> Option<(NodeId, TextPurpose)> {
        let runner = self.s.runner.as_ref()?;
        let slot = (self.hooks.focused_text)(runner)?;
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = WindowDom::new(&dom, runner.mount());
        if (slot.get)(runner.state()).is_read_only() || super::leaf::disabled(&view, slot.node) {
            return None;
        }
        let purpose = match focus_is_secret(runner) {
            true => TextPurpose::Password,
            false => field_use(&view, view.opaque_id(slot.node)).purpose,
        };
        Some((slot.node, purpose))
    }

    /// Readies the window's text input for the focused field. It starts anew in each field, so
    /// that nothing begun in one goes to the next.
    pub(crate) fn ready_text_input(&mut self) {
        let wanted = self.text_input_wanted();
        let Some(window) = self.s.window.as_ref() else {
            return;
        };
        if self.s.text_input.is_some() && self.s.text_input != wanted {
            window.set_text_input(None);
        }
        window.set_text_input(wanted.map(|(_, purpose)| purpose));
        self.s.text_input = wanted;
    }

    pub fn ime(&mut self, composition: CompositionEvent) {
        match Step::of_composition(&composition, self.typed_into()) {
            Some(step) => self.recorded(Route::Composition, step, |host| host.compose(composition)),
            None => self.compose(composition),
        }
    }

    fn compose(&mut self, composition: CompositionEvent) {
        let field = self.focused_text_selection().map(|(node, _)| node);
        match field {
            Some(node) => self.aim(node),
            None => self.stopped(Stop::NothingThere),
        }
        let Some(runner) = self.s.runner.as_mut() else {
            return;
        };
        let Some(slot) = (self.hooks.focused_text)(runner) else {
            return;
        };
        self.s.composing = match &composition {
            CompositionEvent::Preedit { text, .. } if !text.is_empty() => Some(Composing {
                node: slot.node,
                text: text.clone(),
            }),
            _ => None,
        };
        runner.dispatch_key(cambium::KeyEvent::new(cambium::Key::Composition(
            composition,
        )));
        self.note_dispatch(slot.node, By::View);
        self.after_dispatch();
    }

    /// Leaves what is being composed in the field where it was begun, and has the platform
    /// forget it. False when nothing was.
    fn finish_composition(&mut self) -> bool {
        let Some(Composing { node, text }) = self.s.composing.take() else {
            return false;
        };
        if let Some(window) = self.s.window.as_ref() {
            window.set_text_input(None);
        }
        self.s.text_input = None;
        if let Some(runner) = self.s.runner.as_mut() {
            runner.dispatch_edit(node, TextCommand::CommitComposition(text));
        }
        true
    }

    /// A press ends a composition, in its own field too.
    pub(super) fn finish_composition_at_press(&mut self) {
        if self.finish_composition() {
            self.after_dispatch();
            self.after_key();
        }
    }

    /// So does a move of the focus.
    pub(crate) fn finish_composition_elsewhere(&mut self) {
        let Some(composing) = &self.s.composing else {
            return;
        };
        let focused = self.focused_text_selection();
        if focused.is_none_or(|(node, _)| node != composing.node) {
            self.finish_composition();
        }
    }

    fn edit_focused_field(
        &mut self,
        step: Step,
        edits: impl IntoIterator<Item = TextCommand>,
    ) -> DispatchOutcome {
        self.recorded(Route::Composition, step, |host| {
            let mut said = DispatchOutcome::Unhandled;
            let focus = host.s.runner.as_ref().and_then(|runner| runner.focus());
            match focus {
                Some(focus) => host.aim(focus),
                None => host.stopped(Stop::NothingThere),
            }
            if let Some(runner) = host.s.runner.as_mut()
                && let Some(focus) = focus
            {
                for edit in edits {
                    runner.dispatch_edit(focus, edit);
                    said = runner.outcome();
                }
                host.note_dispatch(focus, By::View);
            }
            host.after_dispatch();
            host.after_key();
            said
        })
    }

    /// Takes over what a platform did in its own copy of the focused field.
    pub fn select_in_focused_field(&mut self, selection: CaretSelection) -> DispatchOutcome {
        self.edit_focused_field(Step::Selecting, [TextCommand::SetSelection(selection)])
    }

    /// The same for a change of the text. The range counts in the bytes of `FocusedField::text`.
    pub fn replace_in_focused_field(&mut self, range: Range<usize>, text: &str) -> DispatchOutcome {
        let (range, text) = match self.focused_field() {
            Some(field) => match over_whole_letters(&field.text, range, text) {
                Some(whole) => whole,
                None => return DispatchOutcome::Unhandled,
            },
            None => (range, text.to_owned()),
        };
        if range.is_empty() && text.is_empty() {
            return DispatchOutcome::Unchanged;
        }
        let at = |byte| CaretPosition {
            byte,
            ..Default::default()
        };
        let there = self.focused_text_selection().is_some_and(|(_, now)| {
            let (anchor, focus) = (now.anchor.byte, now.focus.byte);
            (anchor.min(focus)..anchor.max(focus)) == range
        });
        // Letters typed one after another stay one step of undo.
        let select = (!there).then(|| {
            TextCommand::SetSelection(CaretSelection {
                anchor: at(range.start),
                focus: at(range.end),
            })
        });
        let letters = self.typed_into().letters(&text);
        let edit = if text.is_empty() {
            TextCommand::Backspace
        } else {
            TextCommand::Insert(text)
        };
        self.edit_focused_field(Step::Typing { letters }, select.into_iter().chain([edit]))
    }

    /// Copies, cuts or pastes in the focused field, for a platform that asks for it by name
    /// and brings the clipboard along.
    pub fn use_clipboard(
        &mut self,
        command: ClipboardCommand,
        clipboard: &SharedClipboard,
    ) -> DispatchOutcome {
        let secret = self.s.runner.as_ref().is_some_and(focus_is_secret);
        let clipboard = if secret {
            clipboard.without_writing()
        } else {
            clipboard.clone()
        };
        let edit = command.edit(&clipboard, TextFieldMode::Multiline);
        self.edit_focused_field(Step::Clipboard(command), edit)
    }
}

/// A caret stands between whole letters, so when a part of one is replaced, all of it is, and
/// what stays of it is put back. None for a range that is not in the text.
fn over_whole_letters(
    text: &str,
    range: Range<usize>,
    new: &str,
) -> Option<(Range<usize>, String)> {
    text.get(range.clone())?;
    let around = |byte: usize| {
        let line = text[..byte].rfind('\n').map_or(0, |at| at + 1);
        segments(&text[line..], BoundaryKind::ExtendedGrapheme)
            .map(|letter| letter.byte_range())
            .map(|letter| line + letter.start..line + letter.end)
            .take_while(|letter| letter.start < byte)
            .find(|letter| letter.end > byte)
            .unwrap_or(byte..byte)
    };
    let whole = around(range.start).start..around(range.end).end;
    let (before, after) = (&text[whole.start..range.start], &text[range.end..whole.end]);
    Some((whole.clone(), [before, new, after].concat()))
}

#[cfg(test)]
mod tests;
