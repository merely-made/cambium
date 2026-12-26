//! The line between two neighbours, which gives one of them the room that it takes from the other.
use crate::carry::{Carry, CarryStep, HELD_ATTRIBUTE};
use crate::component::{ComponentView, component};
use crate::value_range::number;
use crate::{
    Action, AttrValue, FocusEvent, FocusPhase, GenetCtx, GenetElement, HoverEvent, KeyEvent,
    NamedKey, OptionalAction, Orientation, PointerArea, PointerEvent, Propagation, ValueEvent,
    View, el, on_focus, on_hover, on_key, on_pointer, on_value,
};

/// Where the two neighbours lie among the others along their split.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Between {
    /// Lengths that no line changes, as those of rails: in front of the two, and in all.
    pub fixed: (f32, f32),
    /// Lines in front of the two, and in all.
    pub lines: (usize, usize),
    /// Parts of the room that is left: in front of the two, of the two, and in all.
    pub parts: (f32, f32, f32),
}

impl Between {
    /// Nothing else lies along the split.
    pub(crate) const ALONE: Self = Self {
        fixed: (0.0, 0.0),
        lines: (0, 1),
        parts: (0.0, 1.0, 1.0),
    };

    /// The share of the first neighbour that puts the line at a place.
    fn share_at(&self, place: f32, thickness: f32, length: f32) -> Option<f32> {
        let (before, two, all) = self.parts;
        let room = length - self.fixed.1 - self.lines.1 as f32 * thickness;
        // Parts that make less than one whole leave the rest of the room empty.
        let part = room / all.max(1.0);
        let start = self.fixed.0 + self.lines.0 as f32 * thickness + before * part;
        let share = (place - start) / (two * part);
        share.is_finite().then_some(share)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Divider {
    /// How the line lies. An upright one goes left and right.
    pub orientation: Orientation,
    /// The first neighbour's part of what the two have, from 0 to 1.
    pub share: f32,
    /// What each of the two keeps at least.
    pub least: f32,
    /// How far an arrow key goes, and how far it goes with Shift.
    pub steps: (f32, f32),
    pub between: Between,
    /// The first neighbour's name and id.
    pub label: String,
    pub controls: AttrValue,
    pub class: &'static str,
    pub attrs: Vec<(&'static str, String)>,
}

/// The first neighbour's new share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Share(pub f32);

impl Action for Share {}

#[derive(Default)]
struct Grip {
    carry: Carry,
    /// Where on the line the pointer took it.
    at: f32,
    /// The share to go back to.
    before: f32,
    /// The share that the first neighbour had before Enter folded it.
    unfolded: Option<f32>,
}

impl Divider {
    fn fit(&self, share: f32) -> f32 {
        share.clamp(self.least, 1.0 - self.least)
    }

    fn along(&self, (x, y): (f32, f32)) -> f32 {
        match self.orientation {
            Orientation::Vertical => x,
            Orientation::Horizontal => y,
        }
    }

    /// How far a place is from the first neighbour's side of something so large.
    fn from_first(&self, prop: &Propagation, at: (f32, f32), size: (f32, f32)) -> f32 {
        self.along((prop.from_start(at.0, size.0), at.1))
    }

    /// The share that puts the line under the pointer.
    fn under(
        &self,
        grip: &Grip,
        prop: &Propagation,
        area: Option<PointerArea>,
        size: (f32, f32),
    ) -> Option<Share> {
        let area = area?;
        let place = self.from_first(prop, area.local, area.size) - grip.at;
        let (thickness, length) = (self.along(size), self.along(area.size));
        let share = self.between.share_at(place, thickness, length)?;
        self.moved(self.fit(share))
    }

    /// Nobody hears of a line that stays where it is.
    fn moved(&self, share: f32) -> Option<Share> {
        (share != self.share).then_some(Share(share))
    }

    fn pointer(&self, grip: &mut Grip, event: PointerEvent) -> Option<Share> {
        let step = grip.carry.pointer(&event)?;
        event.prop.prevent_default();
        match step {
            CarryStep::Touched => {
                grip.at = self.from_first(&event.prop, event.local, event.size);
                grip.before = self.share;
                None
            },
            CarryStep::Moved => self.under(grip, &event.prop, event.area, event.size),
            CarryStep::PutBack => self.moved(grip.before),
            CarryStep::TakenUp | CarryStep::PutDown => None,
        }
    }

    fn key(&self, grip: &mut Grip, event: &KeyEvent) -> Option<Share> {
        let key = event.reading_key()?;
        if event.is_shortcut() {
            return None;
        }
        let by = if event.mods.shift {
            self.steps.1
        } else {
            self.steps.0
        };
        let share = match (key, self.orientation) {
            (NamedKey::ArrowLeft, Orientation::Vertical)
            | (NamedKey::ArrowUp, Orientation::Horizontal) => self.share - by,
            (NamedKey::ArrowRight, Orientation::Vertical)
            | (NamedKey::ArrowDown, Orientation::Horizontal) => self.share + by,
            (NamedKey::Home, _) => 0.0,
            (NamedKey::End, _) => 1.0,
            (NamedKey::Escape, _) if grip.carry != Carry::Free => {
                grip.carry = Carry::Free;
                event.prevent_default();
                return self.moved(grip.before);
            },
            (NamedKey::Enter, _) => {
                event.prevent_default();
                if grip.carry.let_go() {
                    return None;
                }
                self.fold(grip)
            },
            _ => return None,
        };
        event.prevent_default();
        // Adding steps leaves digits behind that nobody asked for.
        self.moved(self.fit((share * 10_000.0).round() / 10_000.0))
    }

    /// Gives the first neighbour as little as it can have, or what it had before that.
    fn fold(&self, grip: &mut Grip) -> f32 {
        if self.share <= self.least {
            return grip.unfolded.take().unwrap_or(0.5);
        }
        grip.unfolded = Some(self.share);
        self.least
    }

    fn view(&self, grip: &Grip) -> ComponentView<Grip, Share> {
        let percent = |share: f32| number(f64::from(share * 100.0).round());
        let mut line = el("div", grip.carry.cover())
            .attr("class", self.class)
            .attr("role", "separator")
            .attr("aria-orientation", self.orientation.as_str())
            .attr("aria-label", self.label.clone())
            .attr("aria-controls", self.controls.clone())
            .attr("aria-valuemin", percent(self.least))
            .attr("aria-valuemax", percent(1.0 - self.least))
            .attr("aria-valuenow", percent(self.share))
            .attr("aria-valuetext", format!("{}%", percent(self.share)))
            .attr("data-cambium-set-value", "true")
            .attr("data-cambium-step", percent(self.steps.0))
            .attr("data-cambium-page-step", percent(self.steps.1))
            .attr("tabindex", "0");
        for (name, value) in &self.attrs {
            line = line.attr(*name, value.clone());
        }
        if grip.carry.is_moving() {
            line = line.attr(HELD_ATTRIBUTE, "");
        }
        let (dragged, carried, keyed) = (self.clone(), self.clone(), self.clone());
        let least = self.least;
        let line = on_pointer(line, move |grip: &mut Grip, event: PointerEvent| {
            dragged.pointer(grip, event)
        });
        let line = on_hover(line, move |grip: &mut Grip, event: HoverEvent| {
            let follows = grip.carry.follows(&event);
            follows.then(|| carried.under(grip, &event.prop, event.area, event.size))?
        });
        let line = on_key(line, move |grip: &mut Grip, event: KeyEvent| {
            keyed.key(grip, &event)
        });
        let line = on_focus(line, |grip: &mut Grip, event: FocusEvent| {
            if event.phase == FocusPhase::Lost {
                grip.carry = Carry::Free;
            }
        });
        Box::new(on_value(line, move |_: &mut Grip, event: ValueEvent| {
            let share = event.value as f32 / 100.0;
            share
                .is_finite()
                .then(|| Share(share.clamp(least, 1.0 - least)))
        }))
    }
}

/// A line that takes the focus and has the first neighbour's share as its value. Arrow keys along
/// its way move it, further with Shift, Home and End take it to its ends, and Enter folds the
/// first neighbour and unfolds it again. The pointer drags it, or takes it up with one press and
/// puts it down with the next. Escape puts it back.
pub(crate) fn divider<State, A, Output>(
    divider: Divider,
    on_share: impl Fn(&mut State, Share) -> Output + 'static,
) -> impl View<State, A, GenetCtx, Element = GenetElement>
where
    State: 'static,
    A: 'static,
    Output: OptionalAction<A> + 'static,
{
    component(
        divider,
        |_: &Divider| Grip::default(),
        |_: &Divider, _: &Divider, _: &mut Grip| {},
        Divider::view,
        on_share,
    )
}

#[cfg(test)]
mod tests;
