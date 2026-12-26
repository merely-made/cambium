//! A field for a number, which a person types or steps.
use crate::controls::{FieldSpec, TextFieldMode, TextInput};
use crate::pod::GenetElement;
use crate::value_range::number;
use crate::{
    El, FOCUS_FOR_ATTRIBUTE, FocusEvent, FocusPhase, GenetCtx, Key, KeyEvent, NamedKey,
    NumberFormat, StepEvent, TextCommand, ValueEvent, ValueRange, View, WheelEvent, button, el,
    on_focus, on_key, on_step, on_value, on_wheel, part,
};

/// How far the wheel turns for a step, in pixels.
const WHEEL_STEP: f32 = 40.0;

/// What a number field says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberWords {
    /// What is wrong with a text that is no number.
    pub refusal: String,
    /// What the buttons do. The label of the field comes after it.
    pub increase: String,
    pub decrease: String,
}

impl Default for NumberWords {
    fn default() -> Self {
        Self {
            refusal: "Enter a number".into(),
            increase: "Increase".into(),
            decrease: "Decrease".into(),
        }
    }
}

/// A number, and the text that is being typed for it. The number follows the text once that is
/// done: by Enter, by leaving the field or by a step.
#[derive(Clone, Debug)]
pub struct NumberField {
    /// What stands in the field.
    pub text: TextInput,
    pub range: ValueRange,
    pub format: NumberFormat,
    pub words: NumberWords,
    /// Lets the wheel step the number while the field has the focus.
    pub wheel: bool,
    value: Option<f64>,
    refused: bool,
    focused: bool,
    /// How far the wheel has turned since the last step.
    turned: f32,
}

impl NumberField {
    pub fn new(range: ValueRange, value: Option<f64>) -> Self {
        let mut field = Self {
            text: TextInput::default(),
            range,
            format: NumberFormat::default(),
            words: NumberWords::default(),
            wheel: false,
            value: None,
            refused: false,
            focused: false,
            turned: 0.0,
        };
        field.set(value);
        field
    }

    #[must_use]
    pub fn with_format(mut self, format: NumberFormat) -> Self {
        self.format = format;
        self.show();
        self
    }

    /// There is none while the field is empty.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Whether the text was done and is no number.
    pub fn is_refused(&self) -> bool {
        self.refused
    }

    /// Whether the text says something else than the number.
    pub fn is_edited(&self) -> bool {
        self.text.text() != self.shown()
    }

    /// Takes the nearest number in the range, or none.
    pub fn set(&mut self, value: Option<f64>) {
        self.value = value.and_then(|value| self.range.fit(value));
        self.show();
    }

    fn shown(&self) -> String {
        self.value
            .map_or_else(String::new, |value| self.format.write(value))
    }

    fn show(&mut self) {
        self.refused = false;
        let fixed = self.text.is_read_only();
        self.text.set_read_only(false);
        self.text.apply(TextCommand::ReplaceAll(self.shown()));
        self.text.set_read_only(fixed);
    }

    /// Takes the text as it stands. One that is no number stays, and the field says so.
    pub fn commit(&mut self) {
        // A number that is written with fewer digits than it has keeps them.
        if !self.is_edited() {
            self.show();
        } else if self.text.text().trim().is_empty() {
            self.set(None);
        } else if let Some(value) = self.format.read(self.text.text()) {
            self.set(Some(value));
        } else {
            self.refused = true;
        }
    }

    /// The number that steps start from: the one in the text, if it is one.
    fn from(&self) -> f64 {
        let typed = self.is_edited().then(|| self.format.read(self.text.text()));
        typed.flatten().or(self.value).unwrap_or(0.0)
    }

    fn stepped(&self, event: StepEvent) -> Option<f64> {
        let by = match event {
            StepEvent::Increment => self.range.step,
            StepEvent::Decrement => -self.range.step,
        };
        self.range.stepped(self.from(), by)
    }

    pub fn step(&mut self, event: StepEvent) {
        if let Some(value) = self.stepped(event) {
            self.set(Some(value));
        }
    }

    fn key(&mut self, event: &KeyEvent) {
        use NamedKey::{ArrowDown, ArrowUp, Enter, Escape, PageDown, PageUp};
        match event.key {
            Key::Named(ArrowUp | ArrowDown | PageUp | PageDown) if !self.text.is_read_only() => {
                if let Some(value) = self.range.go(event, self.from()) {
                    self.set(Some(value));
                    event.prevent_default();
                }
            },
            Key::Named(Enter) if !event.is_shortcut() => self.commit(),
            Key::Named(Escape) if self.is_edited() => {
                self.show();
                event.prevent_default();
            },
            _ => self.typed(event),
        }
    }

