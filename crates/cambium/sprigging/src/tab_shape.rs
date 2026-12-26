//! A panel whose edge climbs around its selected tab, as one line. The labels are the tabs' own.
use crate::button_shape::{closed, faded, named};
use crate::contour::{P, arc, cubic, offset, spread};
use crate::{ColorF, Leaf, PaintCx, Size, SizeHint, round_stroke};

mod fade;
pub use fade::{TabsFade, TabsFadeLeaf};

named! {
    /// The names are those a theme publishes in `--tabard-tab-contour`.
    TabContour {
        #[default] Uneven "uneven",
        Facets "facets",
        Rounded "rounded",
        Flare "flare",
        Arch "arch",
        Leaf "leaf",
        Ticket "ticket",
        Ribbon "ribbon",
        Brace "brace",
    }
}

/// From the left side of a tab to its right one, in px.
pub type TabSpan = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsColors {
    pub line: ColorF,
    pub fill: ColorF,
    /// Behind a tab that isn't selected, under the pointer or held.
    pub tint: ColorF,
    /// It has to stand out on what the tab with the focus has behind it. See `standing_out`.
    pub focus: ColorF,
}

/// A tab under the pointer that isn't the selected one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabTouch {
    pub span: TabSpan,
    /// How far a press has come, from 0 to 1.
    pub press: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabsPaint {
    pub contour: TabContour,
    /// How pronounced the contour is, from 0 to 1.
    pub strength: f32,
    /// The tabs go from right to left, and so does the contour.
    pub mirrored: bool,
    /// Where the panel begins below the strip.
    pub strip: f32,
    /// What can be seen of the strip. Nothing is raised outside of it.
    pub seen: TabSpan,
    pub raised: Option<TabSpan>,
    pub touched: Vec<TabTouch>,
    pub focus: Option<TabSpan>,
    /// How thick the focus ring is, in px. There is none at 0.
    pub focus_width: f32,
    pub colors: TabsColors,
}

/// How wide the outline is, in px.
pub const TAB_LINE: f32 = 1.5;
const LINE: f32 = TAB_LINE;
/// How far inside the middle of the outline the focus ring starts.
const RING: f32 = 2.5;
/// The same under the point of a brace, which already takes some of the room above the word.
const RING_IN_BRACE: f32 = 1.5;
/// The same for the ring of another tab beside the raised one.
const APART: f32 = 2.0;
/// A ring that is wider would lie on the name in a strip of the least height.
const MOST_RING_WIDTH: f32 = 4.0;

impl TabContour {
    fn ring(self) -> f32 {
        match self {
            Self::Brace => RING_IN_BRACE,
            _ => RING,
        }
    }
}

impl TabsPaint {
    /// The line around a tab, from the panel's edge up and back down to it.
    pub fn climb(&self, span: TabSpan) -> Vec<P> {
        let (top, foot) = (LINE / 2.0, self.strip - LINE / 2.0);
        let mut strength = 0.35 + 0.65 * self.strength;
        let mut sides = slopes(self.contour, span, top, foot, strength);
        // A tab that is too narrow for its slopes has less pronounced ones.
        while sides[0][sides[0].len() - 1][0] > sides[1][0][0] && strength > 0.05 {
            strength *= 0.8;
            sides = slopes(self.contour, span, top, foot, strength);
        }
        let mut line = sides.concat();
        if self.mirrored {
            line.reverse();
            for point in &mut line {
                point[0] = span[0] + span[1] - point[0];
            }
        }
        for point in &mut line {
            point[0] = point[0].max(self.seen[0]).min(self.seen[1]);
        }
        line
    }

    /// The closed line of the focus ring. Beside the raised tab it goes along that one's slope.
    pub fn ring(&self) -> Option<Vec<P>> {
        let span = self.focus.filter(|span| self.is_seen(*span))?;
        if self.ring_width() <= 0.0 {
            return None;
        }
        let ring = offset(
            &self.climb(span),
            -self.contour.ring() - self.ring_width() / 2.0,
        );
        if ring.len() < 3 {
            return None;
        }
        let raised = (self.raised).filter(|raised| *raised != span && self.is_seen(*raised));
        Some(match raised {
            Some(raised) => self.kept_apart(ring, raised),
            None => ring,
        })
    }

