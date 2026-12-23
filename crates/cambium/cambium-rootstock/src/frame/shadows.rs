//! The portable renderer refuses a whole frame over one rounded or blurred shadow,
//! so a portable capture carries its shadows as plain shapes.

use std::f32::consts::FRAC_1_SQRT_2;

use paint_list_api::{
    BorderRadius, BoxShadowClipMode, ClipKind, ClipSpec, ColorF, CommonPlacement, LayoutPoint,
    LayoutRect, LayoutVector2D, PaintCmd, PaintEnvelope, PathCommand, PathData, PathItem,
    ShadowItem,
};

#[cfg(test)]
#[path = "shadows/tests.rs"]
mod tests;

/// A blur is drawn in steps too faint to tell apart.
const STEP: f32 = 3.0 / 255.0;
const MOST_STEPS: f32 = 32.0;
/// How far the handles of a quarter circle reach towards its corner.
const HANDLE: f32 = 0.552_284_8;

pub(super) fn as_shapes(mut envelope: PaintEnvelope) -> PaintEnvelope {
    if envelope
        .commands
        .iter()
        .any(|command| matches!(command, PaintCmd::DrawShadow(_)))
    {
        for command in std::mem::take(&mut envelope.commands) {
            match command {
                PaintCmd::DrawShadow(shadow) => draw(&shadow, &mut envelope.commands),
                other => envelope.commands.push(other),
            }
        }
    }
    envelope
}

fn draw(shadow: &ShadowItem, commands: &mut Vec<PaintCmd>) {
    let (offset, blur, color) = (shadow.offset, shadow.blur_radius, shadow.color);
    let bounds = shadow.box_bounds;
    let numbers = [
        bounds.min.x,
        bounds.min.y,
        bounds.max.x,
        bounds.max.y,
        offset.x,
        offset.y,
        blur,
        shadow.spread_radius,
        color.a,
    ];
    if color.a <= 0.0 || !numbers.into_iter().all(f32::is_finite) {
        return;
    }
    let inset = shadow.clip_mode == BoxShadowClipMode::Inset;
    let spread = if inset {
        -shadow.spread_radius
    } else {
        shadow.spread_radius
    };
    let deviation = blur.max(0.0) * 0.5;
    let edge = Outline::of(&bounds, &shadow.border_radius);
    let shape = edge
        .resized([spread; 2], |radius| spread_corner(radius, spread))
        .map(|shape| shape.moved(offset));
    let margin = deviation * 3.0 + spread.abs() + offset.x.abs().max(offset.y.abs()) + 1.0;
    let Some(around) = edge.resized([margin; 2], |_| 0.0) else {
        return;
    };

    let mut clip = PathData::default();
    if !inset {
        around.trace(&mut clip, true);
    }
    edge.trace(&mut clip, inset);
    commands.push(PaintCmd::PushClip(ClipSpec {
        kind: ClipKind::Path(clip),
    }));
    let steps = (color.a / STEP)
        .min(blur * 4.0)
        .clamp(1.0, MOST_STEPS)
        .ceil();
    let share = color.a.min(1.0) / steps;
    for step in 0..steps as usize {
        let step = step as f32;
        let level = (step + 0.5) / steps;
        let level = if inset { 1.0 - level } else { level };
        let outline = shape.and_then(|shape| shape.blurred(level, deviation));
        let mut path = PathData::default();
        match (outline, inset) {
            (Some(outline), false) => outline.trace(&mut path, true),
            (Some(outline), true) => {
                around.trace(&mut path, true);
                outline.trace(&mut path, false);
            },
            (None, false) => break,
            (None, true) => around.trace(&mut path, true),
        }
        commands.push(PaintCmd::DrawPath(PathItem {
            placement: CommonPlacement::new(around.bounds()),
            path,
            fill: Some(ColorF {
                a: share / (1.0 - share * step),
                ..color
            }),
            stroke: None,
        }));
    }
    commands.push(PaintCmd::PopClip);
}

/// CSS keeps a small corner sharp when a larger spread moves it outwards.
fn spread_corner(radius: f32, spread: f32) -> f32 {
    if radius < spread {
        radius + spread * (1.0 + (radius / spread - 1.0).powi(3))
    } else {
        (radius + spread).max(0.0)
    }
}

/// The share of a normal distribution below `at` standard deviations.
fn below(at: f32) -> f32 {
    1.0 / (1.0 + (-0.070_56 * at.powi(3) - 1.5976 * at).exp())
}

/// The other way around.
fn quantile(share: f32) -> f32 {
    4.91 * (share.powf(0.14) - (1.0 - share).powf(0.14))
}

