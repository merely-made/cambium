use super::*;
use std::sync::atomic::Ordering;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
    T: HostTree<State>,
{
    pub fn collect_presentation_wake(&mut self) -> bool {
        let notified = self
            .s
            .native_completion_pending
            .swap(false, Ordering::AcqRel);
        if !notified {
            return false;
        }
        if self.s.pending_native.is_none() {
            self.wake_native_waiter();
            return false;
        }
        self.redraw_native();
        true
    }

    pub(crate) fn wake_native_waiter(&mut self) -> bool {
        if !self
            .s
            .native_waiter
            .as_ref()
            .is_some_and(|waiter| waiter.ready())
        {
            return false;
        }
        self.s.native_waiter.take();
        if !self.s.hidden && !self.s.close_requested && !self.s.capture_owner.is_disposed() {
            if let Some(window) = self.s.window.as_ref() {
                window.request_redraw();
                return true;
            }
        }
        false
    }

    pub fn coalesce_presentation_redraw(&mut self) -> bool {
        if self.s.pending_native.is_none() && self.s.native_waiter.is_none() {
            return false;
        }
        self.s.native_dirty = true;
        true
    }
}
