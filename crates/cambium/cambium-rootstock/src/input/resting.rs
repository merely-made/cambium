//! What the pointer rests on, and what the runner has to be woken for.
use super::*;
use crate::{Duration, Instant};

/// Where the pointer was when something was last heard of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PointerPlace {
    #[default]
    Unheard,
    Inside,
    Outside,
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// Whether a dialog that is open keeps this element out of use.
    pub(crate) fn is_behind(&self, node: NodeId) -> bool {
        let runner = self.s.runner.as_ref();
        runner.and_then(|runner| runner.unavailable(node)) == Some(cambium::Unavailable::Behind)
    }

    /// Puts the pointer where a script acts, wherever a person's is meanwhile. Nothing hears that
    /// it has moved, and nothing shows because it rests there.
    pub fn place_pointer(&mut self, x: f32, y: f32) {
        if self.s.cursor != (x, y) || self.s.pointer == PointerPlace::Outside {
            self.s.cursor = (x, y);
            self.s.pointer = PointerPlace::Unheard;
        }
    }

    /// The pointer has left the window. Whatever holds it still does until it is let go.
    pub fn pointer_left(&mut self) {
        self.s.pointer = PointerPlace::Outside;
        self.follow_pointer();
    }

    pub(super) fn follow_pointer(&mut self) {
        let runner = self.s.runner.as_ref();
        let held = runner.is_some_and(|runner| runner.pointer_capture().is_some());
        if !held && self.s.leaf_gesture.is_none() {
            self.hover();
            self.hover_dispatch();
        }
    }

    pub(crate) fn tell_pointer(&mut self, hit: Option<NodeId>) {
        self.s.rests_on = hit;
        let Some(runner) = self.s.runner.as_mut() else {
            return;
        };
        runner.pointer_over(hit);
        if runner.outcome().was_taken() {
            self.after_dispatch();
        }
    }

    /// The page can have moved under a pointer that rests.
    fn look_under_pointer(&mut self) {
        if self.s.pointer != PointerPlace::Inside || !self.input_layout_is_displayed() {
            return;
        }
        let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_ref()) else {
            return;
        };
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        let looked_up = self.s.rests_in.as_ref();
        if looked_up.is_some_and(|stamp| stamp.matches(layout, &view)) {
            return;
        }
        self.s.rests_in = Some(layout.semantic_stamp(&view));
        drop(dom);
        let hit = self.hit_at_cursor();
        if hit != self.s.rests_on {
            self.tell_pointer(hit);
        }
    }

    /// Lets go on what was waiting until now, and answers how long the rest still waits. A host
    /// calls this whenever it has nothing else to do.
    pub fn run_wakes(&mut self, now: Instant) -> Option<Duration> {
        self.look_under_pointer();
        self.take_wakes(now);
        let (due, waiting) = std::mem::take(&mut self.s.wakes)
            .into_iter()
            .partition(|(at, _)| *at <= now);
        self.s.wakes = waiting;
        self.answer_wakes(due);
        self.take_wakes(now);
        let next = self.s.wakes.iter().map(|(at, _)| *at).min()?;
        Some(next.saturating_duration_since(now))
    }

    fn take_wakes(&mut self, now: Instant) {
        let asked = self.s.runner.as_mut().map(|runner| runner.take_wakes());
        let asked = asked.unwrap_or_default().into_iter();
        self.s
            .wakes
            .extend(asked.map(|wake| (now + wake.after, wake.id)));
    }

    fn answer_wakes(&mut self, due: Vec<(Instant, u64)>) {
        let mut taken = false;
        if let Some(runner) = self.s.runner.as_mut() {
            for (_, id) in due {
                runner.dispatch_wake(id);
                taken |= runner.outcome().was_taken();
            }
        }
        if taken {
            self.after_dispatch();
        }
    }
}

#[cfg(test)]
mod tests;
