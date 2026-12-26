use crate::component::component;
use crate::pod::GenetElement;
use crate::value_track::{Held, ValueTrack};
use crate::{El, GenetCtx, Orientation, RangeScrubberEvent, ValueRange, ValueText, View, el};

/// A value on a track, which keeps itself. With [`crate::range_scrubber`] the app holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Slider {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub page_step: f32,
    /// Leaves out what lies between the steps, while dragging too.
    pub snaps: bool,
    pub label: String,
    pub text: ValueText,
    /// Upright, the lowest value is at the bottom.
    pub orientation: Orientation,
    /// The lowest value is at the right.
    pub right_to_left: bool,
    pub disabled: bool,
}

impl Slider {
    /// From 0 to 1, said as a percentage.
    pub fn new(value: f32) -> Self {
        Self::between(0.0, 1.0, value).with_text(ValueText::Percent)
    }

    /// Between two bounds, in a hundred steps.
    pub fn between(min: f32, max: f32, value: f32) -> Self {
        let max = max.max(min);
        Self {
            value: value.max(min).min(max),
            min,
            max,
            step: (max - min) / 100.0,
            page_step: (max - min) / 10.0,
            snaps: false,
            label: "Value".into(),
            text: ValueText::Number,
            orientation: Orientation::Horizontal,
            right_to_left: false,
            disabled: false,
        }
    }

    pub fn with_steps(mut self, step: f32, page_step: f32) -> Self {
        let within = |step: f32| step.min(self.max - self.min).max(0.0);
        (self.step, self.page_step) = (within(step), within(page_step));
        self
    }

    /// Leaves out what lies between the steps.
    pub fn snapping(mut self) -> Self {
        self.snaps = true;
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_text(mut self, text: ValueText) -> Self {
        self.text = text;
        self
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn track(&self) -> ValueTrack {
        let range = ValueRange {
            min: exact(self.min),
            max: exact(self.max),
            step: exact(self.step),
            page: exact(self.page_step),
            snaps: self.snaps,
            right_to_left: self.right_to_left,
        };
        let value = range.fit(exact(self.value)).unwrap_or(range.min);
        ValueTrack {
            text: self.text.say(&range, value),
            range,
            value,
            label: self.label.clone(),
            orientation: self.orientation,
            disabled: self.disabled || range.min >= range.max,
        }
    }
}

impl Default for Slider {
    fn default() -> Self {
        Self::new(0.0)
    }
}

/// The decimal number that an `f32` stands for: 0.35, and not 0.3499999940395355.
fn exact(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
}

pub fn slider(state: &Slider) -> impl View<Slider, (), GenetCtx, Element = GenetElement> + use<> {
    track_with_thumb(state.track(), |slider: &mut Slider, value| {
        slider.value = value as f32;
    })
}

pub(crate) fn track_with_thumb<State: 'static>(
    track: ValueTrack,
    set: impl Fn(&mut State, f64) + 'static,
) -> impl View<State, (), GenetCtx, Element = GenetElement> {
    component(
        track,
        |_: &ValueTrack| None,
        |_: &ValueTrack, _: &ValueTrack, _: &mut Held| {},
        |track: &ValueTrack, _: &Held| track.on(thumb_on_track(track)),
        move |state: &mut State, event: RangeScrubberEvent| set(state, event.value()),
    )
}

fn thumb_on_track<State: 'static, Action: 'static>(
    track: &ValueTrack,
) -> El<El<(), State, Action>, State, Action> {
    let thumb = el("div", ())
        .attr("class", "slider-thumb")
        .attr("style", format!("position: absolute; {}", track.place()));
    let mut class = String::from("slider-track");
    for (is, name) in [
        (track.orientation == Orientation::Vertical, " vertical"),
        (track.range.right_to_left, " mirrored"),
        (track.disabled, " disabled"),
    ] {
        class.push_str(if is { name } else { "" });
    }
    el("div", thumb)
        .attr("class", class)
        .attr("style", "position: relative;")
}

#[cfg(test)]
mod tests;
