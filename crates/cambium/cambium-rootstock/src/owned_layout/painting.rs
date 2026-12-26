use super::*;
use paint_list_api::{LayoutTransform, TransformKind, TransformSpec};

/// Where in a paint list the content of an element begins or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    Begins(u64),
    Ends(u64),
}

impl OwnedLayout {
    pub(crate) fn interaction(&self) -> Interaction {
        self.interaction
    }

    /// Paints the content of these elements, by opaque id, that far from where it is laid out.
    pub(crate) fn offset_content(&mut self, offsets: HashMap<u64, (f32, f32)>) {
        self.content_offsets = offsets;
    }

    /// What goes around the content of an element that is painted off its place.
    fn offset_commands(&self, owner: u64, phase: TextPaintPhase) -> Option<PaintCmd> {
        let &(x, y) = self.content_offsets.get(&owner)?;
        Some(match phase {
            TextPaintPhase::BeforeContent => PaintCmd::PushTransform(TransformSpec {
                origin: LayoutPoint::new(x, y),
                transform: LayoutTransform::identity(),
                kind: TransformKind::Standard,
            }),
            TextPaintPhase::AfterContent => PaintCmd::PopTransform,
        })
    }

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
            let mark = PaintCmd::HitTest(HitTestItem { placement, tag });
            let offset = self.offset_commands(owner, phase);
            Some(match phase {
                TextPaintPhase::BeforeContent => {
                    [Some(mark), offset].into_iter().flatten().collect()
                },
                TextPaintPhase::AfterContent => {
                    [offset, Some(mark)].into_iter().flatten().collect()
                },
            })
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
        if focused.is_none() && self.content_offsets.is_empty() {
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
        }
        self.invalidate_text_paint();
        let text_paint = focused.map(|(node, caret, selection)| {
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
        });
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
            let marks = text_paint
                .iter()
                .filter(|(focused, ..)| *focused == owner && phase == TextPaintPhase::AfterContent)
                .flat_map(|(_, selection, caret)| selection.iter().chain(caret).cloned());
            let offset = self.offset_commands(owner, phase);
            Some(marks.chain(offset).collect())
        });
        list.scrolled(-self.viewport_scroll.0, -self.viewport_scroll.1)
    }
}
