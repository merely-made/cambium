use std::collections::HashMap;

use crate::A11yAction;
use cambium::PointerClick;
use genet_render::VisualCaret;
use genet_scripted_dom::NodeId;
use layout_dom_api::{DomMutation, LayoutDom as _};
use paint_list_api::{DeviceIntSize, PaintCmd, PaintEnvelope};

use crate::input::to_visual_caret;
use crate::meristem_bounds::RootView;
use crate::{AppCtx, Host, ScrollRequest};

fn elapsed_us(elapsed: crate::Duration) -> u64 {
    elapsed.as_micros().min(u64::MAX as u128) as u64
}

#[derive(Debug)]
pub(crate) enum LeafFragmentAdmissionError {
    RendererAccess(genet_render_host::RasterizeFailure),
    Translation {
        key: u64,
        epoch: u64,
        error: paint_list_render::TranslationError,
    },
    Retained {
        key: u64,
        epoch: u64,
        error: netrender::RetainedFragmentError,
    },
}

impl std::fmt::Display for LeafFragmentAdmissionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RendererAccess(error) => {
                write!(f, "retained fragment renderer access refused: {error}")
            },
            Self::Translation { key, epoch, error } => {
                write!(
                    f,
                    "leaf {key} epoch {epoch} paint translation refused: {error}"
                )
            },
            Self::Retained { key, epoch, error } => {
                write!(
                    f,
                    "leaf {key} epoch {epoch} retained fragment refused: {error}"
                )
            },
        }
    }
}

#[cfg(test)]
#[path = "frame/border_tests.rs"]
mod border_tests;
#[cfg(test)]
#[path = "frame/gpu_binding_controls.rs"]
mod gpu_binding_controls;

pub(crate) struct FrameTrace {
    started: crate::Instant,
    host: u64,
    last_presented: u64,
}

impl FrameTrace {
    fn enabled() -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ENABLED.get_or_init(|| {
            std::env::var_os("CAMBIUM_HOST_FRAME_TRACE").is_some_and(|value| value != "0")
        })
    }

    fn new(host: u64, last_presented: u64) -> Option<Self> {
        Self::enabled().then(|| Self {
            started: crate::Instant::now(),
            host,
            last_presented,
        })
    }

    pub(crate) fn mark(&self, phase: &str, detail: std::fmt::Arguments<'_>) {
        eprintln!(
            "[cambium-frame] host={} last-presented={} elapsed={}us phase={phase} {detail}",
            self.host,
            self.last_presented,
            elapsed_us(self.started.elapsed()),
        );
    }
}

impl Drop for FrameTrace {
    fn drop(&mut self) {
        self.mark(
            "return",
            format_args!("unwinding={}", std::thread::panicking()),
        );
    }
}

fn paint_envelope(list: &genet_livery::LiveryPaintList) -> PaintEnvelope {
    let mut envelope = PaintEnvelope::from_list(list);
    offscreen::drop_letters(&mut envelope);
    let solid = paint_list_render::draw_unsupported_borders_solid(&mut envelope.commands);
    if solid > 0 && FrameTrace::enabled() {
        eprintln!("[cambium-frame] phase=borders-drawn-solid count={solid}");
    }
    envelope
}

struct SpriggingSource<'a> {
    rendered: &'a sprigging::RenderedLeaves,
    producers: &'a crate::ProducerRegistry,
    portable: Option<&'a crate::producer::registry::PortablePlan>,
}

impl SpriggingSource<'_> {
    fn leaf_commands(&self, key: u64) -> Option<Vec<PaintCmd>> {
        if let Some(plan) = self.portable {
            return plan
                .commands(key)
                .or_else(|| self.producers.contains(key).then(Vec::new))
                .or_else(|| self.rendered.get(key).map(<[_]>::to_vec));
        }
        self.producers
            .commands(key)
            .or_else(|| self.rendered.get(key).map(<[_]>::to_vec))
    }
}

