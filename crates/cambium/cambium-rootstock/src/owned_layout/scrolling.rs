use super::*;

/// How far a page moves to show an element, as CSSOM View defines "nearest": the edge that is out
/// comes in, and what covers the whole area stays.
fn nearest(to_start: f32, to_end: f32) -> f32 {
    match (to_start < 0.0, to_end > 0.0) {
        (true, false) => to_start.max(to_end),
        (false, true) => to_end.min(to_start),
        _ => 0.0,
    }
}

/// One axis of a box that cuts off what is outside of it, and how far it can scroll.
struct Opening {
    from: f32,
    to: f32,
    offset: f32,
    range: f32,
}

impl Opening {
    /// Moves an edge, which is somewhere between two places, to where scrolling can bring it. Says
    /// by how much it stays before the opening, and after it.
    fn show(&self, edge: &mut (f32, f32)) -> (f32, f32) {
        let (first, last) = (edge.0 + self.offset - self.range, edge.1 + self.offset);
        let inside = |place: f32| place.max(self.from).min(self.to);
        *edge = (inside(first), inside(last));
        ((self.from - last).max(0.0), (first - self.to).max(0.0))
    }
}

impl OwnedLayout {
    /// CSS offsets are signed. Scrollbars and openings measure distance from the physical
    /// left and top ends, whichever end the writing direction starts at.
    pub(super) fn scroll_minimum(&self, node: NodeId, range: (f32, f32)) -> (f32, f32) {
        if range == (0.0, 0.0) {
            return (0.0, 0.0);
        }
        self.styles.get(node).map_or((0.0, 0.0), |style| {
            genet_livery::clamp_element_scroll_offset(
                style,
                &self.fragments,
                node,
                (-range.0, -range.1),
                range,
            )
        })
    }

    pub fn element_scroll(&self) -> &HashMap<NodeId, (f32, f32)> {
        &self.element_scroll
    }

    pub(super) fn element_scroll_mut(&mut self) -> &mut HashMap<NodeId, (f32, f32)> {
        self.invalidate_text_paint();
        Rc::make_mut(&mut self.element_scroll)
    }