/// How far the line of `level` lies outside the side of a blurred box, `half` from its
/// middle. None where the whole box is fainter than that.
fn reach(half: f32, other: f32, level: f32, deviation: f32) -> Option<f32> {
    let share =
        |half: f32, at: f32| below((at + half) / deviation) - below((at - half) / deviation);
    let level = level / share(other, 0.0);
    if share(half, 0.0) <= level {
        return None;
    }
    let (mut inside, mut outside) = (0.0, half + deviation * 4.0);
    for _ in 0..16 {
        let middle = (inside + outside) / 2.0;
        if share(half, middle) > level {
            inside = middle;
        } else {
            outside = middle;
        }
    }
    Some(inside - half)
}

#[derive(Clone, Copy)]
struct Outline {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    /// Across and down, clockwise from the top left.
    corners: [[f32; 2]; 4],
}

impl Outline {
    fn of(bounds: &LayoutRect, radius: &BorderRadius) -> Self {
        Self {
            left: bounds.min.x,
            top: bounds.min.y,
            right: bounds.max.x,
            bottom: bounds.max.y,
            corners: [
                radius.top_left,
                radius.top_right,
                radius.bottom_right,
                radius.bottom_left,
            ]
            .map(|corner| [corner.width, corner.height].map(|radius| radius.max(0.0))),
        }
        .fitted()
    }

    fn bounds(self) -> LayoutRect {
        LayoutRect::new(
            LayoutPoint::new(self.left, self.top),
            LayoutPoint::new(self.right, self.bottom),
        )
    }

    /// Corners that would overlap get smaller together.
    fn fitted(mut self) -> Self {
        let [tl, tr, br, bl] = self.corners;
        let (width, height) = (self.right - self.left, self.bottom - self.top);
        let share = [
            (width, tl[0] + tr[0]),
            (height, tr[1] + br[1]),
            (width, br[0] + bl[0]),
            (height, bl[1] + tl[1]),
        ]
        .into_iter()
        .filter(|(side, corners)| corners > side)
        .map(|(side, corners)| side / corners)
        .fold(1.0, f32::min);
        self.corners = self
            .corners
            .map(|corner| corner.map(|radius| radius * share));
        self
    }

    /// None once nothing of it is left.
    fn resized(self, [across, down]: [f32; 2], corner: impl Fn(f32) -> f32) -> Option<Self> {
        let resized = Self {
            left: self.left - across,
            top: self.top - down,
            right: self.right + across,
            bottom: self.bottom + down,
            corners: self.corners.map(|radii| radii.map(&corner)),
        };
        (resized.right > resized.left && resized.bottom > resized.top).then(|| resized.fitted())
    }

    fn moved(self, by: LayoutVector2D) -> Self {
        Self {
            left: self.left + by.x,
            top: self.top + by.y,
            right: self.right + by.x,
            bottom: self.bottom + by.y,
            ..self
        }
    }

    /// About where this shape is `level` opaque once it is blurred: its sides are exact,
    /// and so is a sharp corner on its diagonal.
    fn blurred(self, level: f32, deviation: f32) -> Option<Self> {
        if deviation == 0.0 {
            return Some(self);
        }
        let width = (self.right - self.left) / 2.0;
        let height = (self.bottom - self.top) / 2.0;
        let across = reach(width, height, level, deviation)?;
        let down = reach(height, width, level, deviation)?;
        let side = -deviation * quantile(level);
        let sharp = (deviation * quantile(level.sqrt()) + side) / (1.0 - FRAC_1_SQRT_2);
        self.resized([across, down], |radius| side + radius.hypot(sharp - side))
    }

    fn trace(self, path: &mut PathData, clockwise: bool) {
        let [tl, tr, br, bl] = self.corners;
        let Self {
            left,
            top,
            right,
            bottom,
            ..
        } = self;
        let mut turns = [
            ([left, top + tl[1]], [left, top], [left + tl[0], top]),
            ([right - tr[0], top], [right, top], [right, top + tr[1]]),
            (
                [right, bottom - br[1]],
                [right, bottom],
                [right - br[0], bottom],
            ),
            (
                [left + bl[0], bottom],
                [left, bottom],
                [left, bottom - bl[1]],
            ),
        ];
        if !clockwise {
            turns.reverse();
            for (from, _, to) in &mut turns {
                std::mem::swap(from, to);
            }
        }
        let point = |[x, y]: [f32; 2]| LayoutPoint::new(x, y);
        for (index, (from, corner, to)) in turns.into_iter().enumerate() {
            path.commands.push(match index {
                0 => PathCommand::MoveTo(point(from)),
                _ => PathCommand::LineTo(point(from)),
            });
            if from != to {
                let handle = |end: [f32; 2]| {
                    point([0, 1].map(|axis| end[axis] + (corner[axis] - end[axis]) * HANDLE))
                };
                path.commands.push(PathCommand::CurveTo {
                    control1: handle(from),
                    control2: handle(to),
                    to: point(to),
                });
            }
        }
        path.commands.push(PathCommand::Close);
    }
}
