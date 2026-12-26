use super::*;

/// How large and in which manner the app is shown.
#[derive(Clone, Copy)]
pub(crate) struct Looks {
    pub ui_zoom: f32,
    pub preferences: Preferences,
    pub system_preferences: Preferences,
}

impl Default for Looks {
    fn default() -> Self {
        Self {
            ui_zoom: 1.0,
            preferences: Preferences::default(),
            system_preferences: Preferences::default(),
        }
    }
}

/// That, and whether it is new to one of the app's hooks.
#[derive(Clone, Copy)]
pub(crate) struct News {
    pub looks: Looks,
    pub zoom_changed: bool,
    pub preferences_changed: bool,
}

impl<'a, State, Logic, V, T> AppCtx<'a, State, Logic, V, T>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    /// `None` while no view is mounted.
    pub(crate) fn over(
        s: &'a mut HostState<State, Logic, V, T>,
        wake: &'a HostWake,
        logical_size: (f32, f32),
        news: News,
    ) -> Option<Self> {
        Some(Self {
            runner: s.runner.as_mut()?,
            layout: s.layout.as_ref(),
            window: s.window.as_deref(),
            logical_size,
            ui_zoom: news.looks.ui_zoom,
            zoom_changed: news.zoom_changed,
            preferences: news.looks.preferences,
            system_preferences: news.looks.system_preferences,
            preferences_changed: news.preferences_changed,
            leaves: &mut s.shared.leaves,
            files: &mut s.files,
            clipboard: &mut s.shared.clipboard,
            producers: &mut s.shared.producers,
            set_sheet: &mut s.pending_sheet,
            set_ui_zoom: &mut s.pending_ui_zoom,
            set_preferences: &mut s.pending_preferences,
            close: &mut s.close_requested,
            wake,
            capture: &mut s.pending_capture,
            presentation_observer: &mut s.pending_presentation_observer,
            capture_stamped: &mut s.pending_stamped_capture,
            capture_paint: &mut s.pending_paint_capture,
            pointer: &mut s.pending_pointer,
            a11y: &mut s.pending_a11y,
            checks: &mut s.pending_checks,
            a11y_owner: &s.a11y_owner,
            a11y_publication: crate::A11yPublicationSnapshot {
                host: s.presentation_host,
                sequence: s.a11y_publication_sequence,
                publication: s.a11y_publication,
            },
            scroll: &mut s.pending_scroll,
            window_commands: &s.commands,
            render_core: s.shared.render_core.as_ref(),
            geometry: s.geometry,
            frame_profile: s.last_frame_profile,
            presentation: s.last_redraw_presentation,
            history: &mut s.history,
            is_answering: s.draft.is_some(),
            since: s.anim_base,
        })
    }
}

impl<State, Logic, V, T> AppCtx<'_, State, Logic, V, T>
where
    T: HostTree<State>,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub fn retained_font_count(&self) -> usize {
        self.layout.map_or(0, |layout| layout.retained_font_count())
    }
    pub fn font_registration_error_count(&self) -> usize {
        self.layout
            .map_or(0, |layout| layout.font_registration_errors().len())
    }

    pub fn painted_rect(&self, node: NodeId) -> Option<(f32, f32, f32, f32)> {
        let layout = self.layout?;
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        layout.painted_rect(&view, node)
    }

    pub fn producer_content_rect(&self, key: u64) -> Option<(f32, f32, f32, f32)> {
        let layout = self.layout?;
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        self.producers.producer_content_rect(key, layout, &view)
    }

    pub fn visible_rect(&self, node: NodeId) -> Option<(f32, f32, f32, f32)> {
        let layout = self.layout?;
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        layout.visible_rect(&view, node)
    }

    pub fn document_scroll(&self) -> Option<(f32, f32)> {
        self.layout.map(OwnedLayout::viewport_scroll)
    }

    pub fn element_scroll(&self, node: NodeId) -> Option<(f32, f32)> {
        let layout = self.layout?;
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        layout.painted_rect(&view, node)?;
        Some(
            layout
                .element_scroll()
                .get(&node)
                .copied()
                .unwrap_or_default(),
        )
    }

    pub fn painted_style_value(&self, node: NodeId, property: &str) -> Option<String> {
        self.layout?.computed_value(node, property)
    }

    pub fn painted_hit(&self, x: f32, y: f32) -> Option<NodeId> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let layout = self.layout?;
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        layout.hit_test(&view, x, y)
    }

    /// Sends a key to the focus, along with the clipboard. The caret goes by the text alone here;
    /// what a key does by painted lines, or without any handler, takes `Host::key`.
    pub fn press_key(&mut self, event: cambium::KeyEvent) {
        let event = match event.time() {
            Some(_) => event,
            None => event.with_time(crate::input_types::key_time()),
        };
        let event = crate::input::with_clipboard(event, self.clipboard.as_ref(), self.runner);
        if self.is_answering {
            self.runner.dispatch_key(event);
        } else {
            crate::input::record_sent_key(self.runner, self.history, self.since, event);
        }
    }

    pub fn text_position_at(&self, node: NodeId, point: (f32, f32)) -> Option<usize> {
        if !point.0.is_finite() || !point.1.is_finite() {
            return None;
        }
        let layout = self.layout?;
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        layout
            .caret_position_at_point(&view, node, point.0, point.1)
            .map(|caret| caret.byte)
    }

    pub fn a11y_projection(&self) -> Option<crate::DocumentA11yProjection> {
        use layout_dom_api::LayoutDom as _;
        let layout = self.layout?;
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        let focus = self.runner.focus().map(|node| view.opaque_id(node));
        Some(crate::document_projection(&view, layout, focus))
    }

    pub fn queue_a11y(&mut self, request: crate::A11yRequest) -> crate::A11yReceipt {
        let (queued, receipt) = crate::QueuedA11y::new(
            request,
            self.a11y_owner,
            &self.runner.dom(),
            self.runner.mount(),
            self.producers,
            self.leaves,
        );
        if self.a11y_owner.get() {
            self.a11y.push(queued);
        }
        receipt
    }

    pub fn a11y_publication(&self) -> crate::A11yPublicationSnapshot {
        self.a11y_publication
    }

    pub fn semantic_projection(&self) -> Option<crate::SemanticProjection> {
        use layout_dom_api::LayoutDom as _;
        let layout = self.layout?;
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, self.runner.mount());
        let focus = self.runner.focus().map(|node| view.opaque_id(node));
        Some(crate::project_semantics(
            &view,
            layout,
            self.leaves,
            self.producers,
            focus,
        ))
    }

    pub fn semantic_envelopes(
        &self,
        projection: &crate::SemanticProjection,
    ) -> Result<crate::semantics::SemanticPublication, crate::semantics::PublicationIssue> {
        let dom = self.runner.dom();
        projection.publication_envelopes(
            &crate::A11yOwner::new(self.a11y_owner),
            &crate::WindowDom::new(&dom.borrow(), self.runner.mount()),
            self.leaves,
            self.producers,
        )
    }

    pub fn scroll_into_view(&mut self, node: NodeId, align: ScrollAlign) {
        self.scroll
            .push(ScrollRequest::IntoView(ScrollIntoView { node, align }));
    }

    pub fn scroll_text_position(&mut self, node: NodeId, byte: usize, align: ScrollAlign) {
        self.scroll.push(ScrollRequest::Text { node, byte, align });
    }
}
