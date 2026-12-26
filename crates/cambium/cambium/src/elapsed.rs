//! Tells an element that a while has passed.
use std::time::Duration;

use genet_scripted_dom::NodeId;
use meristem::{MessageCtx, MessageResult, Mut, View, ViewMarker};

use crate::operation::{OnOperation, Operation, OperationKind, on_operation};
use crate::{ElementView, GenetCtx, GenetElement, OptionalAction};

/// The while that an element asked for is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elapsed;

impl Operation for Elapsed {
    const KIND: OperationKind = OperationKind::Elapsed;

    // Time passes behind a dialog as well.
    fn reaches_blocked(&self) -> bool {
        true
    }
}

pub struct OnElapsed<V, State, Action, F> {
    child: OnOperation<V, State, Action, Elapsed, F>,
    wait: Option<Duration>,
}

pub struct OnElapsedState<S> {
    child_state: S,
    node: NodeId,
}

/// Hears once that an element has been there for a while. Another `wait` begins anew, and `None`
/// waits for nothing.
pub fn on_elapsed<V, State, Action, OA, F>(
    child: V,
    wait: Option<Duration>,
    handler: F,
) -> OnElapsed<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, Elapsed) -> OA + 'static,
{
    OnElapsed {
        child: on_operation(child, handler),
        wait,
    }
}

impl<V, State, Action, F> ViewMarker for OnElapsed<V, State, Action, F> {}

type Child<V, State, Action, F> = OnOperation<V, State, Action, Elapsed, F>;

impl<V, State, Action, OA, F> View<State, Action, GenetCtx> for OnElapsed<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, Elapsed) -> OA + 'static,
{
    type ViewState =
        OnElapsedState<<Child<V, State, Action, F> as View<State, Action, GenetCtx>>::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (element, child_state) = self.child.build(ctx, app_state);
        let node = element.node;
        ctx.set_wait(node, self.wait);
        (element, OnElapsedState { child_state, node })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        self.child.rebuild(
            &prev.child,
            &mut view_state.child_state,
            ctx,
            element.reborrow_mut(),
            app_state,
        );
        let node = *element.node;
        if node != view_state.node {
            ctx.set_wait(view_state.node, None);
            view_state.node = node;
        }
        ctx.set_wait(node, self.wait);
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.set_wait(view_state.node, None);
        self.child
            .teardown(&mut view_state.child_state, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.child
            .message(&mut view_state.child_state, message, element, app_state)
    }
}

impl<V, State, Action, OA, F> ElementView<State, Action> for OnElapsed<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, Elapsed) -> OA + 'static,
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_page::{Page, PageView};
    use crate::{FocusScope, el, focus_scope};

    const SECOND: Duration = Duration::from_secs(1);

    #[derive(Default)]
    struct Timer {
        wait: Option<Duration>,
        gone: bool,
        dialog: bool,
        heard: usize,
    }

    fn view(timer: &Timer) -> PageView<Timer> {
        let waits = (!timer.gone).then(|| {
            on_elapsed(
                el("div", "Saved"),
                timer.wait,
                |timer: &mut Timer, _: Elapsed| {
                    timer.heard += 1;
                },
            )
        });
        let dialog = timer
            .dialog
            .then(|| focus_scope(el("div", "Sure?"), FocusScope::modal()));
        Box::new(el("div", (waits, dialog)))
    }

    fn asked(page: &mut Page<Timer>) -> Vec<(u64, Duration)> {
        let wakes = page.runner.take_wakes();
        wakes
            .into_iter()
            .map(|wake| (wake.id, wake.after))
            .collect()
    }

    fn after(page: &mut Page<Timer>, wait: Option<Duration>) -> Vec<(u64, Duration)> {
        page.runner.update(|timer| timer.wait = wait);
        asked(page)
    }

    #[test]
    fn it_hears_once_that_its_time_is_over() {
        let mut page = Page::new(Timer::default(), view);
        assert_eq!(asked(&mut page), []);
        let [(id, SECOND)] = after(&mut page, Some(SECOND))[..] else {
            panic!("it asks to be woken")
        };
        page.runner.update(|_| {});
        assert_eq!(asked(&mut page), [], "it has asked already");
        page.runner.dispatch_wake(id);
        assert!(page.runner.outcome().was_taken());
        assert_eq!(page.state().heard, 1);
        page.runner.dispatch_wake(id);
        assert_eq!(page.state().heard, 1);
        assert_eq!(asked(&mut page), [], "it stays, and has heard");
    }

    #[test]
    fn another_while_begins_anew_and_none_waits_for_nothing() {
        let mut page = Page::new(Timer::default(), view);
        let first = after(&mut page, Some(SECOND))[0].0;
        let second = after(&mut page, Some(SECOND * 2))[0];
        assert_eq!(second.1, SECOND * 2);
        page.runner.dispatch_wake(first);
        assert_eq!(page.state().heard, 0, "that one is over");

        assert_eq!(after(&mut page, None), []);
        page.runner.dispatch_wake(second.0);
        assert_eq!(page.state().heard, 0);

        let third = after(&mut page, Some(SECOND * 2))[0].0;
        page.runner.update(|timer| timer.gone = true);
        page.runner.dispatch_wake(third);
        assert_eq!(page.state().heard, 0, "nothing is there to hear it");
    }

    #[test]
    fn time_passes_behind_a_dialog() {
        let mut page = Page::new(Timer::default(), view);
        let id = after(&mut page, Some(SECOND))[0].0;
        page.runner.update(|timer| timer.dialog = true);
        page.runner.dispatch_wake(id);
        assert_eq!(page.state().heard, 1);
    }
}
