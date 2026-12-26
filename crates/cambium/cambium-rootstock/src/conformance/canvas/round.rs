//! Boxes with rounded corners, and the borders around them.
use paint_list_api::{
    BorderItem, BorderRadius, BorderStyle, ColorF, LayoutRect, LayoutSize, NormalBorder,
};

use super::At;

/// Radii that are too large for the box, made smaller by one factor as CSS has it.
pub(super) fn fitted(rect: &LayoutRect, radius: &BorderRadius) -> BorderRadius {
    let (width, height) = (rect.width(), rect.height());
    let by = [
        (width, radius.top_left.width + radius.top_right.width),
        (width, radius.bottom_left.width + radius.bottom_right.width),
        (height, radius.top_left.height + radius.bottom_left.height),
        (height, radius.top_right.height + radius.bottom_right.height),
    ]
    .into_iter()
    .filter(|(side, corners)| corners > side)
    .fold(1.0_f32, |by, (side, corners)| by.min(side / corners));
    let corner = |corner: LayoutSize| LayoutSize::new(corner.width * by, corner.height * by);
    BorderRadius {
        top_left: corner(radius.top_left),
        top_right: corner(radius.top_right),
        bottom_left: corner(radius.bottom_left),
        bottom_right: corner(radius.bottom_right),
    }
}

/// The colour of a border at a point. None where it is not.
pub(super) fn border_at(border: &BorderItem, sides: &NormalBorder, at: At) -> Option<ColorF> {
    let (outer, widths) = (&border.placement.bounds, &border.widths);
    if !is_in_round(outer, &sides.radius, at) {
        return None;
    }
    let inner = outer.inner_box(*widths);
    let inside = |corner: LayoutSize, across: f32, down: f32| {
        LayoutSize::new(
            (corner.width - across).max(0.0),
            (corner.height - down).max(0.0),
        )
    };
    let radius = BorderRadius {
        top_left: inside(sides.radius.top_left, widths.left, widths.top),
        top_right: inside(sides.radius.top_right, widths.right, widths.top),
        bottom_left: inside(sides.radius.bottom_left, widths.left, widths.bottom),
        bottom_right: inside(sides.radius.bottom_right, widths.right, widths.bottom),
    };
    if is_in_round(&inner, &radius, at) {
        return None;
    }
    let [x, y] = at;
    [
        (x - outer.min.x, widths.left, &sides.left),
        (outer.max.x - x, widths.right, &sides.right),
        (y - outer.min.y, widths.top, &sides.top),
        (outer.max.y - y, widths.bottom, &sides.bottom),
    ]
    .into_iter()
    .filter(|(_, width, side)| {
        *width > 0.0 && !matches!(side.style, BorderStyle::None | BorderStyle::Hidden)
    })
    .min_by(|(near, width, _), (other, wide, _)| (near / width).total_cmp(&(other / wide)))
    .map(|(.., side)| side.color)
}

pub(super) fn is_in(rect: &LayoutRect, [x, y]: At) -> bool {
    (rect.min.x..rect.max.x).contains(&x) && (rect.min.y..rect.max.y).contains(&y)
}

pub(super) fn is_in_round(rect: &LayoutRect, radius: &BorderRadius, at: At) -> bool {
    if !is_in(rect, at) {
        return false;
    }
    let [x, y] = at;
    let (left, right) = (x - rect.min.x, rect.max.x - x);
    let (top, bottom) = (y - rect.min.y, rect.max.y - y);
    [
        (left, top, radius.top_left),
        (right, top, radius.top_right),
        (left, bottom, radius.bottom_left),
        (right, bottom, radius.bottom_right),
    ]
    .into_iter()
    .all(|(across, down, corner)| {
        if across >= corner.width || down >= corner.height {
            return true;
        }
        let across = 1.0 - across / corner.width;
        let down = 1.0 - down / corner.height;
        across.hypot(down) <= 1.0
    })
}