type FocusedOverlay = (NodeId, VisualCaret, Option<(usize, usize)>);

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn prepare_frame(&mut self) -> bool {
        let animating = {
            let logical_size = self.logical_size();
            let (ui_zoom, zoom_changed) = self.take_zoom_edge();
            let geometry = self.s.geometry;
            let frame_profile = self.s.last_frame_profile;
            let commands = self.s.commands.clone();
            let window = self.s.window.as_deref();
            let layout = self.s.layout.as_ref();
            let Some(runner) = self.s.runner.as_mut() else {
                return false;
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
            (self.hooks.frame)(&mut ctx)
        };
        if let Some(sheet) = self.s.pending_sheet.take() {
            self.swap_sheet(sheet);
        }
        if let Some(zoom) = self.s.pending_ui_zoom.take() {
            self.set_ui_zoom(zoom);
        }
        let now_ms = self.s.anim_base.elapsed().as_secs_f64() * 1000.0;
        let inertia = self.step_touch_inertia(now_ms);
        let scrollbar_fading = self.s.scrollbar_fade.any_visible(crate::Instant::now());
        animating || inertia || scrollbar_fading
    }

    pub(crate) fn emit_paint_list(
        &mut self,
        lw: f32,
        lh: f32,
        portable: Option<&crate::producer::registry::PortablePlan>,
    ) -> Option<genet_livery::LiveryPaintList> {
        let focused_overlay = self.focused_overlay();
        let runner = self.s.runner.as_ref()?;
        let layout = self.s.layout.as_mut()?;
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        let source = SpriggingSource {
            rendered: &self.s.shared.rendered,
            producers: &self.s.shared.producers,
            portable,
        };
        let mut list = layout.emit_paint_list_with_leaves(
            &view,
            DeviceIntSize::new(lw as i32, lh as i32),
            focused_overlay,
            |key| source.leaf_commands(key),
            |_| None,
        );
        let now = crate::Instant::now();
        let fade = &self.s.scrollbar_fade;
        let cursor = self.s.cursor;
        let dragging = self
            .s
            .scrollbar_drag
            .map(|drag| (drag.target, drag.axis));
        layout.append_scrollbars_with_state(&view, &mut list, cursor, dragging, &|t| {
            fade.alpha(t, now)
        });
        Some(list)
    }

    pub fn capture_portable(
        &mut self,
    ) -> Result<crate::PortablePaintCapture, crate::PortableCaptureError> {
        self.capture_portable_for(crate::ProducerFramePurpose::Export, None)
            .map(|capture| std::sync::Arc::unwrap_or_clone(capture).into_inner())
    }

    pub(crate) fn capture_portable_for(
        &mut self,
        purpose: crate::ProducerFramePurpose,
        profile: Option<&mut crate::FrameProfile>,
    ) -> Result<std::sync::Arc<crate::CheckedCapture>, crate::PortableCaptureError> {
        use crate::PortableCaptureError;
        let timing = profile.map(|profile| (profile, crate::Instant::now()));
        let scale = self.layout_scale() as f32;
        let plan = {
            let runner = self
                .s
                .runner
                .as_ref()
                .ok_or(PortableCaptureError::MissingLayout)?;
            let layout = self
                .s
                .layout
                .as_ref()
                .ok_or(PortableCaptureError::MissingLayout)?;
            let dom = runner.dom();
            let dom = dom.borrow();
            let view = crate::WindowDom::new(&dom, runner.mount());
            let shared = &mut self.s.shared;
            let held = &shared.held_elsewhere;
            shared.producers.plan_portable_for(
                layout,
                &view,
                scale,
                &|key, owner| held.contains(&key) || owner.is_some_and(|node| view.elsewhere(node)),
                purpose,
            )?
        };
        let timing =
            timing.map(|(profile, plan_started)| (profile, plan_started, crate::Instant::now()));
        let (width, height) = self.s.layout_size;
        let list = self
            .emit_paint_list(width, height, Some(&plan))
            .ok_or(PortableCaptureError::MissingLayout)?;
        let capture = self
            .s
            .shared
            .producers
            .admit_portable(plan, paint_envelope(&list))?;
        if let Some((profile, plan_started, assembly_started)) = timing {
            profile.portable_producer_plan_us =
                elapsed_us(assembly_started.duration_since(plan_started));
            profile.portable_assembly_us = elapsed_us(assembly_started.elapsed());
        }
        Ok(capture)
    }

    pub(crate) fn emit_native_scene(
        &mut self,
        lw: f32,
        lh: f32,
    ) -> Result<
        Option<(PaintEnvelope, paint_list_render::TranslatedDisplayList)>,
        paint_list_render::TranslationError,
    > {
        let Some(list) = self.emit_paint_list(lw, lh, None) else {
            return Ok(None);
        };
        let envelope = paint_envelope(&list);
        let mut translated =
            paint_list_render::translate_envelope_with_external_textures(&envelope)?;
        if let Err(error) = self
            .s
            .shared
            .producers
            .remap_gpu_display_list(&mut translated)
        {
            self.refuse_producer_resource(error);
            return Ok(None);
        }
        Ok(Some((envelope, translated)))
    }

    pub(crate) fn refuse_producer_resource(&mut self, error: crate::ProducerGpuRemapError) {
        if FrameTrace::enabled() {
            eprintln!(
                "[cambium-frame] host={} last-presented={} phase=producer-resource-refused {error}",
                self.s.presentation_host, self.s.presentation_sequence,
            );
        }
        self.s.shared.producers.record_gpu_remap_failure(error);
        let refusal = crate::CaptureRefusal::ProducerResource {
            generation: self
                .s
                .shared
                .render_core
                .as_ref()
                .map_or(0, |core| core.generation()),
            error,
        };
        self.s.last_redraw_presentation = None;
        if let Some(capture) = self.s.pending_capture.take() {
            capture(Err(refusal.clone()));
        }
        if let Some(capture) = self.s.pending_stamped_capture.take() {
            capture(Err(refusal.clone()));
        }
        if let Some(capture) = self.s.pending_paint_capture.take() {
            capture(Err(refusal));
        }
        self.s.pending_presentation_observer = None;
    }

    pub fn redraw(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.redraw_native() {
            return;
        }
        let trace = FrameTrace::new(self.s.presentation_host, self.s.presentation_sequence);
        macro_rules! trace {
            ($phase:expr, $($args:tt)*) => {
                if let Some(trace) = &trace {
                    trace.mark($phase, format_args!($($args)*));
                }
            };
        }
        trace!("begin", "");
        let prepared = match self.prepare_presentation_frame() {
            Ok(Some(frame)) => frame,
            Ok(None) => return,
            Err(failure) => {
                self.refuse_presentation(failure);
                return;
            },
        };
        if self.s.presentation_driver.is_some() {
            self.present_with_driver(prepared);
            return;
        }
        let frame_started = prepared.started;
        let mut profile = prepared.profile;
        let Some(surface) = self.s.surface.as_deref() else {
            return;
        };
        let output = crate::presentation::wgpu::WgpuPresentation::new(surface).present(
            &prepared,
            &mut profile,
            &mut self.s.raster_cache,
            trace.as_ref(),
        );
        let output = match output {
            Ok(Some(output)) => output,
            Ok(None) => {
                profile.total_us = elapsed_us(frame_started.elapsed());
                self.s.last_frame_profile = Some(profile);
                return;
            },
            Err(failure) => {
                self.refuse_presentation(failure);
                return;
            },
        };
        let crate::presentation::wgpu::WgpuOutput { _texture, view } = output;
        let paint_capture = match &prepared.paint {
            crate::PreparedPaint::Native(envelope) if self.s.pending_paint_capture.is_some() => {
                Some(envelope.clone())
            },
            _ => None,
        };
        let presented = prepared.presentation_stamp();
        self.s.native_receiving = false;
        self.s.displayed_input = None;
        self.s.displayed_presentation = Some(presented);
        self.s.presentation_sequence = presented.sequence;
        let sequence = presented.sequence;
        self.s.last_redraw_presentation = Some(presented);
        trace!("presentation-recorded", "sequence={sequence}");
        let _ = self.s.capture_owner.resume(
            crate::PresentationBackend::Wgpu,
            presented.context_generation,
        );
        self.observe_presentation(presented);
        let surface = self.s.surface.as_ref().expect("presented surface exists");
        let phase = crate::Instant::now();
        if let Some(envelope) = paint_capture
            && let Some(capture) = self.s.pending_paint_capture.take()
        {
            capture(Ok(envelope));
        }
        if let Some(capture) = self.s.pending_capture.take() {
            capture(self.s.capture_owner.begin(
                crate::PresentationBackend::Wgpu,
                presented,
                || crate::capture::start_presentation_readback(&**surface, &view, presented),
            ));
        }
        if let Some(capture) = self.s.pending_stamped_capture.take() {
            capture(self.s.capture_owner.begin(
                crate::PresentationBackend::Wgpu,
                presented,
                || crate::capture::start_presentation_readback(&**surface, &view, presented),
            ));
        }
        profile.capture_us = elapsed_us(phase.elapsed());
        if prepared.animating
            && let Some(window) = self.s.window.as_ref()
        {
            self.s.next_frame_requested = true;
            window.request_redraw();
        }
        let phase = crate::Instant::now();
        self.drain_pointer();
        profile.pointer_us = elapsed_us(phase.elapsed());
        profile.total_us = elapsed_us(frame_started.elapsed());
        self.s.last_frame_profile = Some(profile);
    }

    pub(crate) fn focus_style_is_stale(&self) -> bool {
        let Some(runner) = self.s.runner.as_ref() else {
            return false;
        };
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        let focused = runner.focus();
        focused.map(|n| layout_dom_api::LayoutDom::opaque_id(&view, n)) != self.s.last_focus
    }

    pub fn hover(&mut self) {
        let hovered_node = self.hit_at_cursor();
        let hovered_node = hovered_node.filter(|node| !self.is_behind(*node));
        let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_mut()) else {
            return;
        };
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        let focused_node = runner.focus();
        let hovered = hovered_node.map(|n| layout_dom_api::LayoutDom::opaque_id(&view, n));
        let focused = focused_node.map(|n| layout_dom_api::LayoutDom::opaque_id(&view, n));
        if (hovered, focused) == (self.s.last_hover, self.s.last_focus) {
            return;
        }
        self.s.last_hover = hovered;
        self.s.last_focus = focused;
        let now_s = self.s.anim_base.elapsed().as_secs_f64();
        let _ = layout.tick_animations(&view, now_s);
        let settled = dom_ref.pending_mutations().1.is_empty();
        let restyled = if settled {
            layout.set_interaction(&view, hovered_node, focused_node)
        } else {
            layout.note_interaction(&view, hovered_node, focused_node)
        };
        if restyled && settled {
            self.s.interaction_layouts += 1;
            self.s.interaction_fragments += layout.laid_out_fragments();
        }
        // A drawn button shows hover and focus with no style rule for them.
        if restyled || !self.s.button_shapes.is_empty() {
            drop(dom_ref);
            if let Some(window) = self.s.window.as_ref() {
                window.request_redraw();
            }
        }
    }

    pub fn hover_dispatch(&mut self) {
        use cambium::{HoverEvent, HoverPhase};
        let hit = self.hit_at_cursor();
        self.tell_pointer(hit);
        let target = hit.and_then(|hit| self.s.runner.as_ref()?.hover_target(hit));
        if target == self.s.last_hover_hit {
            if let Some(target) = target {
                let Some((local, size)) = self.input_local(target) else {
                    self.s.last_hover_hit = None;
                    return;
                };
                if let Some(runner) = self.s.runner.as_mut() {
                    runner.dispatch_hover(target, HoverEvent::new(HoverPhase::Move, local, size));
                }
                self.after_dispatch();
            }
            return;
        }
        let old = self.s.last_hover_hit.take();
        self.s.last_hover_hit = target;
        for (node, phase) in [(old, HoverPhase::Leave), (target, HoverPhase::Enter)] {
            if let Some(node) = node {
                let live = self.s.runner.as_ref().is_some_and(|runner| {
                    let dom = runner.dom();
                    let dom = dom.borrow();
                    if self.s.native_receiving {
                        crate::WindowDom::new(&dom, runner.mount()).contains(node)
                    } else {
                        dom.is_live(node)
                    }
                });
                if !live {
                    if self.s.last_hover_hit == Some(node) {
                        self.s.last_hover_hit = None;
                    }
                    continue;
                }
                let Some((local, size)) = self.input_local(node) else {
                    if self.s.last_hover_hit == Some(node) {
                        self.s.last_hover_hit = None;
                    }
                    continue;
                };
                if let Some(runner) = self.s.runner.as_mut() {
                    runner.dispatch_hover(node, HoverEvent::new(phase, local, size));
                }
            }
        }
        self.after_dispatch();
    }
}

#[path = "frame/aside.rs"]
mod aside;

#[path = "frame/layout.rs"]
mod layout;

#[path = "frame/marked.rs"]
mod marked;

#[path = "frame/offscreen.rs"]
pub(crate) mod offscreen;

#[path = "frame/accessibility.rs"]
mod accessibility;
pub(crate) use accessibility::{A11yInputs, Admission, RetainedPublication};
