use super::*;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn take_disposal(&mut self) -> HostDisposal {
        self.s.hidden = true;
        self.s.raster_cache.clear();
        self.s.displayed_input = None;
        self.s.displayed_presentation = None;
        self.s.a11y_owner.set(false);
        let a11y_notice = if !matches!(
            self.s.a11y_publication.outcome,
            crate::A11yPublicationOutcome::NotAttempted {
                reason: crate::A11yPublicationSkip::OwnerEnded
            }
        ) {
            let publication = crate::A11yPublication::skipped(
                self.s
                    .a11y
                    .as_ref()
                    .map_or(crate::A11yAdapterState::NotConfigured, |a11y| {
                        a11y.adapter_state()
                    }),
                crate::A11yPublicationSkip::OwnerEnded,
            );
            Some(self.stamp_a11y_publication(publication))
        } else {
            None
        };
        self.s.pending_a11y.clear();
        self.s.pending_checks.clear();
        self.s.needs_recovery_surface = false;
        self.s.last_redraw_presentation = None;
        self.s.pending_presentation_observer = None;
        self.s.capture_owner.scope().dispose();
        HostDisposal {
            #[cfg(not(target_arch = "wasm32"))]
            pending_native: self.s.pending_native.take(),
            #[cfg(not(target_arch = "wasm32"))]
            native_waiter: self.s.native_waiter.take(),
            producers: Some(std::mem::take(&mut self.s.shared.producers)),
            fragments: std::mem::take(&mut self.s.shared.leaf_fragments),
            driver: self.s.presentation_driver.take(),
            surface: self.s.surface.take(),
            core: self.s.shared.render_core.take(),
            subscription: self.s.recovery_subscription.take(),
            owner: self.s.shared.render_recovery.take(),
            capture: self.s.pending_capture.take(),
            stamped: self.s.pending_stamped_capture.take(),
            paint: self.s.pending_paint_capture.take(),
            a11y_observer: self.s.a11y_publication_observer.take(),
            a11y_notice,
        }
    }

    pub fn new(
        options: HostOptions,
        init: Option<InitFn<State, Logic>>,
        hooks: HostHooks<State, Logic, V, T>,
        s: HostState<State, Logic, V, T>,
        wake: HostWake,
    ) -> Self {
        let mut host = Self {
            options,
            init,
            hooks,
            s,
            wake,
        };
        host.s.user_zoom = host.options.ui_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        host.s.zoom_seen = host.ui_zoom();
        host.s.reduced_motion = host.options.reduced_motion;
        host
    }

    pub fn commands(&self) -> WindowCommands {
        self.s.commands.clone()
    }

    pub fn scale_factor(&self) -> f64 {
        self.s.window.as_ref().map_or(1.0, |w| w.scale_factor())
    }

    pub fn ui_zoom(&self) -> f32 {
        (self.s.fit_factor * self.s.user_zoom).clamp(MIN_ZOOM, MAX_ZOOM)
    }

    pub fn user_zoom(&self) -> f32 {
        self.s.user_zoom
    }

    pub fn layout_scale(&self) -> f64 {
        self.scale_factor() * f64::from(self.ui_zoom())
    }

    pub fn available_size(&self) -> (f32, f32) {
        match self.s.window.as_ref() {
            Some(window) => {
                let size = window.inner_size();
                let scale = window.scale_factor() as f32;
                (size.0.max(1) as f32 / scale, size.1.max(1) as f32 / scale)
            },
            None => self.s.surface_size.unwrap_or(self.s.layout_size),
        }
    }

    pub fn frame_profile(&self) -> Option<FrameProfile> {
        self.s.last_frame_profile
    }

    pub fn relayout_profile(&self) -> RelayoutProfile {
        RelayoutProfile {
            layout_update_us: self.s.last_layout_update_us,
            layout_tick_us: self.s.last_layout_tick_us,
            layout_apply_us: self.s.last_layout_apply_us,
            layout_rebuild_us: self.s.last_layout_rebuild_us,
            style_resolve_us: self.s.last_style_resolve_us,
            layout_with_text_us: self.s.last_layout_with_text_us,
            content_extent_us: self.s.last_content_extent_us,
            layout_mutations: self.s.last_layout_mutations,
            layout_work: self.s.last_layout_work,
            layout_rebuilt: self.s.last_layout_rebuilt,
            leaf_boxes_us: self.s.last_leaf_boxes_us,
            leaf_render_us: self.s.last_leaf_render_us,
            leaf_repaints: self.s.last_leaf_repaints,
        }
    }

    pub fn logical_size(&self) -> (f32, f32) {
        match self.s.window.as_ref() {
            Some(window) => {
                let size = window.inner_size();
                let scale = self.layout_scale() as f32;
                (size.0.max(1) as f32 / scale, size.1.max(1) as f32 / scale)
            },
            None => self.s.layout_size,
        }
    }

    pub fn layout_point(&self, x: f64, y: f64) -> (f32, f32) {
        let scale = self.input_scale();
        ((x / scale) as f32, (y / scale) as f32)
    }

    pub fn set_surface_size(&mut self, width: f32, height: f32) {
        self.s.surface_size = Some((width, height));
    }

    pub fn set_ui_zoom(&mut self, zoom: f32) -> bool {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        if zoom == self.s.user_zoom {
            return false;
        }
        self.s.user_zoom = zoom;
        self.note_zoom_change();
        true
    }

    pub fn step_ui_zoom(&mut self, up: bool) -> bool {
        self.set_ui_zoom(ladder_step(self.s.user_zoom, up))
    }

    pub fn reset_ui_zoom(&mut self) -> bool {
        self.set_ui_zoom(1.0)
    }

    pub fn refresh_fit_zoom(&mut self) -> bool {
        let Some(design) = self.options.fit_design else {
            return false;
        };
        let factor = fit_zoom(design, self.available_size());
        if factor == self.s.fit_factor {
            return false;
        }
        self.s.fit_factor = factor;
        self.note_zoom_change();
        true
    }

    pub(super) fn note_zoom_change(&mut self) {
        self.s.layout_size = (0.0, 0.0);
        if let Some(window) = self.s.window.as_ref() {
            window.request_redraw();
        }
    }

    pub(crate) fn take_zoom_edge(&mut self) -> (f32, bool) {
        let zoom = self.ui_zoom();
        let changed = zoom != self.s.zoom_seen;
        self.s.zoom_seen = zoom;
        (zoom, changed)
    }

    pub fn with_ctx(&mut self, which: Hook) {
        {
            let logical_size = match which {
                Hook::AfterFrame => self
                    .s
                    .last_redraw_presentation
                    .map(|frame| {
                        (
                            frame.width.max(1) as f32 / frame.layout_scale,
                            frame.height.max(1) as f32 / frame.layout_scale,
                        )
                    })
                    .unwrap_or_else(|| self.logical_size()),
                _ => self.logical_size(),
            };
            let (ui_zoom, zoom_changed) = self.take_zoom_edge();
            let geometry = self.s.geometry;
            let frame_profile = self.s.last_frame_profile;
            let commands = self.s.commands.clone();
            let window = self.s.window.as_deref();
            let layout = self.s.layout.as_ref();
            let Some(runner) = self.s.runner.as_mut() else {
                return;
            };
            let mut ctx = AppCtx {
                runner,
                layout,
                window,
                logical_size,
                ui_zoom,
                zoom_changed,
                leaves: &mut self.s.shared.leaves,
                files: &mut self.s.files,
                clipboard: &mut self.s.shared.clipboard,
                producers: &mut self.s.shared.producers,
                set_sheet: &mut self.s.pending_sheet,
                set_ui_zoom: &mut self.s.pending_ui_zoom,
                close: &mut self.s.close_requested,
                wake: &self.wake,
                capture: &mut self.s.pending_capture,
                presentation_observer: &mut self.s.pending_presentation_observer,
                capture_stamped: &mut self.s.pending_stamped_capture,
                capture_paint: &mut self.s.pending_paint_capture,
                pointer: &mut self.s.pending_pointer,
                a11y: &mut self.s.pending_a11y,
                checks: &mut self.s.pending_checks,
                a11y_owner: &self.s.a11y_owner,
                a11y_publication: crate::A11yPublicationSnapshot {
                    host: self.s.presentation_host,
                    sequence: self.s.a11y_publication_sequence,
                    publication: self.s.a11y_publication,
                },
                scroll: &mut self.s.pending_scroll,
                window_commands: &commands,
                render_core: self.s.shared.render_core.as_ref(),
                geometry,
                frame_profile,
                presentation: self.s.last_redraw_presentation,
            };
            match which {
                Hook::AfterDispatch => (self.hooks.after_dispatch)(&mut ctx),
                Hook::AfterFrame => (self.hooks.after_frame)(&mut ctx),
                Hook::AfterWake => (self.hooks.after_wake)(&mut ctx),
            }
        }
        self.apply_pending();
    }

    pub(crate) fn swap_sheet(&mut self, sheet: String) {
        self.s.shared.sheet = sheet;
        self.s.shared.sheet_generation += 1;
        self.s.layout = None;
        self.s.layout_size = (0.0, 0.0);
    }

    pub(super) fn apply_pending(&mut self) {
        if let Some(sheet) = self.s.pending_sheet.take() {
            self.swap_sheet(sheet);
        }
        if let Some(zoom) = self.s.pending_ui_zoom.take() {
            self.set_ui_zoom(zoom);
        }
        if !self.s.pending_scroll.is_empty()
            && let Some(window) = self.s.window.as_ref()
        {
            window.request_redraw();
        }
        self.drain_pointer();
    }

    pub fn decide_close(&mut self, request: CloseRequest) -> Option<CloseDisposition> {
        let disposition = {
            let logical_size = self.logical_size();
            let (ui_zoom, zoom_changed) = self.take_zoom_edge();
            let geometry = self.s.geometry;
            let frame_profile = self.s.last_frame_profile;
            let commands = self.s.commands.clone();
            let window = self.s.window.as_deref();
            let layout = self.s.layout.as_ref();
            let Some(runner) = self.s.runner.as_mut() else {
                self.s.close_requested = true;
                return None;
            };
            let mut ctx = AppCtx {
                runner,
                layout,
                window,
                logical_size,
                ui_zoom,
                zoom_changed,
                leaves: &mut self.s.shared.leaves,
                files: &mut self.s.files,
                clipboard: &mut self.s.shared.clipboard,
                producers: &mut self.s.shared.producers,
                set_sheet: &mut self.s.pending_sheet,
                set_ui_zoom: &mut self.s.pending_ui_zoom,
                close: &mut self.s.close_requested,
                wake: &self.wake,
                capture: &mut self.s.pending_capture,
                presentation_observer: &mut self.s.pending_presentation_observer,
                capture_stamped: &mut self.s.pending_stamped_capture,
                capture_paint: &mut self.s.pending_paint_capture,
                pointer: &mut self.s.pending_pointer,
                a11y: &mut self.s.pending_a11y,
                checks: &mut self.s.pending_checks,
                a11y_owner: &self.s.a11y_owner,
                a11y_publication: crate::A11yPublicationSnapshot {
                    host: self.s.presentation_host,
                    sequence: self.s.a11y_publication_sequence,
                    publication: self.s.a11y_publication,
                },
                scroll: &mut self.s.pending_scroll,
                window_commands: &commands,
                render_core: self.s.shared.render_core.as_ref(),
                geometry,
                frame_profile,
                presentation: self.s.last_redraw_presentation,
            };
            (self.hooks.close_request)(&mut ctx, request)
        };
        self.apply_pending();
        if self.s.close_requested {
            return None;
        }
        if matches!(disposition, CloseDisposition::Exit) {
            self.s.close_requested = true;
        }
        Some(disposition)
    }

    pub fn drain_pointer(&mut self) {
        for event in std::mem::take(&mut self.s.pending_pointer) {
            match event {
                HostPointer::Moved(x, y) => {
                    self.pointer_moved(x, y);
                },
                HostPointer::Press(x, y) => {
                    self.place_pointer(x, y);
                    self.click();
                },
                HostPointer::Release(x, y) => {
                    self.place_pointer(x, y);
                    self.release();
                },
                HostPointer::SecondaryPress(x, y) => {
                    self.place_pointer(x, y);
                    self.secondary_press();
                },
                HostPointer::SecondaryRelease(x, y) => {
                    self.place_pointer(x, y);
                    self.release_button(cambium::PointerButton::Secondary);
                },
                HostPointer::Cancel => self.cancel_pointer(),
                HostPointer::Wheel {
                    x,
                    y,
                    dx,
                    dy,
                    unit,
                    modifiers,
                } => {
                    self.place_pointer(x, y);
                    let scale = match unit {
                        WheelUnit::Pixels => 1.0,
                        WheelUnit::Lines => HOST_WHEEL_LINE_PX,
                    };
                    let held = std::mem::replace(&mut self.s.modifiers, modifiers);
                    self.wheel(dx * scale, dy * scale);
                    self.s.modifiers = held;
                },
            }
        }
        if !self.s.draining_a11y {
            self.s.draining_a11y = true;
            for queued in std::mem::take(&mut self.s.pending_a11y) {
                let current = self.s.runner.as_ref().is_some_and(|runner| {
                    queued.is_current(
                        &self.s.a11y_owner,
                        &runner.dom(),
                        runner.mount(),
                        &self.s.shared.producers,
                        &self.s.shared.leaves,
                    )
                });
                let result = if !self.s.a11y_owner.get() {
                    crate::A11yDispatch::Rejected(crate::A11yRejection::Cancelled)
                } else if current {
                    self.apply_a11y_requests(std::slice::from_ref(&queued.request))[0]
                } else {
                    crate::A11yDispatch::Rejected(crate::A11yRejection::StaleTarget)
                };
                queued.finish(result);
            }
            self.s.draining_a11y = false;
        }
        self.check_what_was_asked();
    }

    pub fn after_dispatch(&mut self) {
        self.s.native_dirty = true;
        self.finish_composition_elsewhere();
        self.with_ctx(Hook::AfterDispatch);
        self.open_requested_file();
        self.ready_text_input();
        if let Some(window) = self.s.window.as_ref() {
            window.request_redraw();
        }
    }
}
