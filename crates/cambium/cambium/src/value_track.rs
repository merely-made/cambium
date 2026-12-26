//! What a slider does, whoever holds its value.
use meristem::ViewSequence;

use crate::component::ComponentView;
use crate::value_range::number;
use crate::{
    DISABLED_ATTRIBUTE, El, GenetCtx, GenetElement, Key, KeyEvent, NamedKey, Orientation,
    PointerButton, PointerEvent, PointerPhase, RangeScrubberEvent, ValueEvent, ValueRange, on_key,
    on_pointer, on_value,
};

/// The value before the drag that is under way.
pub(crate) type Held = Option<f64>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ValueTrack {
    pub range: ValueRange,
    pub value: f64,
    pub text: String,
    pub label: String,
    pub orientation: Orientation,
    pub disabled: bool,
}

impl ValueTrack {
    /// Makes an element the slider itself. A drag previews and its release commits. Escape or a
    /// cancel goes back to the value before it. Keys and requests commit at once.
    pub(crate) fn on<Seq>(
        &self,
        element: El<Seq, Held, RangeScrubberEvent>,
    ) -> ComponentView<Held, RangeScrubberEvent>
    where
        Seq: ViewSequence<Held, RangeScrubberEvent, GenetCtx, GenetElement> + 'static,
    {
        let (dragged, stepped, range) = (self.clone(), self.clone(), self.range);
        let pointer = on_pointer(
            self.described(element),
            move |held: &mut Held, event: PointerEvent| {
                if event.phase == PointerPhase::Down {
                    let primary = event.button == PointerButton::Primary;
                    *held = primary.then_some(dragged.value);
                }
                let before = (*held)?;
                if matches!(event.phase, PointerPhase::Up | PointerPhase::Cancel) {
                    *held = None;
                }
                match event.phase {
                    PointerPhase::Cancel => Some(RangeScrubberEvent::Preview(before)),
                    PointerPhase::Up => dragged.at(&event).map(RangeScrubberEvent::Commit),
                    _ => dragged.at(&event).map(RangeScrubberEvent::Preview),
                }
            },
        );
        let keyed = on_key(pointer, move |held: &mut Held, event: KeyEvent| {
            let change = match event.key {
                Key::Named(NamedKey::Escape) => RangeScrubberEvent::Preview(held.take()?),
                _ => RangeScrubberEvent::Commit(stepped.range.go(&event, stepped.value)?),
            };
            event.prevent_default();
            Some(change)
        });
        Box::new(on_value(
            keyed.focusable(!self.disabled),
            move |_: &mut Held, event: ValueEvent| {
                range.fit(event.value).map(RangeScrubberEvent::Commit)
            },
        ))
    }

    /// The value under the pointer.
    fn at(&self, event: &PointerEvent) -> Option<f64> {
        let (width, height) = event.size;
        let (along, length) = match self.orientation {
            Orientation::Horizontal if self.range.right_to_left => (width - event.local.0, width),
            Orientation::Horizontal => (event.local.0, width),
            Orientation::Vertical => (height - event.local.1, height),
        };
        let fraction = f64::from(along / length);
        (length > 0.0 && fraction.is_finite()).then(|| self.range.at(fraction))?
    }

    fn described<Seq>(
        &self,
        element: El<Seq, Held, RangeScrubberEvent>,
    ) -> El<Seq, Held, RangeScrubberEvent> {
        let range = &self.range;
        let element = element
            .attr("role", "slider")
            .attr("aria-label", self.label.clone())
            .attr("aria-orientation", self.orientation.as_str())
            .attr("aria-valuemin", number(range.min))
            .attr("aria-valuemax", number(range.max))
            .attr("aria-valuenow", number(self.value))
            .attr("aria-valuetext", self.text.clone())
            .attr("data-cambium-set-value", (!self.disabled).to_string())
            .attr("data-cambium-step", number(range.step))
            .attr("data-cambium-page-step", number(range.page));
        if self.disabled {
            element
                .attr("aria-disabled", "true")
                .attr(DISABLED_ATTRIBUTE, "")
        } else {
            element.attr("tabindex", "0")
        }
    }

    /// Where the thumb goes along the track, as a declaration.
    pub(crate) fn place(&self) -> String {
        let edge = match self.orientation {
            Orientation::Horizontal if self.range.right_to_left => "right",
            Orientation::Horizontal => "left",
            Orientation::Vertical => "bottom",
        };
        format!("{edge}: {}%;", number(self.percent(self.value)))
    }

    /// How far along a value is, to a few digits, so that a style is the same on every machine.
    pub(crate) fn percent(&self, value: f64) -> f64 {
        (self.range.fraction(value) * 100_000_000.0).round() / 1_000_000.0
    }
}
