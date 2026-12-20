use super::{ProducerFrameStats, ResolvedAppearance};
use crate::{AppCtx, Host, NodeId, meristem_bounds::RootView};

impl<State: 'static, Logic, V, T> AppCtx<'_, State, Logic, V, T>
where
    T: crate::HostTree<State>,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub fn resolved_appearance(
        &self,
        node: NodeId,
        properties: &[&str],
    ) -> Option<ResolvedAppearance> {
        let properties: Vec<_> = properties.iter().map(|value| (*value).to_owned()).collect();
        Some(self.layout?.resolved_appearance(node, &properties))
    }

    pub fn content_size(&self, node: NodeId) -> Option<(f32, f32)> {
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        Some(self.layout?.element_geometry(&view, node)?.content_size())
    }

    pub fn content_point(&self, node: NodeId, x: f32, y: f32) -> Option<(f32, f32)> {
        let layout = self.layout?;
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        let scroll = layout.viewport_scroll();
        layout
            .element_geometry(&view, node)?
            .map_to_content(x + scroll.0, y + scroll.1)
    }
}

impl<State: 'static, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn redraw_at(&mut self, timestamp: std::time::Duration) {
        self.s.shared.producers.timestamp = Some(timestamp);
        self.redraw();
        self.s.shared.producers.timestamp = None;
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        if self.s.hidden == hidden {
            return;
        }
        self.s.hidden = hidden;
        if hidden {
            self.suspend_producers();
        } else if let Some(window) = &self.s.window {
            window.request_redraw();
        }
    }

    pub fn suspend_producers(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.cancel_native(crate::CaptureRefusal::PresentationError {
            backend: crate::PresentationBackend::Wgpu,
            generation: crate::ContextGeneration(
                self.s
                    .shared
                    .render_core
                    .as_ref()
                    .map_or(0, |core| core.generation()),
            ),
            source_key: None,
            error: "prepared picture cancelled while presentation was suspended".into(),
        });
        let dom = self
            .s
            .runner
            .as_ref()
            .map(|runner| (runner.dom(), runner.mount()));
        let dom_ref = dom.as_ref().map(|(dom, mount)| (dom.borrow(), *mount));
        let view = dom_ref
            .as_ref()
            .map(|(dom, mount)| crate::WindowDom::new(dom, *mount));
        let shared = &mut self.s.shared;
        let held = &shared.held_elsewhere;
        let elsewhere = |key: u64, owner: Option<NodeId>| {
            held.contains(&key)
                || owner
                    .zip(view.as_ref())
                    .is_some_and(|(n, v)| v.elsewhere(n))
        };
        shared.producers.suspend_except(
            &elsewhere,
            self.s
                .surface
                .as_deref()
                .or_else(|| {
                    self.s
                        .presentation_driver
                        .as_ref()
                        .and_then(|driver| driver.wgpu_surface())
                })
                .map(|surface| surface.core()),
        );
        if held.is_empty() {
            shared.producers.forget_device();
        }
    }

    pub(crate) fn prepare_producers(&mut self, scale: f32) -> ProducerFrameStats {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.prepare_producers_impl(scale, None)
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.prepare_producers_impl(scale)
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn prepare_producers_staged(
        &mut self,
        scale: f32,
        submission: &genet_render_host::NativeFrameSubmission,
    ) -> ProducerFrameStats {
        self.prepare_producers_impl(scale, Some(submission))
    }

    fn prepare_producers_impl(
        &mut self,
        scale: f32,
        #[cfg(not(target_arch = "wasm32"))] submission: Option<
            &genet_render_host::NativeFrameSubmission,
        >,
    ) -> ProducerFrameStats {
        self.s.shared.producers.clear_render_failure();
        if let Some(core) = self.s.shared.render_core.as_ref() {
            self.s.shared.producers.bind_core(core);
        }
        let (Some(surface), Some(layout), Some(runner)) = (
            self.s.surface.as_deref().or_else(|| {
                self.s
                    .presentation_driver
                    .as_ref()
                    .and_then(|driver| driver.wgpu_surface())
            }),
            self.s.layout.as_ref(),
            self.s.runner.as_ref(),
        ) else {
            let shared = &mut self.s.shared;
            let held = &shared.held_elsewhere;
            shared
                .producers
                .suspend_except(&|key, _| held.contains(&key), None);
            if held.is_empty() {
                shared.producers.forget_device();
            }
            return ProducerFrameStats::default();
        };
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        let shared = &mut self.s.shared;
        let held = &shared.held_elsewhere;
        let elsewhere = |key: u64, owner: Option<NodeId>| {
            held.contains(&key) || owner.is_some_and(|n| view.elsewhere(n))
        };
        if self.s.hidden {
            shared
                .producers
                .suspend_except(&elsewhere, Some(surface.core()));
            if held.is_empty() {
                shared.producers.forget_device();
            }
            return ProducerFrameStats::default();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(submission) = submission {
            return shared
                .producers
                .prepare_window_staged(surface, layout, &view, scale, &elsewhere, submission);
        }
        shared
            .producers
            .prepare_window(surface, layout, &view, scale, &elsewhere)
    }
}
