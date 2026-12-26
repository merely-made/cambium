//! A toolbar: controls that belong together and share one Tab stop.
use meristem::ViewSequence;

use crate::pod::GenetElement;
use crate::{El, GenetCtx, ONE_STOP_ATTRIBUTE, el};

/// Three or more controls for one thing, in a row. Tab stops at the one that was used last, and
/// Left and Right go from one to the next. With `aria-orientation="vertical"` Up and Down do.
///
/// That holds for everything that is only ever pressed. A text field, a slider or a list in a
/// toolbar uses the arrow keys itself, so it keeps a Tab stop of its own.
pub fn toolbar<State, Action, Seq>(
    label: impl Into<String>,
    controls: Seq,
) -> El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    el("div", controls)
        .attr("role", "toolbar")
        .attr("aria-label", label.into())
        .attr(ONE_STOP_ATTRIBUTE, "true")
}
