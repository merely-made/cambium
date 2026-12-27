use super::*;

impl GraphLabelPlacement {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Above => "above",
            Self::Below => "below",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub(super) fn side(self) -> scenery::labels::LabelSide {
        use scenery::labels::LabelSide;
        match self {
            Self::Above => LabelSide::Above,
            Self::Below => LabelSide::Below,
            Self::Left => LabelSide::Left,
            Self::Right => LabelSide::Right,
        }
    }

    pub(super) fn from_side(side: scenery::labels::LabelSide) -> Self {
        use scenery::labels::LabelSide;
        match side {
            LabelSide::Above => Self::Above,
            LabelSide::Below => Self::Below,
            LabelSide::Left => Self::Left,
            LabelSide::Right => Self::Right,
        }
    }

    #[cfg(test)]
    pub(super) fn bounds(
        self,
        x: f32,
        y: f32,
        clearance: f32,
        canvas: Size,
        text_width: f32,
    ) -> LabelBox {
        use scenery::labels::{LabelWish, Sides, label_rect};
        let wish = LabelWish {
            instance: sceno::InstanceId(0),
            body: sceno::Rect::new(sceno::Vec2::new(x, y), Default::default()),
            text: sceno::Size2::new(text_width, 14.),
            gap: clearance,
            sides: Sides::only(self.side()),
            squeeze: true,
        };
        LabelBox::from_rect(label_rect(
            &wish,
            self.side(),
            sceno::Size2::new(canvas.width, canvas.height),
            true,
        ))
    }
}

impl LabelBox {
    pub(super) fn from_rect(r: sceno::Rect) -> Self {
        Self {
            left: r.origin.x,
            top: r.origin.y,
            width: r.size.w,
            height: r.size.h,
        }
    }
    pub(super) fn rect(self) -> sceno::Rect {
        sceno::Rect::new(
            sceno::Vec2::new(self.left, self.top),
            sceno::Size2::new(self.width, self.height),
        )
    }
    #[cfg(test)]
    pub(super) fn overlaps(self, other: Self) -> bool {
        scenery::geometry::rects_meet(self.rect(), other.rect(), 2.)
    }
}

impl ResolvedGraphLabel {
    pub(super) fn style(self) -> String {
        let LabelBox {
            left,
            top,
            width,
            height,
        } = self.bounds;
        let align = match self.placement {
            GraphLabelPlacement::Above | GraphLabelPlacement::Below => "center",
            GraphLabelPlacement::Left => "right",
            GraphLabelPlacement::Right => "left",
        };
        format!(
            "position:absolute;left:{left}px;top:{top}px;width:{width}px;height:{height}px;text-align:{align};overflow:hidden;text-overflow:ellipsis;"
        )
    }
}
