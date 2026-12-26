use super::*;
#[path = "accessibility/admission.rs"]
mod admission;
#[path = "accessibility/retained.rs"]
mod retained;
#[path = "accessibility/route.rs"]
mod route;
use crate::semantics::contributed::Contributed;
pub(crate) use admission::{Admission, is_in_table};
pub(crate) use retained::RetainedPublication;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn a11y_publication(&self) -> crate::A11yPublicationSnapshot {
        crate::A11yPublicationSnapshot {
            host: self.s.presentation_host,
            sequence: self.s.a11y_publication_sequence,
            publication: self.s.a11y_publication,
        }
    }

    pub(crate) fn stamp_a11y_publication(
        &mut self,
        publication: crate::A11yPublication,
    ) -> crate::A11yPublicationSnapshot {
        self.s.a11y_publication = publication;
        self.s.a11y_publication_sequence = self
            .s
            .a11y_publication_sequence
            .checked_add(1)
            .expect("accessibility observation sequence exhausted");
        self.a11y_publication()
    }

    pub(crate) fn record_a11y_publication(&mut self, publication: crate::A11yPublication) {
        let snapshot = self.stamp_a11y_publication(publication);
        if let Some(observer) = &mut self.s.a11y_publication_observer {
            observer(snapshot);
        }
    }

    pub fn sync_a11y(&mut self) -> Vec<crate::A11yDispatch> {
        if self.s.native_receiving
            && (self.s.last_redraw_presentation.is_none()
                || self.a11y_publication_skip()
                    == Some(crate::A11yPublicationSkip::PendingPresentation))
        {
            return self.drain_a11y_actions();
        }
        let another = std::mem::take(&mut self.s.next_frame_requested);
        if another && self.a11y_moved_recently() {
            return Vec::new();
        }
        let focus = self.s.runner.as_ref().and_then(|runner| runner.focus());
        let results = self.sync_a11y_tree();
        self.s.a11y_moving = another.then(|| (crate::Instant::now(), focus));
        results
    }

    fn a11y_moved_recently(&self) -> bool {
        let focus = self.s.runner.as_ref().and_then(|runner| runner.focus());
        self.s
            .a11y_moving
            .zip(self.s.a11y.as_ref())
            .is_some_and(|((published, held), a11y)| {
                held == focus && published.elapsed() < a11y.moving_interval()
            })
    }

    pub fn drain_a11y_actions(&mut self) -> Vec<crate::A11yDispatch> {
        let started = crate::Instant::now();
        let skip = self.a11y_publication_skip();
        if skip.is_none() && self.s.a11y_unasked {
            return self.sync_a11y_tree();
        }
        let owner = crate::A11yOwner::new(&self.s.a11y_owner);
        let requests = self
            .s
            .a11y
            .as_mut()
            .and_then(|a11y| a11y.drain_actions(&owner));
        let Some(requests) = requests else {
            return self.sync_a11y_tree();
        };
        let reason = skip.unwrap_or(crate::A11yPublicationSkip::PendingPresentation);
        self.record_a11y_skip(reason);
        let results = self.apply_a11y_requests(&requests);
        if let Some(profile) = self.s.last_frame_profile.as_mut() {
            profile.a11y_actions_us = profile
                .a11y_actions_us
                .saturating_add(elapsed_us(started.elapsed()));
        }
        results
    }

    fn native_a11y_context_available(&self) -> bool {
        !self.s.native_receiving
            || (self.s.displayed_presentation.is_some()
                && self.s.displayed_input.is_some()
                && !self.s.needs_recovery_surface
                && self
                    .s
                    .shared
                    .render_core
                    .as_ref()
                    .is_none_or(|core| core.device_failure().is_none())
                && self.s.recovery_status.as_ref().is_none_or(|status| {
                    matches!(status, genet_render_host::RecoveryStatus::Ready { .. })
                }))
    }

    fn a11y_publication_skip(&self) -> Option<crate::A11yPublicationSkip> {
        use crate::A11yPublicationSkip as Skip;
        if !self.s.a11y_owner.get() {
            Some(Skip::OwnerEnded)
        } else if self.s.a11y.is_none() {
            Some(Skip::NoAdapter)
        } else if self.s.runner.is_none() {
            Some(Skip::NoRunner)
        } else if self.s.layout.is_none() {
            Some(Skip::NoLayout)
        } else if self.s.native_receiving
            && (self.s.hidden
                || self.s.close_requested
                || !self.native_a11y_context_available()
                || !(self.s.displayed_presentation.is_some_and(|stamp| {
                    f64::from(stamp.layout_scale) == self.layout_scale()
                        && self.s.window.as_ref().is_some_and(|window| {
                            window.inner_size() == (stamp.width, stamp.height)
                        })
                }) && self.input_layout_is_displayed()))
        {
            Some(Skip::PendingPresentation)
        } else if self.s.a11y.as_ref().is_some_and(|a11y| !a11y.wants_tree()) {
            Some(Skip::NotRequested)
        } else {
            None
        }
    }

    fn record_a11y_skip(&mut self, reason: crate::A11yPublicationSkip) {
        #[cfg(not(target_arch = "wasm32"))]
        let first_busy =
            reason == crate::A11yPublicationSkip::NoLayout && self.s.native_waiter.is_some();
        #[cfg(target_arch = "wasm32")]
        let first_busy = false;
        let unasked = reason == crate::A11yPublicationSkip::NotRequested;
        self.s.a11y_unasked |= unasked;
        if (reason == crate::A11yPublicationSkip::PendingPresentation || first_busy || unasked)
            && !self.s.hidden
            && !self.s.close_requested
            && !self.s.needs_recovery_surface
        {
            if let Some(a11y) = self.s.a11y.as_mut() {
                a11y.prepare_native_window();
            }
        }
        let adapter = self
            .s
            .a11y
            .as_ref()
            .map_or(crate::A11yAdapterState::NotConfigured, |a11y| {
                a11y.adapter_state()
            });
        self.record_a11y_publication(crate::A11yPublication::skipped(adapter, reason));
    }

    fn a11y_inputs(&self) -> Option<A11yInputs> {
        let adapter = self.s.a11y.as_deref()?;
        let runner = self.s.runner.as_ref()?;
        let layout = self.s.layout.as_ref()?;
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        Some(A11yInputs {
            adapter: std::ptr::from_ref(adapter).cast::<()>() as usize,
            adapter_state: adapter.adapter_state(),
            dom: std::rc::Rc::downgrade(&dom),
            layout: layout.semantic_stamp(&view),
            focus: runner.focus().map(|node| view.opaque_id(node)),
            selection: self.field_selection(),
            layout_scale: self.layout_scale().to_bits(),
            contributed: Contributed::read(&self.s.shared.leaves, &self.s.shared.producers),
        })
    }

    fn sync_a11y_tree(&mut self) -> Vec<crate::A11yDispatch> {
        if let Some(reason) = self.a11y_publication_skip() {
            self.record_a11y_skip(reason);
            return Vec::new();
        }
        self.s.a11y_unasked = false;
        let mut inputs = self.a11y_inputs();
        if inputs.is_some() && inputs == self.s.a11y_published_inputs {
            let started = crate::Instant::now();
            let owner = crate::A11yOwner::new(&self.s.a11y_owner);
            let requests = self
                .s
                .a11y
                .as_mut()
                .and_then(|a11y| a11y.drain_actions(&owner));
            if let Some(requests) = requests {
                let results = self.apply_a11y_requests(&requests);
                if let Some(profile) = self.s.last_frame_profile.as_mut() {
                    profile.a11y_actions_us = profile
                        .a11y_actions_us
                        .saturating_add(elapsed_us(started.elapsed()));
                }
                return results;
            }
        }
        self.s.a11y_published_inputs = None;
        self.s.a11y_admission = None;
        let layout_scale = self.layout_scale();
        let started = crate::Instant::now();
        let consumes = self
            .s
            .a11y
            .as_ref()
            .is_some_and(|a11y| a11y.consumes_changes());
        let requests = if consumes {
            self.sync_a11y_composed(layout_scale)
        } else {
            self.s.a11y_retained = None;
            if let Some(layout) = self.s.layout.as_mut() {
                layout.end_a11y_journal();
            }
            let runner = self
                .s
                .runner
                .as_ref()
                .expect("publication requires a runner");
            let (dom, mount, focus) = (runner.dom(), runner.mount(), runner.focus());
            let dom_ref = dom.borrow();
            let view = crate::WindowDom::new(&dom_ref, mount);
            let focus = focus.map(|node| view.opaque_id(node));
            self.s
                .a11y
                .as_mut()
                .expect("publication requires an adapter")
                .sync(
                    &crate::A11yOwner::new(&self.s.a11y_owner),
                    &view,
                    self.s.layout.as_ref().expect("publication requires layout"),
                    &self.s.shared.leaves,
                    &self.s.shared.producers,
                    focus,
                    layout_scale,
                )
        };
        let publish_us = elapsed_us(started.elapsed());
        if matches!(
            requests.publication.outcome,
            crate::A11yPublicationOutcome::Submitted { .. }
                | crate::A11yPublicationOutcome::Mirrored { .. }
        ) {
            if let Some(inputs) = inputs.as_mut() {
                inputs.contributed.composed(&self.s.shared.leaves);
            }
            self.s.a11y_published_inputs = inputs;
        }
        self.record_a11y_publication(requests.publication);
        let started = crate::Instant::now();
        let results = self.apply_a11y_requests(&requests.requests);
        if let Some(profile) = self.s.last_frame_profile.as_mut() {
            profile.a11y_publish_us = profile.a11y_publish_us.saturating_add(publish_us);
            profile.a11y_actions_us = profile
                .a11y_actions_us
                .saturating_add(elapsed_us(started.elapsed()));
        }
        results
    }

    pub fn apply_a11y_requests(
        &mut self,
        requests: &[crate::A11yRequest],
    ) -> Vec<crate::A11yDispatch> {
        use crate::A11yDispatch;
        let mut results = Vec::with_capacity(requests.len());
        let mut attempted = false;
        for request in requests {
            let result = self.recorded_request(request, |host| host.apply_a11y_request(request));
            attempted |= !matches!(result, A11yDispatch::Rejected(_) | A11yDispatch::Unchanged);
            results.push(result);
        }
        if attempted {
            self.hover();
            self.after_dispatch();
        }
        results
    }

    fn apply_a11y_request(&mut self, request: &crate::A11yRequest) -> crate::A11yDispatch {
        let mut request = request.clone();
        if let Some(runner) = self.s.runner.as_ref() {
            let dom = runner.dom();
            let dom = dom.borrow();
            request = request.bind_publication(
                &crate::A11yOwner::new(&self.s.a11y_owner),
                &crate::WindowDom::new(&dom, runner.mount()),
                &self.s.shared.leaves,
                &self.s.shared.producers,
            );
        }
        match self.admit_a11y_request(&request) {
            Ok(target) => self.route_a11y_request(&request, &target),
            Err(reason) => crate::A11yDispatch::Rejected(reason),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct A11yInputs {
    adapter: usize,
    adapter_state: crate::A11yAdapterState,
    dom: std::rc::Weak<std::cell::RefCell<crate::ScriptedDom>>,
    layout: crate::owned_layout::SemanticStamp,
    focus: Option<u64>,
    selection: Option<crate::semantics::text::FieldSelection>,
    layout_scale: u64,
    contributed: Contributed,
}

impl PartialEq for A11yInputs {
    fn eq(&self, other: &Self) -> bool {
        self.adapter == other.adapter
            && self.adapter_state == other.adapter_state
            && self.dom.ptr_eq(&other.dom)
            && self.layout == other.layout
            && self.focus == other.focus
            && self.selection == other.selection
            && self.layout_scale == other.layout_scale
            && self.contributed == other.contributed
    }
}
