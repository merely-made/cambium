use super::*;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn input_scale(&self) -> f64 {
        if self.s.native_receiving {
            self.s
                .displayed_presentation
                .map_or_else(|| self.layout_scale(), |p| f64::from(p.layout_scale))
        } else {
            self.layout_scale()
        }
    }

    pub(crate) fn prepare_presentation_observers(
        &mut self,
        frame: PresentedFrame,
    ) -> Vec<crate::PreparedPresentationObserver> {
        let observer = self.s.pending_presentation_observer.take();
        let logical_size = self.logical_size();
        let news = self.no_news();
        let Some(ctx) = AppCtx::over(&mut self.s, &self.wake, logical_size, news) else {
            return Vec::new();
        };
        let mut prepared = Vec::new();
        if let Some(observation) = (self.hooks.prepare_presentation)(&ctx, frame) {
            prepared.push(observation);
        }
        if let Some(observer) = observer {
            prepared.push(observer(&ctx, frame));
        }
        prepared
    }

    pub fn observe_presentation(&mut self, frame: PresentedFrame) {
        for observer in self.prepare_presentation_observers(frame) {
            observer.publish(frame);
        }
    }

    pub fn process_application_wake(&mut self) -> bool {
        let looks_changed = self.catch_up_with_preferences();
        if !self.wake.take_pending() && !looks_changed {
            return false;
        }
        self.s.native_dirty = true;
        self.with_ctx(Hook::AfterWake);
        if !self.s.hidden {
            if let Some(window) = self.s.window.as_ref() {
                window.request_redraw();
            }
        }
        true
    }

    pub fn process_wake(&mut self) -> bool {
        let application = self.process_application_wake();
        let notified = self
            .s
            .native_completion_pending
            .swap(false, Ordering::AcqRel);
        #[cfg(not(target_arch = "wasm32"))]
        let completion = notified && self.s.pending_native.is_some();
        #[cfg(target_arch = "wasm32")]
        let completion = {
            let _ = notified;
            false
        };
        #[cfg(not(target_arch = "wasm32"))]
        let availability = notified && !completion && self.wake_native_waiter();
        #[cfg(target_arch = "wasm32")]
        let availability = false;
        if completion && !self.s.hidden {
            if let Some(window) = self.s.window.as_ref() {
                window.request_redraw();
            }
        }
        application || completion || availability
    }
}
