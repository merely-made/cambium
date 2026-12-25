use super::*;
use crate::{FocusWithin, Operation};

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    /// The focus has moved. Tells what it has left, from inside out, and then what it came into,
    /// from outside in.
    pub(super) fn tell_focus_within(&mut self, state: &mut State) -> (Vec<Action>, bool) {
        let around = match self.focus {
            Some(node) => layers::chain(&self.dom.borrow(), node).collect(),
            None => Vec::new(),
        };
        let before = std::mem::replace(&mut self.focus_within, around.clone());
        let left = before.iter().filter(|node| !around.contains(node));
        let entered = around.iter().rev().filter(|node| !before.contains(node));
        let told = left
            .map(|node| (*node, false))
            .chain(entered.map(|node| (*node, true)));

        let mut actions = Vec::new();
        let mut heard = false;
        let outcome = self.last_outcome;
        for (node, within) in told {
            let path = self.ctx.operation_handler(node, FocusWithin::KIND);
            if let Some(path) = path.map(<[ViewId]>::to_vec) {
                actions.extend(self.deliver(state, path, DynMessage::new(FocusWithin { within })));
                heard = true;
            }
        }
        self.last_outcome = outcome;
        (actions, heard)
    }
}

#[cfg(test)]
#[path = "focus_within_tests.rs"]
mod tests;
