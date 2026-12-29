use super::*;
use crate::frame::covers::uncovered;

pub(crate) const SCROLLBAR_THICKNESS: f32 = 8.0;
pub(crate) const SCROLLBAR_INSET: f32 = 2.0;
pub(crate) const SCROLLBAR_MIN_THUMB: f32 = 28.0;
pub(crate) const SCROLLBAR_MIN_CROSS_AXIS: f32 = 40.0;
pub(crate) const SCROLLBAR_HIT_SLOP: f32 = 4.0;
pub(crate) const SCROLLBAR_HOVER_ALPHA: f32 = 0.35;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ScrollAxis {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarGeometry {
    pub target: ScrollTarget,
    pub axis: ScrollAxis,
    pub container_rect: (f32, f32, f32, f32),
    pub track_rect: (f32, f32, f32, f32),
    pub thumb_rect: (f32, f32, f32, f32),
    pub offset: f32,
    pub range: f32,
    pub page_size: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollbarHitPart {
    Thumb,
    TrackBefore,
    TrackAfter,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarHit {
    pub geometry: ScrollbarGeometry,
    pub part: ScrollbarHitPart,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyboardScrollAction {
    LineUp,
    LineDown,
    LineLeft,
    LineRight,
    PageUp,
    PageDown,
    Start,
    End,
}

impl ScrollbarGeometry {
    pub fn track_span(self) -> (f32, f32) {
        match self.axis {
            ScrollAxis::Vertical => (self.track_rect.1, self.track_rect.3),
            ScrollAxis::Horizontal => (self.track_rect.0, self.track_rect.2),
        }
    }

    pub fn thumb_span(self) -> (f32, f32) {
        match self.axis {
            ScrollAxis::Vertical => (self.thumb_rect.1, self.thumb_rect.3),
            ScrollAxis::Horizontal => (self.thumb_rect.0, self.thumb_rect.2),
        }
    }

    pub fn coordinate(self, x: f32, y: f32) -> f32 {
        match self.axis {
            ScrollAxis::Vertical => y,
            ScrollAxis::Horizontal => x,
        }
    }

    pub fn offset_for_thumb_start(self, thumb_start: f32) -> f32 {
        let (track_start, track_len) = self.track_span();
        let (_, thumb_len) = self.thumb_span();
        let travel = (track_len - thumb_len).max(0.0);
        if travel <= 0.0 || self.range <= 0.0 {
            return 0.0;
        }
        (((thumb_start - track_start) / travel).clamp(0.0, 1.0)) * self.range
    }

    fn hit_rect(self) -> (f32, f32, f32, f32) {
        let (x, y, w, h) = self.track_rect;
        match self.axis {
            ScrollAxis::Vertical => (x - SCROLLBAR_HIT_SLOP, y, w + SCROLLBAR_HIT_SLOP, h),
            ScrollAxis::Horizontal => (x, y - SCROLLBAR_HIT_SLOP, w, h + SCROLLBAR_HIT_SLOP),
        }
    }
}

fn point_in_rect(x: f32, y: f32, rect: (f32, f32, f32, f32)) -> bool {
    x >= rect.0 && x <= rect.0 + rect.2 && y >= rect.1 && y <= rect.1 + rect.3
}

fn build_axis_bars(
    target: ScrollTarget,
    container_rect: (f32, f32, f32, f32),
    scrolls: (bool, bool),
    offset: (f32, f32),
    range: (f32, f32),
    out: &mut Vec<ScrollbarGeometry>,
) {
    let (cx, cy, cw, ch) = container_rect;
    let has_v = scrolls.1
        && range.1 > 0.5
        && cw >= SCROLLBAR_MIN_CROSS_AXIS
        && ch >= SCROLLBAR_MIN_THUMB + SCROLLBAR_INSET * 2.0;
    let has_h = scrolls.0
        && range.0 > 0.5
        && ch >= SCROLLBAR_MIN_CROSS_AXIS
        && cw >= SCROLLBAR_MIN_THUMB + SCROLLBAR_INSET * 2.0;
    let corner = if has_v && has_h {
        SCROLLBAR_THICKNESS + SCROLLBAR_INSET
    } else {
        0.0
    };

    if has_v {
        let track_x = cx + cw - SCROLLBAR_THICKNESS - SCROLLBAR_INSET;
        let track_y = cy + SCROLLBAR_INSET;
        let track_h = (ch - SCROLLBAR_INSET * 2.0 - corner).max(SCROLLBAR_MIN_THUMB);
        let content_h = ch + range.1;
        let thumb_h = ((ch / content_h) * track_h).clamp(SCROLLBAR_MIN_THUMB, track_h);
        let travel = (track_h - thumb_h).max(0.0);
        let ratio = (offset.1 / range.1).clamp(0.0, 1.0);
        let thumb_y = track_y + ratio * travel;
        out.push(ScrollbarGeometry {
            target,
            axis: ScrollAxis::Vertical,
            container_rect,
            track_rect: (track_x, track_y, SCROLLBAR_THICKNESS, track_h),
            thumb_rect: (track_x + 1.0, thumb_y, SCROLLBAR_THICKNESS - 2.0, thumb_h),
            offset: offset.1,
            range: range.1,
            page_size: ch,
        });
    }

    if has_h {
        let track_x = cx + SCROLLBAR_INSET;
        let track_y = cy + ch - SCROLLBAR_THICKNESS - SCROLLBAR_INSET;
        let track_w = (cw - SCROLLBAR_INSET * 2.0 - corner).max(SCROLLBAR_MIN_THUMB);
        let content_w = cw + range.0;
        let thumb_w = ((cw / content_w) * track_w).clamp(SCROLLBAR_MIN_THUMB, track_w);
        let travel = (track_w - thumb_w).max(0.0);
        let ratio = (offset.0 / range.0).clamp(0.0, 1.0);
        let thumb_x = track_x + ratio * travel;
        out.push(ScrollbarGeometry {
            target,
            axis: ScrollAxis::Horizontal,
            container_rect,
            track_rect: (track_x, track_y, track_w, SCROLLBAR_THICKNESS),
            thumb_rect: (thumb_x, track_y + 1.0, thumb_w, SCROLLBAR_THICKNESS - 2.0),
            offset: offset.0,
            range: range.0,
            page_size: cw,
        });
    }
}

fn parse_hex_byte(s: &str) -> Option<f32> {
    u8::from_str_radix(s, 16).ok().map(|v| f32::from(v) / 255.0)
}

pub(crate) fn parse_css_color(value: &str) -> Option<ColorF> {
    let trimmed = value.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        return match hex.len() {
            3 | 4 => {
                let bytes = hex.as_bytes();
                let expand = |b: u8| {
                    let pair = [b, b];
                    let s = std::str::from_utf8(&pair).ok()?;
                    parse_hex_byte(s)
                };
                let r = expand(bytes[0])?;
                let g = expand(bytes[1])?;
                let b = expand(bytes[2])?;
                let a = if bytes.len() == 4 {
                    expand(bytes[3])?
                } else {
                    1.0
                };
                Some(ColorF { r, g, b, a })
            },
            6 | 8 => {
                let r = parse_hex_byte(&hex[0..2])?;
                let g = parse_hex_byte(&hex[2..4])?;
                let b = parse_hex_byte(&hex[4..6])?;
                let a = if hex.len() == 8 {
                    parse_hex_byte(&hex[6..8])?
                } else {
                    1.0
                };
                Some(ColorF { r, g, b, a })
            },
            _ => None,
        };
    }
    let inner = trimmed
        .strip_prefix("rgba(")
        .or_else(|| trimmed.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inner
        .split([',', '/', ' '])
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let channel = |part: &str| {
        if let Some(pct) = part.strip_suffix('%') {
            pct.parse::<f32>().ok().map(|v| (v / 100.0).clamp(0.0, 1.0))
        } else {
            part.parse::<f32>()
                .ok()
                .map(|v| (v / 255.0).clamp(0.0, 1.0))
        }
    };
    let r = channel(parts[0])?;
    let g = channel(parts[1])?;
    let b = channel(parts[2])?;
    let a = if parts.len() == 4 {
        if let Some(pct) = parts[3].strip_suffix('%') {
            pct.parse::<f32>().ok()?.clamp(0.0, 100.0) / 100.0
        } else {
            parts[3].parse::<f32>().ok()?.clamp(0.0, 1.0)
        }
    } else {
        1.0
    };
    Some(ColorF { r, g, b, a })
}

fn scrollbar_colors<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    styles: &StylePlane<NodeId>,
    target: ScrollTarget,
) -> (ColorF, ColorF) {
    let default_thumb = ColorF {
        r: 0.58,
        g: 0.64,
        b: 0.72,
        a: 0.82,
    };
    let default_track = ColorF {
        r: 0.58,
        g: 0.64,
        b: 0.72,
        a: 0.16,
    };
    let anchor = match target {
        ScrollTarget::Element(node) => Some(node),
        ScrollTarget::Document => dom
            .dom_children(dom.document())
            .find(|&child| dom.kind(child) == NodeKind::Element),
    };
    let custom = |name: &str| {
        let mut cursor = anchor;
        while let Some(node) = cursor {
            if let Some(value) = styles
                .custom_properties(node)
                .and_then(|map| map.get(name))
                .and_then(|v| parse_css_color(v))
            {
                return Some(value);
            }
            cursor = dom.parent(node);
        }
        None
    };
    (
        custom("--cambium-scrollbar-thumb").unwrap_or(default_thumb),
        custom("--cambium-scrollbar-track").unwrap_or(default_track),
    )
}

fn is_single_line_text_control<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> bool {
    if dom
        .element_name(node)
        .is_some_and(|name| &*name.local == "input")
    {
        return true;
    }
    let ns = Namespace::from("");
    let is_field = dom
        .attribute(node, &ns, &LocalName::from("role"))
        .is_some_and(cambium::holds_text);
    if !is_field {
        return false;
    }
    dom.attribute(node, &ns, &LocalName::from("aria-multiline")) != Some("true")
}

impl OwnedLayout {
    pub fn scrollbars<D: LayoutDom<NodeId = NodeId>>(&self, dom: &D) -> Vec<ScrollbarGeometry> {
        let mut out = Vec::new();
        let doc_range = self.window_range();
        build_axis_bars(
            ScrollTarget::Document,
            (0.0, 0.0, self.viewport.0, self.viewport.1),
            (doc_range.0 > 0.5, doc_range.1 > 0.5),
            self.viewport_scroll,
            doc_range,
            &mut out,
        );
        self.walk_painted_geometry(dom, |node, geometry| {
            if !geometry.placement_visible || is_single_line_text_control(dom, node) {
                return;
            }
            let axes = scroll_axes(&self.styles, node);
            if !axes.0 && !axes.1 {
                return;
            }
            let Some(rect) = self.visible_rect(dom, node) else {
                return;
            };
            let range = element_scroll_range(dom, &self.styles, &self.fragments, node);
            let offset = self.element_scroll.get(&node).copied().unwrap_or_default();
            let min = self.scroll_minimum(node, range);
            let position = (offset.0 - min.0, offset.1 - min.1);
            build_axis_bars(
                ScrollTarget::Element(node),
                rect,
                axes,
                position,
                range,
                &mut out,
            );
        });
        out
    }

    /// Whether a box is in reach at a point, and nothing lies over it there. The bars of the window
    /// are over everything.
    fn in_reach_at<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        (x, y): (f32, f32),
    ) -> impl Fn(ScrollTarget) -> bool {
        let hit = std::cell::LazyCell::new(move || self.hit_test(dom, x, y));
        let holds = move |around: NodeId, node: NodeId| {
            node == around || self.holders(node).any(|at| at == around)
        };
        move |target| match target {
            ScrollTarget::Document => true,
            ScrollTarget::Element(container) => {
                hit.is_none_or(|hit| holds(container, hit) || holds(hit, container))
            },
        }
    }

    pub(crate) fn scrollbar_hit_at<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        x: f32,
        y: f32,
    ) -> Option<ScrollbarHit> {
        let bars = self.scrollbars(dom);
        let in_reach = self.in_reach_at(dom, (x, y));
        for bar in bars.into_iter().rev() {
            if !point_in_rect(x, y, bar.hit_rect()) || !in_reach(bar.target) {
                continue;
            }
            let pos = bar.coordinate(x, y);
            let (thumb_start, thumb_len) = bar.thumb_span();
            let part = if pos < thumb_start {
                ScrollbarHitPart::TrackBefore
            } else if pos > thumb_start + thumb_len {
                ScrollbarHitPart::TrackAfter
            } else {
                ScrollbarHitPart::Thumb
            };
            return Some(ScrollbarHit {
                geometry: bar,
                part,
            });
        }
        None
    }

    pub(crate) fn scrollbar_for<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        target: ScrollTarget,
        axis: ScrollAxis,
    ) -> Option<ScrollbarGeometry> {
        self.scrollbars(dom)
            .into_iter()
            .find(|bar| bar.target == target && bar.axis == axis)
    }

    pub(crate) fn hovered_scroll_containers<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        x: f32,
        y: f32,
    ) -> Vec<ScrollTarget> {
        let mut targets = Vec::new();
        let in_reach = self.in_reach_at(dom, (x, y));
        for bar in self.scrollbars(dom) {
            if point_in_rect(x, y, bar.container_rect)
                && !targets.contains(&bar.target)
                && in_reach(bar.target)
            {
                targets.push(bar.target);
            }
        }
        targets
    }

    pub(crate) fn set_scroll_offset<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        target: ScrollTarget,
        axis: ScrollAxis,
        value: f32,
    ) -> bool {
        match target {
            ScrollTarget::Document => {
                let (x, y) = self.viewport_scroll;
                self.scroll_page_to(match axis {
                    ScrollAxis::Horizontal => (value, y),
                    ScrollAxis::Vertical => (x, value),
                })
            },
            ScrollTarget::Element(node) => {
                let (scrolls_x, scrolls_y) = scroll_axes(&self.styles, node);
                let range = element_scroll_range(dom, &self.styles, &self.fragments, node);
                let current = self.element_scroll.get(&node).copied().unwrap_or_default();
                let min = self.scroll_minimum(node, range);
                let next = match axis {
                    ScrollAxis::Horizontal if scrolls_x => {
                        (min.0 + value.clamp(0.0, range.0), current.1)
                    },
                    ScrollAxis::Vertical if scrolls_y => {
                        (current.0, min.1 + value.clamp(0.0, range.1))
                    },
                    _ => current,
                };
                if next != current {
                    self.element_scroll_mut().insert(node, next);
                    true
                } else {
                    false
                }
            },
        }
    }

    pub(crate) fn scroll_by_keyboard<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        focused: Option<NodeId>,
        cursor: (f32, f32),
        action: KeyboardScrollAction,
    ) -> Option<ScrollTarget> {
        let axis = match action {
            KeyboardScrollAction::LineLeft | KeyboardScrollAction::LineRight => {
                ScrollAxis::Horizontal
            },
            _ => ScrollAxis::Vertical,
        };
        let mut candidates: Vec<ScrollTarget> = Vec::new();
        let push_holders = |start: Option<NodeId>, out: &mut Vec<ScrollTarget>| {
            let holders = start.into_iter().flat_map(|node| self.holders(node));
            for node in start.into_iter().chain(holders) {
                let axes = scroll_axes(&self.styles, node);
                let matches = match axis {
                    ScrollAxis::Horizontal => axes.0,
                    ScrollAxis::Vertical => axes.1,
                };
                if matches {
                    let target = ScrollTarget::Element(node);
                    if !out.contains(&target) {
                        out.push(target);
                    }
                }
            }
        };
        push_holders(focused, &mut candidates);
        let hit = self.hit_test(dom, cursor.0, cursor.1);
        push_holders(hit, &mut candidates);
        if !candidates.contains(&ScrollTarget::Document) {
            candidates.push(ScrollTarget::Document);
        }
        for bar in self.scrollbars(dom) {
            if bar.axis == axis && !candidates.contains(&bar.target) {
                candidates.push(bar.target);
            }
        }

        const LINE_PX: f32 = 48.0;
        for target in candidates {
            let Some(bar) = self.scrollbar_for(dom, target, axis) else {
                continue;
            };
            let next = match action {
                KeyboardScrollAction::LineUp | KeyboardScrollAction::LineLeft => {
                    bar.offset - LINE_PX
                },
                KeyboardScrollAction::LineDown | KeyboardScrollAction::LineRight => {
                    bar.offset + LINE_PX
                },
                KeyboardScrollAction::PageUp => bar.offset - (bar.page_size * 0.85).max(LINE_PX),
                KeyboardScrollAction::PageDown => bar.offset + (bar.page_size * 0.85).max(LINE_PX),
                KeyboardScrollAction::Start => 0.0,
                KeyboardScrollAction::End => bar.range,
            };
            if self.set_scroll_offset(dom, target, axis, next) {
                return Some(target);
            }
        }
        None
    }

    pub(crate) fn append_scrollbars_with_state<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        list: &mut LiveryPaintList,
        cursor: (f32, f32),
        dragging: Option<(ScrollTarget, ScrollAxis)>,
        alpha: &impl Fn(ScrollTarget) -> f32,
        covers: &impl Fn(NodeId) -> Option<Vec<(f32, f32, f32, f32)>>,
    ) {
        let in_reach = self.in_reach_at(dom, cursor);
        for bar in self.scrollbars(dom) {
            let is_dragging = dragging == Some((bar.target, bar.axis));
            let container_hovered =
                point_in_rect(cursor.0, cursor.1, bar.container_rect) && in_reach(bar.target);
            let track_hovered =
                container_hovered && point_in_rect(cursor.0, cursor.1, bar.hit_rect());
            let fade_alpha = alpha(bar.target).clamp(0.0, 1.0);
            let hover_alpha = if is_dragging || track_hovered {
                1.0
            } else if container_hovered {
                SCROLLBAR_HOVER_ALPHA
            } else {
                0.0
            };
            let effective = fade_alpha.max(hover_alpha);
            if effective <= 0.01 {
                continue;
            }
            let covers = match bar.target {
                ScrollTarget::Document => Some(Vec::new()),
                ScrollTarget::Element(container) => covers(container),
            };
            let Some(covers) = covers else {
                continue;
            };
            let mut paint = |rect, color| {
                for (x, y, width, height) in uncovered(rect, bar.axis, &covers) {
                    let origin = LayoutPoint::new(x, y);
                    let size = LayoutSize::new(width, height);
                    list.push_overlay_rect(LayoutRect::from_origin_and_size(origin, size), color);
                }
            };
            let (mut thumb_color, mut track_color) =
                scrollbar_colors(dom, &self.styles, bar.target);
            if is_dragging || track_hovered {
                track_color.a *= effective;
                paint(bar.track_rect, track_color);
            }
            thumb_color.a *= effective;
            paint(bar.thumb_rect, thumb_color);
        }
    }
}