    fn typed(&mut self, event: &KeyEvent) {
        self.text.apply_key(event, TextFieldMode::SingleLine);
        // Whoever asks for a whole text won't leave the field afterwards.
        if event.replaces_all() {
            self.commit();
        }
        self.refused &= self.is_edited() && self.format.read(self.text.text()).is_none();
    }

    fn turn(&mut self, event: &WheelEvent) {
        let held = event.modifiers.ctrl || self.text.is_read_only();
        if !self.wheel || !self.focused || held || event.delta.1 == 0.0 {
            return;
        }
        event.prevent_default();
        self.turned += event.delta.1;
        if self.turned.abs() >= WHEEL_STEP {
            self.step(match self.turned > 0.0 {
                true => StepEvent::Decrement,
                false => StepEvent::Increment,
            });
            self.turned = 0.0;
        }
    }

    fn focus(&mut self, event: FocusEvent) {
        self.focused = event.phase == FocusPhase::Gained;
        self.turned = 0.0;
        if !self.focused {
            self.commit();
        }
    }

    fn described<Seq>(&self, field: El<Seq, Self, ()>, fixed: bool) -> El<Seq, Self, ()> {
        let mut field = field
            .attr("role", "spinbutton")
            .attr("data-cambium-set-value", (!fixed).to_string())
            .attr("data-cambium-step", number(self.range.step))
            .attr("data-cambium-page-step", number(self.range.page));
        for (name, bound) in [
            ("aria-valuemin", self.range.min),
            ("aria-valuemax", self.range.max),
        ] {
            if bound.is_finite() {
                field = field.attr(name, number(bound));
            }
        }
        match self.value {
            Some(value) => field.attr("aria-valuenow", number(value)),
            None => field,
        }
    }

    /// Steps with a press. Tab passes the button over, since the keys in the field do the same.
    fn step_button(
        &self,
        spec: &FieldSpec,
        event: StepEvent,
        fixed: bool,
    ) -> impl View<Self, (), GenetCtx, Element = GenetElement> + use<> {
        let (sign, word) = match event {
            StepEvent::Increment => ("+", &self.words.increase),
            StepEvent::Decrement => ("\u{2212}", &self.words.decrease),
        };
        let leads_nowhere = self.stepped(event) == self.value && !self.is_edited();
        button(sign, move |field: &mut Self, _| field.step(event))
            .attr("class", "number-field-step")
            .attr("aria-label", format!("{word} {}", spec.label))
            .attr("aria-controls", part("field"))
            .attr("tabindex", "-1")
            .attr(FOCUS_FOR_ATTRIBUTE, part("field"))
            .disabled(fixed || leads_nowhere)
    }
}

/// The field, a button for a step down and one for a step up, with the label and the notes of the
/// form around them.
pub fn number_field(
    state: &NumberField,
    spec: &FieldSpec,
) -> impl View<NumberField, (), GenetCtx, Element = GenetElement> + use<> {
    let mut spec = spec.clone();
    if state.refused && spec.error.is_none() {
        spec.error = Some(state.words.refusal.clone());
    }
    let fixed = spec.disabled || state.text.is_read_only();
    let unit = Some(state.format.unit.trim()).filter(|unit| !unit.is_empty());
    let field = spec.tied(spec.field(&state.text), unit.map(|unit| ("unit", unit)));
    let field = state.described(field, fixed);
    let field = on_key(field, |field: &mut NumberField, event: KeyEvent| {
        field.key(&event)
    });
    let field = on_value(field, |field: &mut NumberField, event: ValueEvent| {
        field.set(Some(event.value));
    });
    let field = on_step(field, NumberField::step);
    let field = on_wheel(field, |field: &mut NumberField, event: WheelEvent| {
        field.turn(&event)
    });
    let field = on_focus(field, NumberField::focus);
    let unit = unit.map(|unit| {
        el::<_, NumberField, ()>("span", unit.to_owned())
            .attr("class", "number-field-unit")
            .attr("id", part("unit"))
    });
    let steps = [StepEvent::Decrement, StepEvent::Increment];
    let [down, up] = steps.map(|event| state.step_button(&spec, event, fixed));
    spec.framed(el("div", (field, unit, down, up)).attr("class", "number-field"))
}

#[cfg(test)]
mod tests;
