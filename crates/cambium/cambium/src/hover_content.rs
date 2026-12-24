//! Content that shows while the pointer is over something or it has the focus, as a tooltip does.
use std::time::Duration;

use crate::operation::{OnOperation, Operation, OperationKind, on_operation};
use crate::{ElementView, OptionalAction};

/// Whether the content that goes with an element is to show now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoverContent {
    pub shown: bool,
}

impl Operation for HoverContent {
    const KIND: OperationKind = OperationKind::HoverContent;
}

/// How long the pointer rests on something before its content shows, and how long that stays once
/// the pointer has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoverDelays {
    pub show: Duration,
    pub hide: Duration,
}

impl Default for HoverDelays {
    fn default() -> Self {
        Self {
            show: Duration::from_millis(500),
            hide: Duration::from_millis(300),
        }
    }
}

/// A runner has no clock. It asks its host to come back with `id` after a while.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wake {
    pub id: u64,
    pub after: Duration,
}

/// Tells an element when the content that goes with it is to show. It holds both that content and
/// what the content is about, and shows it while the pointer is over either or a key brought the
/// focus there. Escape and a press put it away until the pointer or the focus comes back.
pub fn on_hover_content<V, State, Action, OA, F>(
    child: V,
    handler: F,
) -> OnOperation<V, State, Action, HoverContent, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, HoverContent) -> OA + 'static,
{
    on_operation(child, handler)
}
