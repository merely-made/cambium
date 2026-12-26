use super::*;
use crate::button_shapes::Moment;
use crate::{RelayoutCause, RelayoutWork};
use layout_dom_api::LayoutDomMut as _;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub(super) fn publish_titlebar_area(&mut self, lw: f32) -> bool {
        let zoom = self.ui_zoom();
        let insets = self
            .s
            .window
            .as_ref()
            .map_or(crate::TitlebarInsets::NONE, |w| {
                let insets = w.titlebar_insets();
                crate::TitlebarInsets {
                    left: insets.left / zoom,
                    right: insets.right / zoom,
                    height: insets.height / zoom,
                }
            });
        if self.s.titlebar_published == Some((insets, lw)) {
            return false;
        }
        self.s.titlebar_published = Some((insets, lw));
        self.s.titlebar_sheet = format!(":root {{ {} }}", insets.declarations(lw));
        true
    }

    /// A layout of the window from nothing, scrolled as the one that there is.
    pub(crate) fn fresh_layout(
        &self,
        view: &crate::WindowDom<'_>,
        preferences: cambium::preferences::Preferences,
        (width, height): (f32, f32),
    ) -> crate::OwnedLayout {
        let scale = self.layout_scale() as f32;
        let source = self.options.vector_images.clone();
        let mut layout = crate::OwnedLayout::on_device(
            view,
            &[&self.s.shared.sheet, &self.s.titlebar_sheet],
            crate::host::device_with(preferences, width, height),
            &self.s.shared.fonts,
            &self.s.shared.images,
            source.map(|source| crate::HostVectors { source, scale }),
        );
        if let Some(before) = self.s.layout.as_ref() {
            layout.set_element_scroll(view, before.element_scroll().clone());
            layout.set_viewport_scroll(before.viewport_scroll());
        }
        layout
    }

    fn button_moment(&self, now_ms: f64) -> Moment {
        Moment {
            focused: self.s.runner.as_ref().and_then(|runner| runner.focus()),
            away: self.s.away,
            reduced_motion: self.s.preferences.motion == crate::Motion::Reduced,
            now_ms,
        }
    }

    /// Labels change colour along with the look that goes from button to button.
    fn mark_buttons(&mut self, moment: Moment) {
        let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_ref()) else {
            return;
        };
        let dom = runner.dom();
        let marks = {
            let dom = dom.borrow();
            let view = crate::WindowDom::new(&dom, runner.mount());
            self.s.button_shapes.marks(&view, layout, moment)
        };
        for (button, mark) in marks {
            let name = cambium::attr_qual(cambium::BUTTON_WEARS_ATTRIBUTE);
            match mark {
                Some(mark) => dom.borrow_mut().set_attribute(button, name, mark),
                None => dom.borrow_mut().remove_attribute(button, name),
            }
        }
    }

    pub fn relayout(&mut self, lw: f32, lh: f32) -> bool {
        if self.s.runner.is_none() {
            return false;
        }
        self.settle_leaf_gesture();
        let layout_update_started = crate::Instant::now();
        let now_s = self.s.anim_base.elapsed().as_secs_f64();
        let titlebar_moved = self.publish_titlebar_area(lw);
        let sheet_changed = self.s.layout_sheet_generation != self.s.shared.sheet_generation;
        if sheet_changed {
            self.s.layout_size = (0.0, 0.0);
            self.s.layout_sheet_generation = self.s.shared.sheet_generation;
        }
        let moment = self.button_moment(now_s * 1000.0);
        self.mark_buttons(moment);
        let runner = self.s.runner.as_mut().expect("checked above");
        let mut muts: Vec<DomMutation<NodeId>> = Vec::new();
        runner.drain_mutations(&mut muts);
        let dom = runner.dom();
        let mount = runner.mount();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, mount);
        let mutation_count = muts.len() as u64;
        let size_changed = self.s.layout_size != (lw, lh);
        let mut tick_us = 0;
        let apply_us = 0;
        let mut rebuild_us = 0;
        let mut style_resolve_us = 0;
        let mut layout_with_text_us = 0;
        let mut content_extent_us = 0;
        let mut rebuilt = false;
        let mut retained = false;
        let mut work = RelayoutWork::default();
        match self.s.layout.as_mut() {
            Some(layout) if muts.is_empty() && !size_changed && !titlebar_moved => {
                let phase = crate::Instant::now();
                let _ = layout.tick_animations(&view, now_s);
                tick_us = elapsed_us(phase.elapsed());
            },
            Some(layout) if !size_changed && !titlebar_moved => {
                rebuilt = true;
                let phase = crate::Instant::now();
                (work.cause, work.cause_node) = RelayoutCause::from_mutations(&muts);
                retained =
                    layout.rebuild(&view, lw, lh, &muts, !self.options.force_full_dom_layout);
                rebuild_us = elapsed_us(phase.elapsed());
            },
            _ => {
                work.cause = if sheet_changed {
                    RelayoutCause::Stylesheet
                } else if self.s.layout.is_none() {
                    RelayoutCause::NewSession
                } else if size_changed {
                    RelayoutCause::Viewport
                } else {
                    RelayoutCause::Titlebar
                };
                rebuilt = true;
                let phase = crate::Instant::now();
                let layout = self.fresh_layout(&view, self.s.preferences, (lw, lh));
                self.s.layout = Some(layout);
                self.s.layout_size = (lw, lh);
                rebuild_us = elapsed_us(phase.elapsed());
            },
        }
        let scale = self.layout_scale() as f32;
        if let Some(layout) = self.s.layout.as_mut() {
            layout.set_vector_scale(scale);
        }
        drop(dom_ref);
        if rebuilt {
            self.keep_layers_in_view(&mut muts);
        }
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, mount);
        let runner = self.s.runner.as_mut();
        let focused = runner.and_then(|runner| runner.take_focus_to_show());
        if let (Some(node), Some(layout)) = (focused, self.s.layout.as_mut()) {
            let now = crate::Instant::now();
            for target in layout.focus_into_view(&view, node) {
                self.s.scrollbar_fade.note(target, now);
            }
        }
        let caret = self.focused_overlay().map(|(node, caret, _)| (node, caret));
        match caret {
            Some((node, caret)) if self.s.caret_followed != Some((node, caret.byte)) => {
                let layout = self.s.layout.as_mut().expect("layout just ensured");
                let _ = layout.caret_into_view(&view, node, caret);
                self.s.caret_followed = Some((node, caret.byte));
            },
            Some(_) => {},
            None => self.s.caret_followed = None,
        }
        if !self.s.pending_scroll.is_empty() {
            let layout = self.s.layout.as_mut().expect("layout just ensured");
            let now = crate::Instant::now();
            for request in std::mem::take(&mut self.s.pending_scroll) {
                let moved = match request {
                    ScrollRequest::IntoView(request) => {
                        layout.scroll_into_view(&view, request.node, request.align)
                    },
                    ScrollRequest::Text { node, byte, align } => {
                        layout.scroll_text_position(&view, node, byte, align)
                    },
                };
                for target in moved {
                    self.s.scrollbar_fade.note(target, now);
                }
            }
        }
        let layout = self.s.layout.as_mut().expect("layout just ensured");
        let has_leaves = self.s.leaf_presence.refresh(&view, &muts);
        let pressing = self.s.button_shapes.update(
            &view,
            layout,
            &mut self.s.shared.leaves,
            self.s.leaf_presence.nodes(),
            moment,
        );
        let layout = self.s.layout.as_ref().expect("layout just ensured");
        if rebuilt {
            (style_resolve_us, layout_with_text_us, content_extent_us) = layout.stage_timings();
            work.borrowed = layout.borrowed_work;
            if !retained {
                work.full_fragments = layout.fragments().fragments().len();
            }
        }
        let anim_active = layout.has_active_animations();
        let layout_update_us = elapsed_us(layout_update_started.elapsed());
        let leaf_boxes_started = crate::Instant::now();
        let leaf_boxes = if has_leaves {
            layout.custom_leaf_boxes(&view)
        } else {
            Default::default()
        };
        #[cfg(not(target_arch = "wasm32"))]
        self.s.frozen_dom.record_mutations(&view, muts);
        work.leaf_geometry_node_visits = leaf_boxes.node_visits;
        let sizes: HashMap<u64, (f32, f32)> = leaf_boxes.sizes.into_iter().collect();
        self.s.leaf_keys.clear();
        self.s.leaf_keys.extend(sizes.keys().copied());
        let leaf_boxes_us = elapsed_us(leaf_boxes_started.elapsed());
        let leaf_render_started = crate::Instant::now();
        let leaf_repaints = self.s.shared.leaves.render_into(
            |key| {
                sizes
                    .get(&key)
                    .map(|&(width, height)| sprigging::Size { width, height })
            },
            &mut self.s.shared.rendered,
        );
        for refusal in self.s.shared.rendered.refused() {
            eprintln!(
                "[cambium-host] leaf {} ({}) was not drawn: {}",
                refusal.key, refusal.leaf, refusal.fault
            );
        }
        self.s.last_layout_update_us = layout_update_us;
        self.s.last_layout_tick_us = tick_us;
        self.s.last_layout_apply_us = apply_us;
        self.s.last_layout_rebuild_us = rebuild_us;
        self.s.last_style_resolve_us = style_resolve_us;
        self.s.last_layout_with_text_us = layout_with_text_us;
        self.s.last_content_extent_us = content_extent_us;
        self.s.last_layout_mutations = mutation_count;
        self.s.last_layout_work = work;
        self.s.last_layout_rebuilt = rebuilt;
        self.s.last_layout_retained = retained;
        self.s.last_restyled_elements = if rebuilt {
            layout.restyled_elements()
        } else {
            0
        };
        self.s.last_leaf_boxes_us = leaf_boxes_us;
        self.s.last_leaf_render_us = elapsed_us(leaf_render_started.elapsed());
        self.s.last_leaf_repaints = leaf_repaints as u64;
        drop(dom_ref);
        if self.focus_style_is_stale() {
            self.hover();
        }
        self.collect_interaction_layout_work();
        anim_active || pressing
    }

    pub(crate) fn collect_interaction_layout_work(&mut self) {
        self.s.last_layout_work.interaction_layouts +=
            std::mem::take(&mut self.s.interaction_layouts);
        self.s.last_layout_work.interaction_fragments +=
            std::mem::take(&mut self.s.interaction_fragments);
    }

    pub(crate) fn sync_leaf_fragments(&mut self) -> Result<(), LeafFragmentAdmissionError> {
        use paint_list_api::PaintCmd;

        let Some(surface) = self.s.surface.as_deref().or_else(|| {
            self.s
                .presentation_driver
                .as_ref()
                .and_then(|driver| driver.wgpu_surface())
        }) else {
            return Ok(());
        };
        let renderer = crate::try_renderer(surface.core())
            .map_err(LeafFragmentAdmissionError::RendererAccess)?;

        let mut seen: Vec<u64> = Vec::new();
        for (key, epoch, splice) in self.s.shared.rendered.path_a_entries() {
            let fragmentable = !splice.iter().any(|cmd| {
                matches!(
                    cmd,
                    PaintCmd::DrawExternalTexture(_) | PaintCmd::DrawShadow(_)
                )
            });
            if !fragmentable {
                if let Some((id, _)) = self.s.shared.leaf_fragments.remove(&key) {
                    let _ = renderer.remove_fragment(id);
                }
                continue;
            }
            seen.push(key);
            match self.s.shared.leaf_fragments.get(&key) {
                Some((_, e)) if *e == epoch => {},
                Some(&(id, _)) => {
                    let fragment =
                        paint_list_render::translate_paint_cmds_to_fragment(splice, &[], &[])
                            .map_err(|error| LeafFragmentAdmissionError::Translation {
                                key,
                                epoch,
                                error,
                            })?;
                    renderer
                        .try_update_fragment(id, fragment)
                        .map_err(|error| LeafFragmentAdmissionError::Retained {
                            key,
                            epoch,
                            error,
                        })?;
                    self.s.shared.leaf_fragments.insert(key, (id, epoch));
                },
                None => {
                    let fragment =
                        paint_list_render::translate_paint_cmds_to_fragment(splice, &[], &[])
                            .map_err(|error| LeafFragmentAdmissionError::Translation {
                                key,
                                epoch,
                                error,
                            })?;
                    let id = renderer.try_register_fragment(fragment).map_err(|error| {
                        LeafFragmentAdmissionError::Retained { key, epoch, error }
                    })?;
                    self.s.shared.leaf_fragments.insert(key, (id, epoch));
                },
            }
        }
        let stale: Vec<u64> = self
            .s
            .shared
            .leaf_fragments
            .keys()
            .copied()
            .filter(|k| !seen.contains(k))
            .collect();
        for key in stale {
            if let Some((id, _)) = self.s.shared.leaf_fragments.remove(&key) {
                let _ = renderer.remove_fragment(id);
            }
        }
        Ok(())
    }

    pub fn focused_caret_rect(&self) -> Option<(f32, f32, f32, f32)> {
        if !self.input_layout_is_displayed() {
            return None;
        }
        let (node, caret, _) = self.focused_overlay()?;
        let layout = self.s.layout.as_ref()?;
        let runner = self.s.runner.as_ref()?;
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        let rect = layout.caret_rect_for_position(&view, node, caret, 2.0)?;
        Some((rect.x, rect.y, rect.width, rect.height))
    }

    pub fn focused_selection_rects(&self) -> Vec<(f32, f32, f32, f32)> {
        if !self.input_layout_is_displayed() {
            return Vec::new();
        }
        let Some((node, _, Some((start, end)))) = self.focused_overlay() else {
            return Vec::new();
        };
        let (Some(layout), Some(runner)) = (self.s.layout.as_ref(), self.s.runner.as_ref()) else {
            return Vec::new();
        };
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        layout
            .selection_rects(&view, node, start, end)
            .into_iter()
            .map(|rect| (rect.x, rect.y, rect.width, rect.height))
            .collect()
    }

    pub(super) fn focused_overlay(&self) -> Option<FocusedOverlay> {
        let runner = self.s.runner.as_ref()?;
        let slot = (self.hooks.focused_text)(runner)?;
        let input = (slot.get)(runner.state());
        let mut caret = to_visual_caret(input.caret_position());
        caret.byte = input.caret_byte_in_render();
        let selection = if input.composition().is_none() && input.has_selection() {
            Some(input.selection_bytes())
        } else {
            None
        };
        Some((slot.node, caret, selection))
    }

    pub(crate) fn sync_ime_area(&self) {
        if !self.input_layout_is_displayed() {
            return;
        }
        let (Some(window), Some(layout), Some(runner)) = (
            self.s.window.as_ref(),
            self.s.layout.as_ref(),
            self.s.runner.as_ref(),
        ) else {
            return;
        };
        let Some((node, caret, _)) = self.focused_overlay() else {
            return;
        };
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        let Some(rect) = layout.caret_rect_for_position(&view, node, caret, 2.0) else {
            return;
        };
        let zoom = f64::from(self.ui_zoom());
        window.set_ime_cursor_area(
            rect.x as f64 * zoom,
            rect.y as f64 * zoom,
            (rect.width.max(2.0) as f64) * zoom,
            (rect.height.max(1.0) as f64) * zoom,
        );
    }
}

#[cfg(test)]
#[path = "layout/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "layout/list_tests.rs"]
mod list_tests;
