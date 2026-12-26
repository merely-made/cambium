//! How dark the shadow of a box is at a point.
use paint_list_api::{
    BorderRadius, BoxShadowClipMode, ColorF, LayoutPoint, LayoutRect, LayoutSize, ShadowItem,
};

use super::At;
use super::round::{fitted, is_in_round};

/// In how many rows the blurred shape is added up.
const ROWS: usize = 24;

type Shape = (LayoutRect, BorderRadius);

pub(super) struct Shadow {
    around: Shape,
    /// What casts it, moved and spread. None if nothing of it is left.
    shape: Option<Shape>,
    deviation: f32,
    is_inset: bool,
    color: ColorF,
}

impl Shadow {
    pub(super) fn of(item: &ShadowItem) -> Self {
        let is_inset = item.clip_mode == BoxShadowClipMode::Inset;
        let by = item.spread_radius * if is_inset { -1.0 } else { 1.0 };
        let (rect, offset) = (item.box_bounds, item.offset);
        let shape = LayoutRect::new(
            LayoutPoint::new(rect.min.x + offset.x - by, rect.min.y + offset.y - by),
            LayoutPoint::new(rect.max.x + offset.x + by, rect.max.y + offset.y + by),
        );
        let is_left = shape.max.x > shape.min.x && shape.max.y > shape.min.y;
        Self {
            around: (rect, fitted(&rect, &item.border_radius)),
            shape: is_left.then(|| (shape, fitted(&shape, &spread(&item.border_radius, by)))),
            deviation: item.blur_radius / 2.0,
            is_inset,
            color: item.color,
        }
    }

    pub(super) fn bounds(&self) -> [f32; 4] {
        let (rect, reach) = match self.shape {
            Some((shape, _)) if !self.is_inset => (shape, self.deviation * 3.0),
            _ => (self.around.0, 0.0),
        };
        let (min, max) = (rect.min, rect.max);
        [min.x - reach, min.y - reach, max.x + reach, max.y + reach]
    }

    /// None where it leaves everything as it is.
    pub(super) fn at(&self, at: At) -> Option<ColorF> {
        let (rect, radius) = &self.around;
        if is_in_round(rect, radius, at) != self.is_inset {
            return None;
        }
        let cast = self
            .shape
            .as_ref()
            .map_or(0.0, |shape| self.cast(shape, at));
        let share = if self.is_inset { 1.0 - cast } else { cast };
        let a = self.color.a * share;
        (a > 0.0).then_some(ColorF { a, ..self.color })
    }

    fn cast(&self, (rect, radius): &Shape, at: At) -> f32 {
        let deviation = self.deviation;
        if deviation <= 0.0 {
            return f32::from(u8::from(is_in_round(rect, radius, at)));
        }
        let from = rect.min.y.max(at[1] - deviation * 3.0);
        let to = rect.max.y.min(at[1] + deviation * 3.0);
        if from >= to {
            return 0.0;
        }
        let height = (to - from) / ROWS as f32;
        let below = |edge: f32, at: f32| share_below((edge - at) / deviation);
        let rows = (0..ROWS).map(|row| {
            let top = from + height * row as f32;
            let weight = below(top + height, at[1]) - below(top, at[1]);
            let [left, right] = row_of(rect, radius, top + height / 2.0);
            weight * (below(right, at[0]) - below(left, at[0]))
        });
        rows.sum()
    }
}

/// CSS keeps a small corner sharp when a larger spread moves it outwards.
fn spread(radius: &BorderRadius, by: f32) -> BorderRadius {
    let side = |radius: f32| {
        if radius < by {
            radius + by * (1.0 + (radius / by - 1.0).powi(3))
        } else {
            (radius + by).max(0.0)
        }
    };
    let corner = |corner: LayoutSize| LayoutSize::new(side(corner.width), side(corner.height));
    BorderRadius {
        top_left: corner(radius.top_left),
        top_right: corner(radius.top_right),
        bottom_left: corner(radius.bottom_left),
        bottom_right: corner(radius.bottom_right),
    }
}

/// Where a line across a rounded box begins and ends.
fn row_of(rect: &LayoutRect, radius: &BorderRadius, y: f32) -> [f32; 2] {
    let cut = |top: LayoutSize, bottom: LayoutSize| {
        let cut = |corner: LayoutSize, down: f32| {
            if down >= corner.height {
                return 0.0;
            }
            let down = 1.0 - down / corner.height;
            corner.width * (1.0 - (1.0 - down * down).max(0.0).sqrt())
        };
        cut(top, y - rect.min.y).max(cut(bottom, rect.max.y - y))
    };
    [
        rect.min.x + cut(radius.top_left, radius.bottom_left),
        rect.max.x - cut(radius.top_right, radius.bottom_right),
    ]
}

/// About the share of a normal distribution below `at` standard deviations.
fn share_below(at: f32) -> f32 {
    1.0 / (1.0 + (-0.070_56 * at.powi(3) - 1.5976 * at).exp())
}
