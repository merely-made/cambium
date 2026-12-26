//! A panel whose edge climbs around its selected tab, as one line. The labels are the tabs' own.
use crate::button_shape::{closed, faded, named};
use crate::contour::{P, arc, cubic, offset};
use crate::{ColorF, Leaf, PaintCx, Size, SizeHint, round_stroke};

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
    pub colors: TabsColors,
}

/// How wide the outline is, in px.
pub const TAB_LINE: f32 = 1.5;
const LINE: f32 = TAB_LINE;
/// How far inside the outline the middle of the focus ring runs.
const RING: f32 = 3.5;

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

    fn is_seen(&self, span: TabSpan) -> bool {
        span[0] < self.seen[1] - 1.0 && span[1] > self.seen[0] + 1.0
    }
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
            let (middle, shoulder) = ((x0 + x1) / 2.0, top + 0.2 * h);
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
                [near(0.07), shoulder - 0.03 * h],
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
    let ring = |cx: &mut PaintCx<'_>| {
        if let Some(span) = paint.focus.filter(|span| paint.is_seen(*span)) {
            let ring = offset(&paint.climb(span), -RING);
            if ring.len() > 2 {
                cx.stroke_path(closed(&ring, here), round_stroke(colors.focus, 2.0));
            }
        }
    };
    // The ring of another tab is behind the raised one, as that tab is.
    let is_behind = paint.focus != paint.raised;
    if is_behind {
        ring(cx);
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
    if !is_behind {
        ring(cx);
    }
}

#[cfg(test)]
#[path = "tab_shape/tests.rs"]
mod tests;
