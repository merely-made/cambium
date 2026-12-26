//! Moves a thing by a drag, or by one press that takes it up and another that puts it down.
use crate::{El, HoverEvent, HoverPhase, PointerButton, PointerEvent, PointerPhase, el};

/// How far a press goes before it is a drag.
const SLOP: f32 = 3.0;

/// Says that the pointer moves an element, or that the next press puts it down.
pub(crate) const HELD_ATTRIBUTE: &str = "data-cambium-held";

/// How the pointer has hold of a thing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Carry {
    #[default]
    Free,
    /// Pressed, and not moved since.
    Pressed { at: (f32, f32) },
    /// Moves with the button held.
    Dragged,
    /// Moves without a button, until the next press.
    Carried,
}

/// What the pointer has just done to the thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CarryStep {
    /// Pressed it. It has not moved yet.
    Touched,
    /// Took it up. The next press puts it down, wherever that is made.
    TakenUp,
    /// Moved it to where the pointer is.
    Moved,
    /// Left it where it is.
    PutDown,
    /// Called the move off.
    PutBack,
}

impl Carry {
    pub(crate) fn pointer(&mut self, event: &PointerEvent) -> Option<CarryStep> {
        let (next, step) = match (event.phase, *self) {
            // A control inside the thing keeps what is pressed on it.
            (PointerPhase::Down, _)
                if event.button != PointerButton::Primary || event.on_control =>
            {
                return None;
            },
            (PointerPhase::Down, Self::Carried) => (Self::Dragged, CarryStep::Moved),
            (PointerPhase::Down, _) => (Self::Pressed { at: event.local }, CarryStep::Touched),
            (PointerPhase::Move, Self::Pressed { at }) => {
                let (x, y) = event.local;
                if (x - at.0).hypot(y - at.1) <= SLOP {
                    return None;
                }
                (Self::Dragged, CarryStep::Moved)
            },
            (PointerPhase::Move, Self::Dragged) => (Self::Dragged, CarryStep::Moved),
            (PointerPhase::Up, Self::Pressed { .. }) => (Self::Carried, CarryStep::TakenUp),
            (PointerPhase::Up, Self::Dragged) => (Self::Free, CarryStep::PutDown),
            (PointerPhase::Cancel, held) if held != Self::Free => (Self::Free, CarryStep::PutBack),
            _ => return None,
        };
        *self = next;
        Some(step)
    }

    /// Whether the thing goes along with a pointer that holds no button.
    pub(crate) fn follows(&self, event: &HoverEvent) -> bool {
        *self == Self::Carried && event.phase != HoverPhase::Leave
    }

    /// Whether the pointer had hold of the thing until now.
    pub(crate) fn let_go(&mut self) -> bool {
        std::mem::take(self) != Self::Free
    }

    /// Whether the thing is on the move, for a look of its own.
    pub(crate) fn is_moving(&self) -> bool {
        matches!(self, Self::Dragged | Self::Carried)
    }

    /// Lies over the whole window while the thing is carried, so that the next press comes to it.
    pub(crate) fn cover<State: 'static, Action: 'static>(&self) -> Option<El<(), State, Action>> {
        const STYLE: &str = "position:fixed;left:0px;top:0px;right:0px;bottom:0px;z-index:300;";
        let cover = el("div", ()).attr("class", "carry-cover");
        (*self == Self::Carried).then(|| cover.attr("style", STYLE))
    }
}

#[cfg(test)]
mod tests;