    fn ring_width(&self) -> f32 {
        self.focus_width.clamp(0.0, MOST_RING_WIDTH)
    }

    fn kept_apart(&self, ring: Vec<P>, raised: TabSpan) -> Vec<P> {
        let is_after = |[a, b]: [f32; 2], [c, d]: [f32; 2]| c + d > a + b;
        let edge = offset(&self.climb(raised), APART + self.ring_width() / 2.0);
        let own = width(&ring);
        let after = is_after([own[0], own[1]], raised);
        let kept: Vec<P> = spread(&ring, 0.5)
            .into_iter()
            .map(|[x, y]| match (row(&edge, y), after) {
                (Some([left, _]), true) => [x.min(left), y],
                (Some([_, right]), false) => [x.max(right), y],
                (None, _) => [x, y],
            })
            .collect();
        // While the raised part slides over a tab, that tab's ring is whole on top of it.
        let left = width(&kept);
        match left[1] - left[0] < 0.6 * (own[1] - own[0]) {
            true => ring,
            false => kept,
        }
    }

    fn is_seen(&self, span: TabSpan) -> bool {
        span[0] < self.seen[1] - 1.0 && span[1] > self.seen[0] + 1.0
    }
}

fn width(line: &[P]) -> [f32; 2] {
    line.iter().fold([f32::MAX, f32::MIN], |[left, right], p| {
        [left.min(p[0]), right.max(p[0])]
    })
}

/// Where a closed line is farthest left and right at the height `y`.
fn row(line: &[P], y: f32) -> Option<[f32; 2]> {
    let mut found: Option<[f32; 2]> = None;
    for (i, p) in line.iter().enumerate() {
        let q = line[(i + 1) % line.len()];
        if (p[1] - y) * (q[1] - y) > 0.0 || p[1] == q[1] {
            continue;
        }
        let x = p[0] + (q[0] - p[0]) * (y - p[1]) / (q[1] - p[1]);
        let [left, right] = found.unwrap_or([x, x]);
        found = Some([left.min(x), right.max(x)]);
    }
    found
}

/// The left side from the foot to the top, and the right side back down.
fn slopes(contour: TabContour, [x0, x1]: TabSpan, top: f32, foot: f32, a: f32) -> [Vec<P>; 2] {
    let h = foot - top;
    let mirror = |left: &[P]| left.iter().rev().map(|[x, y]| [x0 + x1 - x, *y]).collect();
    let mut right = None;
    let left = match contour {
        TabContour::Uneven => {
            right = Some(vec![[x1 - 0.1 * h * a, top], [x1 + 0.25 * h * a, foot]]);
            vec![[x0 - 0.55 * h * a, foot], [x0 + 0.7 * h * a, top]]
        },
        TabContour::Facets => vec![[x0 - 0.4 * h * a, foot], [x0 + 0.35 * h * a, top]],
        TabContour::Rounded => {
            let r = 0.32 * h * a;
            [
                arc(x0 - r, foot - r, r, 90.0, 0.0),
                arc(x0 + r, top + r, r, 180.0, 270.0),
            ]
            .concat()
        },
        TabContour::Flare => {
            let (out, inward) = (x0 - 0.1 * h, x0 + 0.3 * h * a);
            cubic(
                [out, foot],
                [inward, foot - 0.35 * h],
                [inward, top + 0.35 * h],
                [out, top],
                20,
            )
        },
        TabContour::Arch => cubic(
            [x0 - 0.7 * h * a, foot],
            [x0 + 0.25 * h * a, foot],
            [x0 - 0.1 * h * a, top],
            [x0 + 0.85 * h * a, top],
            22,
        ),
        TabContour::Leaf => {
            right = Some(cubic(
                [x1 - 0.2 * h, top],
                [x1 + 0.35 * h * a, top],
                [x1 - 0.1 * h, foot],
                [x1 + 0.5 * h * a, foot],
                22,
            ));
            cubic(
                [x0 - 0.75 * h * a, foot],
                [x0 + 0.15 * h, foot],
                [x0 - 0.05 * h, top],
                [x0 + 0.9 * h * a, top],
                22,
            )
        },
        TabContour::Ticket => {
            let mut left = vec![[x0, foot]];
            left.extend(arc(x0, top, 0.3 * h * a, 90.0, 0.0));
            left
        },
        TabContour::Ribbon => {
            right = Some(vec![
                [x1, top],
                [x1 - 0.3 * h * a, (top + foot) / 2.0],
                [x1, foot],
            ]);
            vec![[x0, foot], [x0, top]]
        },
        TabContour::Brace => {
            // The word is about 20 px high with some room, and the point gets what is left above it.
            let peak = (h / 2.0 - 10.0).min(0.2 * h).max(0.04 * h);
            let (middle, shoulder) = ((x0 + x1) / 2.0, top + peak);
            let bend = (x0 + 0.5 * h * a).min(middle);
            let near = |by: f32| (middle - by * h).max(bend);
            let mut left = cubic(
                [x0 - 0.45 * h * a, foot],
                [x0 + 0.1 * h, foot],
                [x0 - 0.05 * h, shoulder],
                [bend, shoulder],
                18,
            );
            left.extend(cubic(
                [near(0.25), shoulder],
                [near(0.1), shoulder],
                [near(0.07), shoulder - 0.15 * peak],
                [middle, top],
                8,
            ));
            left
        },
    };
    let right = right.unwrap_or_else(|| mirror(&left));
    [left, right]
}