    pub(crate) fn set_element_scroll<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        scroll: HashMap<NodeId, (f32, f32)>,
    ) {
        self.invalidate_text_paint();
        self.element_scroll = Rc::new(scroll);
        self.clamp_element_scroll(dom);
    }

    /// How large the window's page is.
    pub fn viewport(&self) -> (f32, f32) {
        self.viewport
    }

    pub fn viewport_scroll(&self) -> (f32, f32) {
        self.viewport_scroll
    }

    pub(crate) fn set_viewport_scroll(&mut self, scroll: (f32, f32)) {
        self.scroll_page_to(scroll);
    }

    /// Scrolls the innermost box at a point that can still move that way. An open dialog keeps
    /// what lies around it where it is.
    pub(crate) fn scroll_at_target<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        (x, y): (f32, f32),
        (dx, dy): (f32, f32),
        in_use: impl Fn(NodeId) -> bool,
    ) -> Option<ScrollTarget> {
        let hit = self.hit_test(dom, x, y);
        let holders = hit.into_iter().flat_map(|node| self.holders(node));
        for node in hit.into_iter().chain(holders).collect::<Vec<_>>() {
            if !in_use(node) {
                return None;
            }
            let (scrolls_x, scrolls_y) = scroll_axes(&self.styles, node);
            if scrolls_x || scrolls_y {
                let range = element_scroll_range(dom, &self.styles, &self.fragments, node);
                let current = self.element_scroll.get(&node).copied().unwrap_or_default();
                let min = self.scroll_minimum(node, range);
                let next = (
                    if scrolls_x {
                        (current.0 + dx).clamp(min.0, min.0 + range.0)
                    } else {
                        current.0
                    },
                    if scrolls_y {
                        (current.1 + dy).clamp(min.1, min.1 + range.1)
                    } else {
                        current.1
                    },
                );
                if next != current {
                    self.element_scroll_mut().insert(node, next);
                    return Some(ScrollTarget::Element(node));
                }
            }
        }
        if !in_use(dom.document()) {
            return None;
        }
        let (x, y) = self.viewport_scroll;
        self.scroll_page_to((x + dx, y + dy))
            .then_some(ScrollTarget::Document)
    }

    pub(crate) fn scroll_into_view<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        node: NodeId,
        align: ScrollAlign,
    ) -> Vec<ScrollTarget> {
        if self.painted_rect(dom, node).is_none() {
            return Vec::new();
        }
        let mut moved = Vec::new();
        let mut vertical_align = align;
        for container in self.holders(node).collect::<Vec<_>>() {
            let axes = scroll_axes(&self.styles, container);
            if !axes.0 && !axes.1 {
                continue;
            }
            let range = element_scroll_range(dom, &self.styles, &self.fragments, container);
            let mut changed = false;
            if axes.0 && range.0 > 0.0 {
                changed = self.reveal_horizontal(dom, node, Some((container, range.0)));
            }
            if axes.1 && range.1 > 0.0 {
                if let Some((_, top, _, height)) = self.painted_rect(dom, node) {
                    changed |= self
                        .move_plane(dom, Some((container, range.1)), top, height, vertical_align)
                        .is_some();
                }
                vertical_align = ScrollAlign::Nearest;
            }
            if changed {
                moved.push(ScrollTarget::Element(container));
            }
        }
        if self.stays_in_window(node) {
            return moved;
        }
        let mut changed = self.reveal_horizontal(dom, node, None);
        if let Some((_, top, _, height)) = self.painted_rect(dom, node) {
            changed |= self
                .move_plane(dom, None, top, height, vertical_align)
                .is_some();
        }
        if changed {
            moved.push(ScrollTarget::Document);
        }
        moved
    }

    /// Brings what just got the focus into view. What is too tall to be seen at once stays where it
    /// is while any of it shows: whoever comes back to it finds the place they were at.
    pub(crate) fn focus_into_view<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        node: NodeId,
    ) -> Vec<ScrollTarget> {
        let container = self.vertical_scroll_container(dom, node);
        let area = container
            .and_then(|(container, _)| self.content_clip(dom, container))
            .map_or(self.viewport.1, |(_, _, _, height)| height);
        let rect = self.painted_rect(dom, node);
        if rect.is_some_and(|rect| rect.3 > area) && self.visible_rect(dom, node).is_some() {
            return Vec::new();
        }
        self.scroll_into_view(dom, node, ScrollAlign::Nearest)
    }

    /// How much of an element's width and height stays out of view, wherever everything is scrolled
    /// to. `is_moved` says whether the app itself moves what a box cuts off, as a grid does with
    /// its rows. Where a box scrolls by its style, that counts.
    pub(crate) fn out_of_reach<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
        is_moved: impl Fn(NodeId) -> bool,
    ) -> Option<[f32; 2]> {
        let rect = self.painted_rect(dom, node)?;
        Some(self.lost_of(dom, node, rect, is_moved))
    }

    /// The same of a place in the window that moves with a node.
    pub(crate) fn lost_of<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
        (x, y, width, height): (f32, f32, f32, f32),
        is_moved: impl Fn(NodeId) -> bool,
    ) -> [f32; 2] {
        let size = [width, height];
        let mut starts = [(x, x), (y, y)];
        let mut ends = [(x + width, x + width), (y + height, y + height)];
        let mut lost = [0.0; 2];
        let mut look_through = |openings: [Opening; 2], is_moved: [bool; 2]| {
            for (side, opening) in openings.into_iter().enumerate() {
                let by = opening.show(&mut starts[side]).0 + opening.show(&mut ends[side]).1;
                if by > 0.0 && is_moved[side] {
                    starts[side] = (opening.from, opening.to);
                    ends[side] = starts[side];
                } else {
                    lost[side] += by;
                }
            }
        };
        for around in self.holders(node) {
            if let Some((x, y, width, height)) = self.content_clip(dom, around) {
                let offset = self
                    .element_scroll
                    .get(&around)
                    .copied()
                    .unwrap_or_default();
                let range = element_scroll_range(dom, &self.styles, &self.fragments, around);
                let min = self.scroll_minimum(around, range);
                let offset = (offset.0 - min.0, offset.1 - min.1);
                let axes = scroll_axes(&self.styles, around);
                let opening = |scrolls: bool, from: f32, size: f32, offset: f32, range: f32| {
                    let (offset, range) = if scrolls { (offset, range) } else { (0.0, 0.0) };
                    Opening {
                        from,
                        to: from + size,
                        offset,
                        range,
                    }
                };
                let is_moved = is_moved(around);
                look_through(
                    [
                        opening(axes.0, x, width, offset.0, range.0),
                        opening(axes.1, y, height, offset.1, range.1),
                    ],
                    [!axes.0 && is_moved, !axes.1 && is_moved],
                );
            }
        }
        let (scroll, range) = match self.stays_in_window(node) {
            true => Default::default(),
            false => (self.viewport_scroll, self.window_range()),
        };
        let page = |to: f32, offset: f32, range: f32| Opening {
            from: 0.0,
            to,
            offset,
            range,
        };
        look_through(
            [
                page(self.viewport.0, scroll.0, range.0),
                page(self.viewport.1, scroll.1, range.1),
            ],
            [false; 2],
        );
        [0, 1].map(|side| lost[side].min(size[side]))
    }

    /// The middles of the letters that each text shows, from the first to the last across and
    /// down in the window.
    pub(crate) fn letter_middles(&self) -> HashMap<NodeId, [f32; 4]> {
        let mut middles: HashMap<NodeId, [f32; 4]> = HashMap::new();
        for letter in self.fragments.text_clusters() {
            let shown = self.fragments.shown_text(letter.node);
            let shown = shown.and_then(|text| text.get(letter.range.clone()));
            if shown.is_none_or(|shown| shown.trim().is_empty()) {
                continue;
            }
            let x = letter.rect.x + letter.rect.width / 2.0;
            let y = letter.rect.y + letter.rect.height / 2.0;
            let all = middles.entry(letter.node).or_insert([x, y, x, y]);
            *all = [all[0].min(x), all[1].min(y), all[2].max(x), all[3].max(y)];
        }
        for (node, [left, top, right, bottom]) in &mut middles {
            let (nested_x, nested_y) =
                ancestor_scroll(&self.fragments, &self.element_scroll, *node);
            let (x, y) = (
                self.viewport_scroll.0 + nested_x,
                self.viewport_scroll.1 + nested_y,
            );
            (*left, *right) = (*left - x, *right - x);
            (*top, *bottom) = (*top - y, *bottom - y);
        }
        middles
    }

    /// How far the window scrolls sideways and down.
    pub(crate) fn window_range(&self) -> (f32, f32) {
        let range = |extent: f32, size: f32| (extent - size).max(0.0);
        (
            range(self.content_extent.0, self.viewport.0),
            range(self.content_extent.1, self.viewport.1),
        )
    }

    pub(super) fn reveal_horizontal<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        node: NodeId,
        plane: Option<(NodeId, f32)>,
    ) -> bool {
        let Some((left, _, width, _)) = self.painted_rect(dom, node) else {
            return false;
        };
        let (mut left, mut right) = (left, left + width);
        for container in self.holders(node) {
            if plane.is_some_and(|(owner, _)| owner == container) {
                break;
            }
            if let Some((x, _, width, _)) = self.content_clip(dom, container) {
                left = left.max(x);
                right = right.min(x + width);
                if right <= left {
                    return false;
                }
            }
        }
        let (area_left, area_width, current, range) = match plane {
            Some((container, range)) => {
                let Some((x, _, width, _)) = self
                    .content_clip(dom, container)
                    .or_else(|| self.painted_rect(dom, container))
                else {
                    return false;
                };
                (
                    x,
                    width,
                    self.element_scroll.get(&container).map_or(0.0, |s| s.0),
                    range,
                )
            },
            None => (
                0.0,
                self.viewport.0,
                self.viewport_scroll.0,
                self.window_range().0,
            ),
        };
        let to_left = left - area_left;
        let to_right = right - (area_left + area_width);
        let min = plane.map_or(0.0, |(node, _)| self.scroll_minimum(node, (range, 0.0)).0);
        let next = (current + nearest(to_left, to_right)).clamp(min, min + range);
        if next == current {
            return false;
        }
        match plane {
            Some((container, _)) => {
                self.element_scroll_mut().entry(container).or_default().0 = next
            },
            None => return self.scroll_page_to((next, self.viewport_scroll.1)),
        }
        true
    }

    pub(super) fn follow_out<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        node: NodeId,
        first: Option<(NodeId, f32)>,
        align: ScrollAlign,
        target: impl Fn(&Self, &D) -> Option<(f32, f32)>,
    ) -> Vec<ScrollTarget> {
        let mut moved = Vec::new();
        let (mut plane, mut align) = (first, align);
        loop {
            if plane.is_none() && self.stays_in_window(node) {
                return moved;
            }
            let Some((top, height)) = target(self, dom) else {
                return moved;
            };
            moved.extend(self.move_plane(dom, plane, top, height, align));
            let Some((container, _)) = plane else {
                return moved;
            };
            plane = self.vertical_scroll_container(dom, container);
            align = ScrollAlign::Nearest;
        }
    }

    pub(super) fn move_plane<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        container: Option<(NodeId, f32)>,
        top: f32,
        height: f32,
        align: ScrollAlign,
    ) -> Option<ScrollTarget> {
        let (area_top, area_height, current, range) = match container {
            Some((container, range)) => {
                let (_, y, _, h) = self
                    .content_clip(dom, container)
                    .or_else(|| self.painted_rect(dom, container))?;
                let current = self.element_scroll.get(&container).map_or(0.0, |s| s.1);
                (y, h, current, range)
            },
            None => (
                0.0,
                self.viewport.1,
                self.viewport_scroll.1,
                self.window_range().1,
            ),
        };
        let to_top = top - area_top;
        let to_bottom = top + height - (area_top + area_height);
        let delta = match align {
            ScrollAlign::Start => to_top,
            ScrollAlign::End => to_bottom,
            ScrollAlign::Nearest => nearest(to_top, to_bottom),
        };
        let min = container.map_or(0.0, |(node, _)| self.scroll_minimum(node, (0.0, range)).1);
        let next = (current + delta).clamp(min, min + range);
        if next == current {
            return None;
        }
        Some(match container {
            Some((container, _)) => {
                self.element_scroll_mut().entry(container).or_default().1 = next;
                ScrollTarget::Element(container)
            },
            None => {
                self.scroll_page_to((self.viewport_scroll.0, next));
                ScrollTarget::Document
            },
        })
    }

    pub(super) fn vertical_scroll_container<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
    ) -> Option<(NodeId, f32)> {
        self.holders(node)
            .filter(|holder| scroll_axes(&self.styles, *holder).1)
            .map(|holder| {
                let range = element_scroll_range(dom, &self.styles, &self.fragments, holder);
                (holder, range.1)
            })
            .find(|(_, range)| *range > 0.0)
    }

    pub(super) fn clamp_element_scroll<D: LayoutDom<NodeId = NodeId>>(&mut self, dom: &D) {
        let (styles, fragments) = (&self.styles, &self.fragments);
        let changes: Vec<_> = self
            .element_scroll
            .iter()
            .filter_map(|(&node, &offset)| {
                let (scrolls_x, scrolls_y) = scroll_axes(styles, node);
                if !scrolls_x && !scrolls_y {
                    return Some((node, None));
                }
                let range = element_scroll_range(dom, styles, fragments, node);
                let clamped = genet_livery::clamp_element_scroll_offset(
                    styles.get(node)?,
                    fragments,
                    node,
                    offset,
                    range,
                );
                (clamped != offset).then_some((node, Some(clamped)))
            })
            .collect();
        if !changes.is_empty() {
            if !self.borrowed_work.text_paint_edit.is_some_and(|edit| {
                changes
                    .iter()
                    .all(|(node, _)| edit.is_owner(dom.opaque_id(*node)))
            }) {
                self.invalidate_text_paint();
            }
            let offsets = Rc::make_mut(&mut self.element_scroll);
            for (node, value) in changes {
                if let Some(value) = value {
                    offsets.insert(node, value);
                } else {
                    offsets.remove(&node);
                }
            }
        }
    }
}

/// How far a box can scroll along each axis.
pub(super) fn element_scroll_range<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    styles: &StylePlane<NodeId>,
    fragments: &LiveryLayout<NodeId>,
    node: NodeId,
) -> (f32, f32) {
    genet_livery::scroll_metrics(dom, styles, fragments, node)
        .map_or((0.0, 0.0), |metrics| metrics.max_offset())
}

#[cfg(test)]
mod tests {
    use super::nearest;

    #[test]
    fn nearest_moves_as_little_as_it_can() {
        // An area of 100, and an element from `start` to `end` in it.
        for ((start, end), moves) in [
            ((10.0, 30.0), 0.0),
            ((-5.0, 15.0), -5.0),
            ((90.0, 110.0), 10.0),
            ((-300.0, -280.0), -300.0),
            ((300.0, 320.0), 220.0),
            ((-20.0, 180.0), 0.0),
            ((-150.0, 50.0), -50.0),
            ((50.0, 250.0), 50.0),
            ((0.0, 100.0), 0.0),
        ] {
            assert_eq!(nearest(start, end - 100.0), moves, "{start} to {end}");
        }
    }
}
