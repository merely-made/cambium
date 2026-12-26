use super::*;

/// Where in a paint list the content of an element begins or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    Begins(u64),
    Ends(u64),
}

impl OwnedLayout {
    /// The paint list with a `HitTest` command, which draws nothing, at both ends of each
    /// element's content. Its tag is a place in the second list.
    pub(crate) fn emit_marked_paint_list<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        viewport: DeviceIntSize,
        mut commands: impl FnMut(u64) -> Option<Vec<PaintCmd>>,
    ) -> (LiveryPaintList, Vec<Content>) {
        self.invalidate_text_paint();
        let mut list = emit_paint_list_with_text_system_scrolled_with_images(
            dom,
            &self.styles,
            &self.fragments,
            viewport,
            self.generation,
            &mut self.text,
            &self.element_scroll,
            &HostImageLookup {
                bytes: &self.images,
                vectors: self.vectors.as_ref(),
            },
        );
        let without_tags = |mut commands: Vec<PaintCmd>| {
            commands.retain(|command| !matches!(command, PaintCmd::HitTest(_)));
            commands
        };
        list.splice_host_leaf_slots(|key| commands(key).map(without_tags), |_| None);
        let mut marks = Vec::new();
        list.splice_text_paint_slots(|owner, phase| {
            let tag = marks.len() as u64;
            marks.push(match phase {
                TextPaintPhase::BeforeContent => Content::Begins(owner),
                TextPaintPhase::AfterContent => Content::Ends(owner),
            });
            let placement = CommonPlacement::new(LayoutRect::zero());
            Some(vec![PaintCmd::HitTest(HitTestItem { placement, tag })])
        });
        let (x, y) = self.viewport_scroll;
        (list.scrolled(-x, -y), marks)
    }

    pub(super) fn invalidate_text_paint(&mut self) {
        self.pending_paint_text = None;
        self.paint_cache.clear();
    }

    pub(crate) fn emit_paint_list_with_leaves<D, F, G>(
        &mut self,
        dom: &D,
        viewport: DeviceIntSize,
        focused: Option<FocusedTextPaint>,
        mut commands: F,
        mut fragment: G,
    ) -> LiveryPaintList
    where
        D: LayoutDom<NodeId = NodeId>,
        F: FnMut(u64) -> Option<Vec<paint_list_api::PaintCmd>>,
        G: FnMut(u64) -> Option<u64>,
    {
        let Some((node, caret, selection)) = focused else {
            let edit = self
                .pending_paint_text
                .take()
                .and_then(|node| dom.parent(node).zip(self.borrowed_work.text_paint_edit));
            return self.paint_cache.emit(
                dom,
                &self.styles,
                &self.fragments,
                viewport,
                self.generation,
                &mut self.text,
                &self.element_scroll,
                &HostImageLookup {
                    bytes: &self.images,
                    vectors: self.vectors.as_ref(),
                },
                self.viewport_scroll,
                edit,
                commands,
                fragment,
            );
        };
        self.invalidate_text_paint();
        let text_paint = {
            let selection_color = self
                .selection_style(dom, node)
                .map(|(bg, _)| ColorF {
                    r: bg[0],
                    g: bg[1],
                    b: bg[2],
                    a: bg[3],
                })
                .unwrap_or(ColorF {
                    r: 0.20,
                    g: 0.45,
                    b: 0.90,
                    a: 0.35,
                });
            let selection = selection
                .map(|(start, end)| self.selection_rects_at(dom, node, start, end))
                .unwrap_or_default()
                .into_iter()
                .map(|rect| text_rect_command(rect, selection_color))
                .collect::<Vec<_>>();
            let caret_color = self
                .caret_color(dom, node)
                .map(|rgba| ColorF {
                    r: rgba[0],
                    g: rgba[1],
                    b: rgba[2],
                    a: rgba[3],
                })
                .unwrap_or(ColorF {
                    r: 0.92,
                    g: 0.94,
                    b: 0.98,
                    a: 1.0,
                });
            let caret = caret.and_then(|caret| self.caret_rect_at(dom, node, caret));
            let caret = caret.map(|mut rect| {
                rect.width = 2.0;
                text_rect_command(rect, caret_color)
            });
            (dom.opaque_id(node), selection, caret)
        };
        let mut list = emit_paint_list_with_text_system_scrolled_with_images(
            dom,
            &self.styles,
            &self.fragments,
            viewport,
            self.generation,
            &mut self.text,
            &self.element_scroll,
            &HostImageLookup {
                bytes: &self.images,
                vectors: self.vectors.as_ref(),
            },
        );
        list.splice_host_leaf_slots(&mut commands, &mut fragment);
        list.splice_text_paint_slots(|owner, phase| {
            let (focused_owner, selection, caret) = &text_paint;
            if owner != *focused_owner {
                return None;
            }
            Some(match phase {
                TextPaintPhase::BeforeContent => Vec::new(),
                TextPaintPhase::AfterContent => selection
                    .iter()
                    .cloned()
                    .chain(caret.iter().cloned())
                    .collect(),
            })
        });
        list.scrolled(-self.viewport_scroll.0, -self.viewport_scroll.1)
    }
}
