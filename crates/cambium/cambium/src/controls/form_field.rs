//! A text field with what a form says about it: a label, a hint, an error.
use meristem::ViewSequence;

use super::field::{FieldElement, field_element, listening};
use super::field_purpose::{FieldPurpose, PURPOSE_ATTRIBUTE};
use super::text_input::{TextFieldMode, TextInput};
use super::{SINGLE_LINE_FIELD_STYLE, TextField};
use crate::pod::GenetElement;
use crate::styled_field::{FieldLook, field_children_with};
use crate::{
    DISABLED_ATTRIBUTE, El, FOCUS_FOR_ATTRIBUTE, GenetCtx, View, el, part, parts, with_ids,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldSpec {
    pub label: String,
    /// Shown in the field while it is empty. It is no label: it goes with the first letter.
    pub placeholder: Option<String>,
    pub hint: Option<String>,
    /// What is wrong with the value. The field is invalid while this is set.
    pub error: Option<String>,
    pub required: bool,
    pub disabled: bool,
    pub mode: TextFieldMode,
    pub purpose: Option<FieldPurpose>,
    /// Only the field, where a label or a note has no room. Screen readers still speak both.
    pub bare: bool,
}

impl FieldSpec {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    #[must_use]
    pub fn with_error(mut self, error: Option<impl Into<String>>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn multiline(mut self) -> Self {
        self.mode = TextFieldMode::Multiline;
        self
    }

    /// Lets it be filled in for a person, by what is known of them.
    #[must_use]
    pub fn for_purpose(mut self, purpose: FieldPurpose) -> Self {
        self.purpose = Some(purpose);
        self
    }

    /// Leaves the label and the notes to screen readers.
    #[must_use]
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    /// The field by itself: what it holds, and whether it is required, out of use or wrong.
    pub(crate) fn field<State: 'static, Action: 'static>(
        &self,
        input: &TextInput,
    ) -> FieldElement<State, Action> {
        let look = FieldLook {
            placeholder: self.placeholder.as_deref(),
            ..FieldLook::default()
        };
        let mut field = field_element(input, self.mode, field_children_with(input, look));
        if self.mode == TextFieldMode::SingleLine {
            field = field.attr("style", SINGLE_LINE_FIELD_STYLE);
        }
        if let Some(placeholder) = &self.placeholder {
            field = field.attr("aria-placeholder", placeholder.clone());
        }
        if let Some(purpose) = self.purpose {
            field = field.attr(PURPOSE_ATTRIBUTE, purpose.token());
        }
        self.marked(field)
    }

    /// Says of any control whether it is required, out of use or wrong.
    pub(crate) fn marked<Seq, State, Action>(
        &self,
        mut control: El<Seq, State, Action>,
    ) -> El<Seq, State, Action> {
        for (name, value, on) in [
            ("aria-required", "true", self.required),
            ("aria-disabled", "true", self.disabled),
            (DISABLED_ATTRIBUTE, "", self.disabled),
            ("aria-invalid", "true", self.error.is_some()),
        ] {
            if on {
                control = control.attr(name, value);
            }
        }
        control
    }

    fn notes(&self) -> impl Iterator<Item = (&'static str, &str)> {
        [("hint", &self.hint), ("error", &self.error)]
            .into_iter()
            .filter_map(|(part, note)| Some((part, note.as_deref()?)))
    }

    /// Ties a control to the label and the notes that [`framed`](Self::framed) puts around it.
    /// `own` is a note that the control itself shows, by the name of its part and its text.
    pub(crate) fn tied<Seq, State, Action>(
        &self,
        field: El<Seq, State, Action>,
        own: Option<(&'static str, &str)>,
    ) -> El<Seq, State, Action> {
        self.called(field.attr("id", part("field")), own)
    }

    fn called<Seq, State, Action>(
        &self,
        field: El<Seq, State, Action>,
        own: Option<(&'static str, &str)>,
    ) -> El<Seq, State, Action> {
        let notes = own.into_iter().chain(self.notes());
        if self.bare {
            let field = field.attr("aria-label", self.label.clone());
            let notes: Vec<_> = notes.map(|(_, note)| note).collect();
            return match notes.is_empty() {
                true => field,
                false => field.attr("aria-description", notes.join(" ")),
            };
        }
        field
            .attr("aria-labelledby", part("label"))
            .attr("aria-describedby", parts(notes.map(|(name, _)| name)))
    }

    /// Puts the label above the field, and the hint and the error below it.
    pub(crate) fn framed<State, Action, Seq>(
        &self,
        content: Seq,
    ) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action, Seq>
    where
        State: 'static,
        Action: 'static,
        Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
    {
        let shown = |text: &Option<String>| text.clone().filter(|_| !self.bare);
        let note = |name: &'static str| {
            let class = format!("form-field-{name}");
            move |text: String| -> El<String, State, Action> {
                el("div", text).attr("class", class).attr("id", part(name))
            }
        };
        // The field says that it is required, so the mark is only for the eye.
        let mark = self.required.then(|| {
            el::<_, State, Action>("span", "*")
                .attr("class", "form-field-required")
                .attr("aria-hidden", "true")
        });
        let label = (!self.bare).then(|| {
            el::<_, State, Action>("div", (self.label.clone(), mark))
                .attr("class", "form-field-label")
                .attr("id", part("label"))
                .attr(FOCUS_FOR_ATTRIBUTE, part("field"))
        });
        let hint = shown(&self.hint).map(note("hint"));
        let error = shown(&self.error).map(note("error"));
        let error = error.map(|error| error.attr("role", "alert"));
        with_ids(el("div", (label, content, hint, error)).attr("class", "form-field"))
    }
}

/// Only the field, where a label or a note has no room. Screen readers still speak both.
pub fn text_field_with(input: &TextInput, spec: &FieldSpec) -> TextField {
    let spec = spec.clone().bare();
    listening(spec.called(spec.field(input), None), spec.mode)
}

/// The label, the field, its hint and its error, tied together.
pub fn form_field(
    input: &TextInput,
    spec: &FieldSpec,
) -> impl View<TextInput, (), GenetCtx, Element = GenetElement> + use<> {
    spec.framed(listening(spec.tied(spec.field(input), None), spec.mode))
}

#[cfg(test)]
#[path = "form_field_tests.rs"]
mod tests;
