use super::*;
use std::borrow::Cow;

impl OwnedLayout {
    pub fn new<D: LayoutDom<NodeId = NodeId>>(
        dom: &D,
        sheets: &[&str],
        width: f32,
        height: f32,
        fonts: &[crate::HostFont],
        images: &HashMap<String, Vec<u8>>,
    ) -> Self {
        Self::with_vectors(dom, sheets, width, height, fonts, images, None)
    }

    pub fn with_vectors<D: LayoutDom<NodeId = NodeId>>(
        dom: &D,
        sheets: &[&str],
        width: f32,
        height: f32,
        fonts: &[crate::HostFont],
        images: &HashMap<String, Vec<u8>>,
        vectors: Option<HostVectors>,
    ) -> Self {
        let style_set = StyleSet::cambium(sheets);
        let interaction_dependencies = interaction::Dependencies::new(&style_set);
        let device = Device::screen(width, height);
        let interactions = InteractionStates::default();
        let phase = crate::Instant::now();
        let mut style = IncrementalStyle::new();
        style.update(dom, &style_set, &device, &interactions, &[]);
        let style_resolve_us = elapsed_us(phase.elapsed());
        let mut text = TextSystem::new();
        let font_registration_errors = register_fonts(&mut text, fonts);
        let phase = crate::Instant::now();
        let (styles, fragments) = layout_with_text_system(
            dom,
            style.styles(),
            width,
            height,
            ViewportSizes::uniform(width, height),
            &mut text,
            &HostImageLookup {
                bytes: images,
                vectors: vectors.as_ref(),
            },
        )
        .expect("Cambium's authored Livery layout must resolve");
        let layout_with_text_us = elapsed_us(phase.elapsed());
        let phase = crate::Instant::now();
        let window_axes = styles.viewport_scroll_axes();
        let content_extent = content_extent(dom, &styles, &fragments, window_axes);
        let content_extent_us = elapsed_us(phase.elapsed());
        Self {
            style_set,
            interaction_dependencies,
            device,
            interactions,
            hovered: None,
            focused: None,
            marked_hovered: Vec::new(),
            marked_focused: Vec::new(),
            style,
            styles: Rc::new(styles),
            fragments: Rc::new(fragments),
            input_planes: Default::default(),
            text,
            font_registration_errors,
            viewport: (width, height),
            viewport_scroll: (0.0, 0.0),
            element_scroll: Rc::default(),
            window_axes,
            content_extent,
            images: images.clone(),
            vectors,
            style_resolve_us,
            layout_with_text_us,
            content_extent_us,
            borrowed_work: Default::default(),
            last_layout_retained: false,
            paint_cache: Default::default(),
            pending_paint_text: None,
            generation: 1,
            input_lifetime: std::sync::Arc::new(()),
            a11y_journal: None,
        }
    }

