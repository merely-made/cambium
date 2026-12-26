use crate::component::{ComponentView, component};
use crate::pod::GenetElement;
use crate::value_range::number;
use crate::value_track::{Held, ValueTrack};
use crate::{
    FOCUS_FOR_ATTRIBUTE, GenetCtx, Orientation, PointerClick, ValueRange, View, clickable, el,
    part, with_ids,
};

#[derive(Clone, Debug, PartialEq)]
pub struct RangeScrubberPin {
    pub value: f64,
    pub label: String,
}

impl RangeScrubberPin {
    pub fn new(value: f64, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RangeScrubber {
    pub min: f64,
    pub max: f64,
    pub value: f64,
    pub step: f64,
    pub page_step: f64,
    pub label: String,
    pub pins: Vec<RangeScrubberPin>,
    pub disabled_reason: Option<String>,
    pub value_text: Option<String>,
}

impl RangeScrubber {
    pub fn new(min: f64, max: f64, value: f64) -> Self {
        Self {
            min,
            max,
            value,
            step: 1.0,
            page_step: 10.0,
            label: "Value".into(),
            pins: Vec::new(),
            disabled_reason: None,
            value_text: None,
        }
    }

    pub fn with_steps(mut self, step: f64, page_step: f64) -> Self {
        self.step = step;
        self.page_step = page_step;
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_value_text(mut self, text: impl Into<String>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    pub fn with_pins(mut self, pins: impl IntoIterator<Item = RangeScrubberPin>) -> Self {
        self.pins = pins.into_iter().collect();
        self
    }

    pub fn disabled(mut self, reason: impl Into<String>) -> Self {
        self.disabled_reason = Some(reason.into());
        self
    }

    fn range(&self) -> ValueRange {
        ValueRange::new(self.min, self.max).with_steps(self.step, self.page_step)
    }

    pub fn is_valid(&self) -> bool {
        self.range().is_valid()
    }

    pub fn is_disabled(&self) -> bool {
        !self.is_valid() || self.disabled_reason.is_some()
    }

    pub fn reconcile(&self, input: f64) -> Option<f64> {
        self.range().fit(input).filter(|_| self.is_valid())
    }

    /// Why it can't be used, if it can't.
    fn reason(&self) -> String {
        match &self.disabled_reason {
            Some(reason) => reason.clone(),
            None if self.is_valid() => String::new(),
            None => "Range inputs are invalid.".into(),
        }
    }

    fn track(&self) -> ValueTrack {
        let or = |number: f64, other: f64| if number.is_finite() { number } else { other };
        let min = or(self.min, 0.0);
        let range = ValueRange {
            min,
            max: or(self.max, min),
            step: or(self.step, 0.0),
            page: or(self.page_step, 0.0),
            ..self.range()
        };
        let value = self.reconcile(self.value).unwrap_or(min);
        let text = self.value_text.clone().unwrap_or_else(|| {
            let mut pins = self.pins.iter();
            let here = pins.find(|pin| self.reconcile(pin.value) == Some(value));
            let number = number(value);
            here.map_or(number.clone(), |pin| format!("{number}, {}", pin.label))
        });
        ValueTrack {
            range,
            value,
            text,
            label: self.label.clone(),
            orientation: Orientation::Horizontal,
            disabled: self.is_disabled(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RangeScrubberEvent {
    /// The value while it is being dragged, and the one before when the drag is called off.
    Preview(f64),
    Commit(f64),
}

impl RangeScrubberEvent {
    pub fn value(self) -> f64 {
        match self {
            Self::Preview(value) | Self::Commit(value) => value,
        }
    }
}

impl crate::Action for RangeScrubberEvent {}

/// A slider whose value the app holds. Its pins are buttons beside it that go to their values.
pub fn range_scrubber<State, Action, OA, F>(
    props: RangeScrubber,
    on_event: F,
) -> impl View<State, Action, GenetCtx, Element = GenetElement>
where
    State: 'static,
    Action: 'static,
    OA: crate::OptionalAction<Action> + 'static,
    F: Fn(&mut State, RangeScrubberEvent) -> OA + 'static,
{
    component(
        props,
        |_: &RangeScrubber| None,
        |_: &RangeScrubber, _: &RangeScrubber, _: &mut Held| {},
        |props: &RangeScrubber, _: &Held| scrubber(props),
        on_event,
    )
}

fn scrubber(props: &RangeScrubber) -> ComponentView<Held, RangeScrubberEvent> {
    let track = props.track();
    let rail = el::<_, Held, RangeScrubberEvent>("div", el("div", ()))
        .attr("class", "range-scrubber-track")
        .attr("aria-hidden", "true")
        .attr(
            "style",
            format!(
                "position: relative; --range-scrubber-thumb: {:.6}%;",
                track.percent(track.value)
            ),
        );
    let mut control = el("div", rail)
        .attr("id", part("control"))
        .attr("class", "range-scrubber-control")
        .attr("data-step", number(track.range.step))
        .attr("data-page-step", number(track.range.page));
    if track.disabled {
        control = control.attr("aria-description", props.reason());
    }
    let pins = props.pins.iter().filter_map(|pin| {
        let value = props.reconcile(pin.value)?;
        let go = move |_: &mut Held, _: PointerClick| RangeScrubberEvent::Commit(value);
        let mark = el("span", pin.label.clone())
            .attr("class", "range-scrubber-pin")
            .attr("role", "button")
            .attr("data-value", number(value))
            .attr("style", pin_style(track.percent(value)))
            // The slider's keys reach the same values, so Tab stops there alone.
            .attr("tabindex", "-1")
            .attr(FOCUS_FOR_ATTRIBUTE, part("control"));
        Some(clickable(mark, go).disabled(track.disabled))
    });
    let pins = pins.collect::<Vec<_>>();
    let any = !pins.is_empty();
    let mut marks = el("div", pins).attr("class", "range-scrubber-pins");
    if any {
        marks = marks
            .attr("role", "group")
            .attr("aria-labelledby", part("control"));
    }
    let reason = el::<_, Held, RangeScrubberEvent>("span", props.reason())
        .attr("class", "range-scrubber-disabled-reason")
        .attr("aria-live", "polite");
    let class = match track.disabled {
        true => "range-scrubber disabled",
        false => "range-scrubber",
    };
    Box::new(with_ids(
        el("div", (track.on(control), marks, reason)).attr("class", class),
    ))
}

/// Puts a pin where its value is. The sheet moves it back by the same part of its own width, so the
/// words of the first and the last one end with the track. It starts from the nearer end, because a
/// box counts for scrolling where it was before it is moved.
fn pin_style(at: f64) -> String {
    let (side, at) = match at > 50.0 {
        true => ("end", ((at - 100.0) * 1e6).round() / 1e6),
        false => ("start", at),
    };
    let from = at.abs();
    format!("inset-inline-{side}: {from}%; --range-scrubber-pin: {at}%;")
}

#[cfg(test)]
mod tests;
