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

impl OwnedLayout {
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

    pub fn viewport_scroll(&self) -> (f32, f32) {
        self.viewport_scroll
    }

    pub(crate) fn set_viewport_scroll(&mut self, scroll: (f32, f32)) {
        self.viewport_scroll = scroll;
        self.clamp_viewport_scroll();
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
        let mut candidate = self.hit_test(dom, x, y);
        while let Some(node) = candidate {
            if !in_use(node) {
                return None;
            }
            let (scrolls_x, scrolls_y) = scroll_axes(&self.styles, node);
            if scrolls_x || scrolls_y {
                let range = element_scroll_range(dom, &self.styles, &self.fragments, node);
                let current = self.element_scroll.get(&node).copied().unwrap_or_default();
                let next = (
                    if scrolls_x {
                        (current.0 + dx).clamp(0.0, range.0)
                    } else {
                        current.0
                    },
                    if scrolls_y {
                        (current.1 + dy).clamp(0.0, range.1)
                    } else {
                        current.1
                    },
                );
                if next != current {
                    self.element_scroll_mut().insert(node, next);
                    return Some(ScrollTarget::Element(node));
                }
            }
            candidate = dom.parent(node);
        }
        if !in_use(dom.document()) {
            return None;
        }
        let before = self.viewport_scroll;
        self.viewport_scroll.0 += dx;
        self.viewport_scroll.1 += dy;
        self.clamp_viewport_scroll();
        (self.viewport_scroll != before).then_some(ScrollTarget::Document)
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
        let mut ancestor = dom.parent(node);
        while let Some(container) = ancestor {
            let axes = scroll_axes(&self.styles, container);
            if !axes.0 && !axes.1 {
                ancestor = dom.parent(container);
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
            ancestor = dom.parent(container);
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
        let mut ancestor = dom.parent(node);
        while let Some(container) = ancestor {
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
            ancestor = dom.parent(container);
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
                (self.content_extent.0 - self.viewport.0).max(0.0),
            ),
        };
        let to_left = left - area_left;
        let to_right = right - (area_left + area_width);
        let next = (current + nearest(to_left, to_right)).clamp(0.0, range);
        if next == current {
            return false;
        }
        match plane {
            Some((container, _)) => {
                self.element_scroll_mut().entry(container).or_default().0 = next
            },
            None => self.viewport_scroll.0 = next,
        }
        true
    }

    pub(super) fn follow_out<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        first: Option<(NodeId, f32)>,
        align: ScrollAlign,
        target: impl Fn(&Self, &D) -> Option<(f32, f32)>,
    ) -> Vec<ScrollTarget> {
        let mut moved = Vec::new();
        let (mut plane, mut align) = (first, align);
        loop {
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
                (self.content_extent.1 - self.viewport.1).max(0.0),
            ),
        };
        let to_top = top - area_top;
        let to_bottom = top + height - (area_top + area_height);
        let delta = match align {
            ScrollAlign::Start => to_top,
            ScrollAlign::End => to_bottom,
            ScrollAlign::Nearest => nearest(to_top, to_bottom),
        };
        let next = (current + delta).clamp(0.0, range);
        if next == current {
            return None;
        }
        Some(match container {
            Some((container, _)) => {
                self.element_scroll_mut().entry(container).or_default().1 = next;
                ScrollTarget::Element(container)
            },
            None => {
                self.viewport_scroll.1 = next;
                ScrollTarget::Document
            },
        })
    }

    pub(super) fn vertical_scroll_container<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        node: NodeId,
    ) -> Option<(NodeId, f32)> {
        let mut candidate = dom.parent(node);
        while let Some(ancestor) = candidate {
            if scroll_axes(&self.styles, ancestor).1 {
                let range = element_scroll_range(dom, &self.styles, &self.fragments, ancestor).1;
                if range > 0.0 {
                    return Some((ancestor, range));
                }
            }
            candidate = dom.parent(ancestor);
        }
        None
    }

    pub(super) fn clamp_viewport_scroll(&mut self) {
        self.viewport_scroll.0 = self
            .viewport_scroll
            .0
            .clamp(0.0, (self.content_extent.0 - self.viewport.0).max(0.0));
        self.viewport_scroll.1 = self
            .viewport_scroll
            .1
            .clamp(0.0, (self.content_extent.1 - self.viewport.1).max(0.0));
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
                let clamped = (offset.0.clamp(0.0, range.0), offset.1.clamp(0.0, range.1));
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

pub(super) fn element_scroll_range<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    styles: &StylePlane<NodeId>,
    fragments: &LiveryLayout<NodeId>,
    node: NodeId,
) -> (f32, f32) {
    let Some(container) = fragments.get(node) else {
        return (0.0, 0.0);
    };
    let end = (
        computed_px(styles, node, "padding-right")
            + computed_px(styles, node, "border-right-width"),
        computed_px(styles, node, "padding-bottom")
            + computed_px(styles, node, "border-bottom-width"),
    );
    let mut extent = (
        container.x + container.width,
        container.y + container.height,
    );
    if let Some(lines) = fragments.inline_scroll_bounds(node) {
        extent.0 = extent.0.max(lines.x + lines.width + end.0);
        extent.1 = extent.1.max(lines.y + lines.height + end.1);
    }
    for child in dom.dom_children(node) {
        extend_scroll_extent(
            dom,
            styles,
            fragments,
            child,
            end,
            (true, true),
            &mut extent,
        );
    }
    (
        (extent.0 - container.x - container.width).max(0.0),
        (extent.1 - container.y - container.height).max(0.0),
    )
}

pub(super) fn extend_scroll_extent<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    styles: &StylePlane<NodeId>,
    fragments: &LiveryLayout<NodeId>,
    node: NodeId,
    end: (f32, f32),
    axes: (bool, bool),
    extent: &mut (f32, f32),
) {
    for fragment in fragments.fragments_for_node(node) {
        if axes.0 {
            extent.0 = extent.0.max(fragment.x + fragment.width + end.0);
        }
        if axes.1 {
            extent.1 = extent.1.max(fragment.y + fragment.height + end.1);
        }
    }
    let visible = |property| {
        styles
            .computed_style(node, property)
            .is_none_or(|value| value == "visible")
    };
    let axes = (
        axes.0 && visible("overflow-x"),
        axes.1 && visible("overflow-y"),
    );
    if !axes.0 && !axes.1 {
        return;
    }
    if let Some(lines) = fragments.inline_scroll_bounds(node) {
        if axes.0 {
            extent.0 = extent.0.max(lines.x + lines.width + end.0);
        }
        if axes.1 {
            extent.1 = extent.1.max(lines.y + lines.height + end.1);
        }
    }
    for child in dom.dom_children(node) {
        extend_scroll_extent(dom, styles, fragments, child, end, axes, extent);
    }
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
