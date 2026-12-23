use super::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LayoutUpdate {
    pub retained: bool,
    pub restyled_elements: usize,
    pub laid_out_fragments: usize,
    pub style_us: u64,
    pub layout_us: u64,
}

pub struct PaintPlanes<'a> {
    pub styles: &'a StylePlane<NodeId>,
    pub fragments: &'a LiveryLayout<NodeId>,
    pub text: &'a mut TextSystem,
}

impl OwnedLayout {
    pub fn styles(&self) -> &StylePlane<NodeId> {
        &self.styles
    }

    pub fn paint_planes(&mut self) -> PaintPlanes<'_> {
        PaintPlanes {
            styles: &self.styles,
            fragments: &self.fragments,
            text: &mut self.text,
        }
    }

    pub fn replace_sheets(&mut self, sheets: &[&str]) {
        self.style_set = StyleSet::cambium(sheets);
        self.interaction_dependencies = interaction::Dependencies::new(&self.style_set);
        self.style.invalidate();
    }

    pub fn update<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        (width, height): (f32, f32),
        mutations: Option<&[DomMutation<NodeId>]>,
    ) -> LayoutUpdate {
        if mutations.is_none() {
            self.style.invalidate();
        }
        let retained = self.rebuild(
            dom,
            width,
            height,
            mutations.unwrap_or_default(),
            mutations.is_some(),
        );
        LayoutUpdate {
            retained,
            ..self.last_update()
        }
    }

    pub fn interact<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        hovered: Option<NodeId>,
        focused: Option<NodeId>,
    ) -> bool {
        self.set_interaction(dom, hovered, focused)
    }

    pub fn last_update(&self) -> LayoutUpdate {
        let (style_us, layout_us, extent_us) = self.stage_timings();
        LayoutUpdate {
            retained: self.last_layout_retained,
            restyled_elements: self.restyled_elements(),
            laid_out_fragments: self.laid_out_fragments(),
            style_us,
            layout_us: layout_us.saturating_add(extent_us),
        }
    }
}
