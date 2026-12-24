use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TouchActionFlags {
    pub pan_left: bool,
    pub pan_right: bool,
    pub pan_up: bool,
    pub pan_down: bool,
    pub pinch_zoom: bool,
}

impl TouchActionFlags {
    pub const AUTO: Self = Self {
        pan_left: true,
        pan_right: true,
        pan_up: true,
        pan_down: true,
        pinch_zoom: true,
    };

    pub const NONE: Self = Self {
        pan_left: false,
        pan_right: false,
        pan_up: false,
        pan_down: false,
        pinch_zoom: false,
    };

    pub fn parse_css(value: &str) -> Self {
        let trimmed = value.trim();
        if trimmed.eq_ignore_ascii_case("auto") || trimmed.eq_ignore_ascii_case("manipulation") {
            return Self::AUTO;
        }
        if trimmed.eq_ignore_ascii_case("none") {
            return Self::NONE;
        }
        let mut flags = Self::NONE;
        let mut any = false;
        for token in trimmed.split_ascii_whitespace() {
            if token.eq_ignore_ascii_case("pan-x") {
                flags.pan_left = true;
                flags.pan_right = true;
                any = true;
            } else if token.eq_ignore_ascii_case("pan-left") {
                flags.pan_left = true;
                any = true;
            } else if token.eq_ignore_ascii_case("pan-right") {
                flags.pan_right = true;
                any = true;
            } else if token.eq_ignore_ascii_case("pan-y") {
                flags.pan_up = true;
                flags.pan_down = true;
                any = true;
            } else if token.eq_ignore_ascii_case("pan-up") {
                flags.pan_up = true;
                any = true;
            } else if token.eq_ignore_ascii_case("pan-down") {
                flags.pan_down = true;
                any = true;
            } else if token.eq_ignore_ascii_case("pinch-zoom") {
                flags.pinch_zoom = true;
                any = true;
            }
        }
        if any { flags } else { Self::AUTO }
    }

    pub const fn intersect(self, other: Self) -> Self {
        Self {
            pan_left: self.pan_left && other.pan_left,
            pan_right: self.pan_right && other.pan_right,
            pan_up: self.pan_up && other.pan_up,
            pan_down: self.pan_down && other.pan_down,
            pinch_zoom: self.pinch_zoom && other.pinch_zoom,
        }
    }

    pub const fn allows_any_pan(self) -> bool {
        self.pan_left || self.pan_right || self.pan_up || self.pan_down
    }

    pub fn filter_delta(self, dx: f32, dy: f32) -> (f32, f32) {
        let filtered_x = if (dx < 0.0 && self.pan_left) || (dx > 0.0 && self.pan_right) {
            dx
        } else {
            0.0
        };
        let filtered_y = if (dy < 0.0 && self.pan_up) || (dy > 0.0 && self.pan_down) {
            dy
        } else {
            0.0
        };
        (filtered_x, filtered_y)
    }
}

impl OwnedLayout {
    pub(crate) fn effective_touch_action<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        start: NodeId,
    ) -> TouchActionFlags {
        let mut flags = TouchActionFlags::AUTO;
        let mut cursor = Some(start);
        while let Some(node) = cursor {
            if let Some(value) = self.styles.computed_style(node, "touch-action") {
                flags = flags.intersect(TouchActionFlags::parse_css(&value));
                if !flags.allows_any_pan() && !flags.pinch_zoom {
                    return TouchActionFlags::NONE;
                }
            }
            cursor = dom.parent(node);
        }
        flags
    }
}
