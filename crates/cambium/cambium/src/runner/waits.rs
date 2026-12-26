//! Comes back to the elements that asked for it after a while.
use std::time::Duration;

use super::*;
use crate::Wake;
use crate::elapsed::Elapsed;

/// What an element waits for. It keeps its place when that is over, so as not to begin again.
pub(super) struct Wait {
    node: NodeId,
    after: Duration,
    wake: Option<u64>,
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    fn settle_waits(&mut self) {
        let Self {
            ctx,
            waits,
            hover_contents,
            ..
        } = self;
        let asked = ctx.waits();
        waits.retain(|wait| asked.contains(&(wait.node, wait.after)));
        for &(node, after) in asked {
            if waits.iter().all(|wait| wait.node != node) {
                let wake = Some(hover_contents.ask(after));
                waits.push(Wait { node, after, wake });
            }
        }
    }

    pub(crate) fn take_wakes(&mut self) -> Vec<Wake> {
        self.settle_waits();
        self.hover_contents.take_asked()
    }

    /// The time asked for with this wake is over. One that is no longer wanted does nothing.
    pub(crate) fn dispatch_wake(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        id: u64,
    ) -> (Vec<Action>, bool) {
        self.settle_waits();
        let mut waits = self.waits.iter_mut();
        let Some(wait) = waits.find(|wait| wait.wake == Some(id)) else {
            return self.wake_hover_content(logic, state, id);
        };
        wait.wake = None;
        let node = wait.node;
        let actions = self.dispatch_operation(logic, state, node, Elapsed);
        (actions, self.last_outcome.was_taken())
    }
}
