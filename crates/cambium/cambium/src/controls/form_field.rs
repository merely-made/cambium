//! A text field with what a form says about it: a label, a hint, an error.
use super::field::{field_element, listening};
use super::text_input::{TextFieldMode, TextInput};
use super::{SINGLE_LINE_FIELD_STYLE, TextField};
use crate::pod::GenetElement;
use crate::styled_field::{FieldLook, field_children_with};
use crate::{DISABLED_ATTRIBUTE, El, GenetCtx, View, el, with_ids};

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

    fn field(&self, input: &TextInput) -> TextField {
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
        for (name, value, on) in [
            ("aria-required", "true", self.required),
            ("aria-disabled", "true", self.disabled),
            (DISABLED_ATTRIBUTE, "", self.disabled),
            ("aria-invalid", "true", self.error.is_some()),
        ] {
            if on {
                field = field.attr(name, value);
            }
        }
        listening(field, self.mode)
    }

    fn notes(&self) -> impl Iterator<Item = (&'static str, &str)> {
        [("hint", &self.hint), ("error", &self.error)]
            .into_iter()
            .filter_map(|(part, note)| Some((part, note.as_deref()?)))
    }
}

/// Only the field, where a label or a note has no room. Screen readers still speak both.
pub fn text_field_with(input: &TextInput, spec: &FieldSpec) -> TextField {
    let field = spec.field(input).attr("aria-label", spec.label.clone());
    let notes: Vec<_> = spec.notes().map(|(_, note)| note).collect();
    if notes.is_empty() {
        return field;
    }
    field.attr("aria-description", notes.join(" "))
}

/// The label, the field, its hint and its error, tied together.
pub fn form_field(
    input: &TextInput,
    spec: &FieldSpec,
) -> impl View<TextInput, (), GenetCtx, Element = GenetElement> + use<> {
    let (input, spec) = (input.picture(), spec.clone());
    with_ids(move |ids| {
        let part = |name: &str| {
            let class = format!("form-field-{name}");
            move |text: String| -> El<String, TextInput, ()> {
                el("div", text).attr("class", class)
            }
        };
        let mut field = spec.field(&input).attr("aria-labelledby", ids.id("label"));
        let notes: Vec<_> = spec.notes().map(|(name, _)| ids.id(name)).collect();
        if !notes.is_empty() {
            field = field.attr("aria-describedby", notes.join(" "));
        }
        // The field says that it is required, so the mark is only for the eye.
        let mark = spec.required.then(|| {
            el::<_, TextInput, ()>("span", "*")
                .attr("class", "form-field-required")
                .attr("aria-hidden", "true")
        });
        let label = el::<_, TextInput, ()>("div", (spec.label.clone(), mark))
            .attr("class", "form-field-label")
            .attr("id", ids.id("label"));
        let hint = spec.hint.clone().map(part("hint"));
        let error = spec.error.clone().map(part("error"));
        el(
            "div",
            (
                label,
                field,
                hint.map(|hint| hint.attr("id", ids.id("hint"))),
                error.map(|error| error.attr("id", ids.id("error")).attr("role", "alert")),
            ),
        )
        .attr("class", "form-field")
    })
}

#[cfg(test)]
#[path = "form_field_tests.rs"]
mod tests;