/// Draws the panel and the raised tab in a box as large as the strip and the panel together.
pub struct TabsShapeLeaf {
    paint: TabsPaint,
    dirty: bool,
}

impl TabsShapeLeaf {
    pub fn new(paint: TabsPaint) -> Self {
        Self { paint, dirty: true }
    }

    pub fn paint_as(&mut self, paint: TabsPaint) {
        self.dirty |= self.paint != paint;
        self.paint = paint;
    }

    pub fn shown(&self) -> &TabsPaint {
        &self.paint
    }
}

impl Leaf for TabsShapeLeaf {
    fn measure(&mut self, known: SizeHint, available: SizeHint) -> Size {
        let of = |known: Option<f32>, available: Option<f32>| known.or(available).unwrap_or(0.0);
        Size {
            width: of(known.width, available.width),
            height: of(known.height, available.height),
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.dirty = false;
        let Size { width, height } = cx.size();
        if width > 2.0 * LINE && height > self.paint.strip && self.paint.strip > 2.0 * LINE {
            draw(cx, [width, height], &self.paint);
        }
    }

    fn paint_dirty(&self) -> bool {
        self.dirty
    }

    fn name(&self) -> &'static str {
        "TabsShape"
    }
}

fn draw(cx: &mut PaintCx<'_>, [width, height]: P, paint: &TabsPaint) {
    let colors = &paint.colors;
    let here = [0.0, 0.0];
    for touch in paint
        .touched
        .iter()
        .filter(|touch| paint.is_seen(touch.span))
    {
        let shape = closed(&paint.climb(touch.span), here);
        cx.fill_path(shape.clone(), colors.tint);
        if touch.press > 0.0 {
            cx.stroke_path(shape, round_stroke(faded(colors.line, touch.press), LINE));
        }
    }
    let (near, far) = (LINE / 2.0, width - LINE / 2.0);
    let (edge, bottom) = (paint.strip - near, height - near);
    let mut outline = vec![[near, edge]];
    if let Some(span) = paint.raised.filter(|span| paint.is_seen(*span)) {
        outline.extend(paint.climb(span));
    }
    outline.extend([[far, edge], [far, bottom], [near, bottom]]);
    let outline = closed(&outline, here);
    cx.fill_path(outline.clone(), colors.fill);
    cx.stroke_path(outline, round_stroke(colors.line, LINE));
    if let Some(ring) = paint.ring() {
        cx.stroke_path(
            closed(&ring, here),
            round_stroke(colors.focus, paint.ring_width()),
        );
    }
}

#[cfg(test)]
#[path = "tab_shape/tests.rs"]
mod tests;