    pub(crate) fn rebuild<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        width: f32,
        height: f32,
        mutations: &[DomMutation<NodeId>],
        retain: bool,
    ) -> bool {
        let stable_viewport = self.viewport == (width, height);
        self.viewport = (width, height);
        self.device.set_viewport_size(width, height);
        self.note_interaction(dom, self.hovered, self.focused);
        self.update_style(dom, mutations);
        self.borrowed_work = Default::default();
        let phase = crate::Instant::now();
        let retained = retain && stable_viewport && self.retain_layout(dom, mutations);
        if !retained {
            let attempted_us = elapsed_us(phase.elapsed());
            self.layout_resolved(dom);
            self.layout_with_text_us = self.layout_with_text_us.saturating_add(attempted_us);
        }
        retained
    }

    /// Lays out what the restyled elements and mutations change. `false` leaves the last layout.
    pub(super) fn retain_layout<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        mutations: &[DomMutation<NodeId>],
    ) -> bool {
        let phase = crate::Instant::now();
        self.prepare_writable_planes();
        let mut delta = None;
        let capture_delta =
            (self.captures_input_planes() && !dom.has_shadow_trees()).then_some(&mut delta);
        let retained = Rc::get_mut(&mut self.fragments)
            .expect("writable retained fragments")
            .relayout_borrowed_dom_profiled_with_delta(
                dom,
                &self.style_set,
                self.style.styles(),
                Rc::get_mut(&mut self.styles).expect("writable retained styles"),
                self.style.restyled_elements(),
                self.device.viewport_sizes,
                &without_field_values(mutations),
                &mut self.text,
                &HostImageLookup {
                    bytes: &self.images,
                    vectors: self.vectors.as_ref(),
                },
                &mut self.borrowed_work,
                capture_delta,
            )
            .unwrap_or(false);
        let unchanged = mutations.is_empty() && self.borrowed_work.restyled_nodes == 0;
        if retained && !unchanged {
            self.last_layout_retained = true;
            self.pending_paint_text = self.borrowed_work.text_paint_edit.and_then(|_| {
                mutations.iter().find_map(|mutation| match mutation {
                    DomMutation::CharacterDataChanged { node } => Some(*node),
                    _ => None,
                })
            });
            self.record_input_plane_batch(delta);
            self.layout_with_text_us = elapsed_us(phase.elapsed());
            if self.borrowed_work.route == genet_livery::BorrowedLayoutRoute::Changed {
                self.journal_full_layout();
            } else {
                self.journal_batch(mutations);
            }
            self.publish_geometry(dom, !self.borrowed_work.document_scroll_extent_unchanged);
        }
        retained
    }

    pub(super) fn update_style<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        mutations: &[DomMutation<NodeId>],
    ) {
        let phase = crate::Instant::now();
        self.style.update(
            dom,
            &self.style_set,
            &self.device,
            &self.interactions,
            mutations,
        );
        self.style_resolve_us = elapsed_us(phase.elapsed());
    }

    pub(super) fn layout_resolved<D: LayoutDom<NodeId = NodeId>>(&mut self, dom: &D) {
        self.invalidate_text_paint();
        let (width, height) = self.viewport;
        let phase = crate::Instant::now();
        let (styles, fragments) = layout_with_text_system(
            dom,
            self.style.styles(),
            width,
            height,
            self.device.viewport_sizes,
            &mut self.text,
            &HostImageLookup {
                bytes: &self.images,
                vectors: self.vectors.as_ref(),
            },
        )
        .expect("Cambium's authored Livery layout must resolve");
        self.layout_with_text_us = elapsed_us(phase.elapsed());
        self.last_layout_retained = false;
        self.styles = Rc::new(styles);
        self.fragments = Rc::new(fragments);
        self.input_planes.reset();
        self.journal_full_layout();
        self.publish_geometry(dom, true);
    }

    fn publish_geometry<D: LayoutDom<NodeId = NodeId>>(&mut self, dom: &D, measure_extent: bool) {
        let window_axes = self.styles.viewport_scroll_axes();
        let measure_extent = measure_extent || window_axes != self.window_axes;
        self.window_axes = window_axes;
        self.content_extent_us = if measure_extent {
            let phase = crate::Instant::now();
            self.content_extent =
                content_extent(dom, &self.styles, &self.fragments, self.window_axes);
            elapsed_us(phase.elapsed())
        } else {
            0
        };
        self.clamp_viewport_scroll();
        self.clamp_element_scroll(dom);
        self.generation = self.generation.saturating_add(1);
    }

    pub(crate) fn stage_timings(&self) -> (u64, u64, u64) {
        (
            self.style_resolve_us,
            self.layout_with_text_us,
            self.content_extent_us,
        )
    }

    pub(crate) fn restyled_elements(&self) -> usize {
        self.style.last_stats().restyled_elements
    }

    /// How many fragments the last layout laid out: all of them, unless it was retained.
    pub(crate) fn laid_out_fragments(&self) -> usize {
        if self.last_layout_retained {
            self.borrowed_work.formatted_fragments
        } else {
            self.fragments.fragments().len()
        }
    }

    pub fn fragments(&self) -> &LiveryLayout<NodeId> {
        &self.fragments
    }

    pub fn generated_text<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
    ) -> (String, String) {
        genet_livery::rendered_generated_text(dom, &self.styles, node)
    }

    pub fn rendered_visible<D: LayoutDom<NodeId = NodeId>>(&self, dom: &D, node: NodeId) -> bool {
        genet_livery::rendered_visible(dom, &self.styles, node)
    }

    pub fn retained_font_count(&self) -> usize {
        self.text.retained_font_count()
    }

    pub fn font_registration_errors(&self) -> &[genet_livery::GenericFontError] {
        &self.font_registration_errors
    }

    pub(crate) fn has_active_animations(&self) -> bool {
        false
    }

    pub(crate) fn tick_animations<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        _dom: &D,
        _now: f64,
    ) -> bool {
        false
    }

    pub(crate) fn set_vector_scale(&mut self, scale: f32) {
        if let Some(vectors) = self.vectors.as_mut()
            && vectors.scale != scale
        {
            vectors.scale = scale;
            self.invalidate_text_paint();
        }
    }
}

/// The engine keeps its layout after an edit of text alone. A field also writes its value to an
/// attribute, which layout does not read.
fn without_field_values(mutations: &[DomMutation<NodeId>]) -> Cow<'_, [DomMutation<NodeId>]> {
    let is_value = |mutation: &DomMutation<NodeId>| {
        matches!(mutation, DomMutation::AttributeChanged { name, .. }
            if &*name.local == crate::document_projection::TEXT_VALUE_ATTRIBUTE)
    };
    if !mutations.iter().any(is_value) {
        return Cow::Borrowed(mutations);
    }
    let others = mutations.iter().filter(|mutation| !is_value(mutation));
    others.cloned().collect()
}
