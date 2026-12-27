use super::*;

#[cfg(test)]
mod tests;

impl<State, Logic, V, T> WinitHost<State, Logic, V, T>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
    T: HostTree<State>,
{
    pub(crate) fn application_wake_turn(&mut self) -> bool {
        let application = self.core.process_application_wake();
        self.sync_app_frame_extents();
        self.run_window_commands();
        application
    }

    pub(crate) fn settle_before_presentation(&mut self) {
        self.core.catch_up_with_preferences();
        self.sync_app_frame_extents();
        self.run_window_commands();
        if self.core.take_a11y_wake() {
            self.drain_a11y_action_turn();
        }
        self.refresh_geometry();
    }

    pub(crate) fn presentation_wake_turn(&mut self) -> bool {
        self.settle_before_presentation();
        #[cfg(not(target_arch = "wasm32"))]
        if self.core.collect_presentation_wake() {
            self.finish_redraw_attempt();
            return true;
        }
        false
    }

    pub(crate) fn waits_for_frame(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.core.waits_for_frame();
        #[cfg(target_arch = "wasm32")]
        false
    }

    pub(crate) fn draw_if_its_turn(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.core.take_frame_turn() {
            let minimized = self
                .native_window
                .as_ref()
                .is_some_and(|native| native.is_minimized() == Some(true));
            if let Some(wanted) = self.paced.as_ref() {
                wanted.set(minimized);
            }
            if !minimized {
                self.handle_window_event(WindowEvent::RedrawRequested);
            }
            return !minimized;
        }
        false
    }

    pub(crate) fn sync_after_redraw(&mut self) {
        self.sync_a11y();
        // X11 maps an empty black window if the accessibility bootstrap
        // reveals it while the first native frame is still on the worker.
        if self.reveal_on_present
            && self.s.last_redraw_presentation.is_some()
            && !self.s.hidden
            && !self.s.close_requested
            && let Some(window) = self.native_window.as_ref()
        {
            self.reveal_on_present = false;
            window.set_visible(true);
            // Mapping can discard the contents of an unmapped drawable.
            window.request_redraw();
        }
    }

    pub(crate) fn finish_redraw_attempt(&mut self) {
        let a11y_started = std::time::Instant::now();
        self.sync_after_redraw();
        if let Some(profile) = self.s.last_frame_profile.as_mut() {
            profile.a11y_us = a11y_started.elapsed().as_micros().min(u64::MAX as u128) as u64;
            profile.total_us = profile.total_us.saturating_add(profile.a11y_us);
            if perf_trace() {
                eprintln!("[cambium-host] frame {}", profile.summary());
            }
        }
        if frame_trace()
            && self.s.last_redraw_presentation.is_none()
            && let Some(window) = self.native_window.as_ref()
        {
            #[cfg(target_os = "macos")]
            trace_owned_macos_window(window.as_ref(), "unpresented redraw");
            if let Some(failure) = &self.s.last_presentation_failure {
                eprintln!("[cambium-host] unpresented refusal: {failure}");
            }
            eprintln!(
                "[cambium-host] unpresented redraw visible={:?} focused={} minimized={:?}",
                window.is_visible(),
                window.has_focus(),
                window.is_minimized()
            );
        }
        self.with_ctx(Hook::AfterFrame);
        self.sync_app_frame_extents();
        self.run_window_commands();
    }

    pub(crate) fn drain_a11y_action_turn(&mut self) {
        let profile = self.s.last_frame_profile.take();
        self.core.drain_a11y_actions();
        self.s.last_frame_profile = profile;
        self.sync_app_frame_extents();
        self.run_window_commands();
    }
}
