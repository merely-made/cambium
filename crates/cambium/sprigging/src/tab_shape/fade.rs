//! What shows that a strip scrolls: at a side with more tabs, the names fade into the ground.
use paint_list_api::items::{LinearGradientItem, LinearGradientPayload};
use paint_list_api::{
    ClipKind, ClipSpec, CommonPlacement, ExtendMode, GradientStop, LayoutPoint, LayoutRect,
    LayoutSize,
};

use super::{LINE, TabSpan, TabsPaint};
use crate::button_shape::faded;
use crate::contour::offset;
use crate::{ColorF, Leaf, PaintCmd, PaintCx, Path, Size, SizeHint};

#[derive(Clone, Debug, PartialEq)]
pub struct TabsFade {
    /// The raised part and the focus ring in it are left as they are.
    pub tabs: TabsPaint,
    /// What is behind the strip.
    pub ground: ColorF,
    /// How much of the fade there is at the left and at the right, from 0 to 1.
    pub sides: [f32; 2],
}

impl TabsFade {
    /// How wide a fade is, in px.
    pub const WIDTH: f32 = 24.0;
}

/// Lies over the strip. It paints nothing while all tabs can be seen.
#[derive(Default)]
pub struct TabsFadeLeaf {
    fade: Option<TabsFade>,
    dirty: bool,
}

impl TabsFadeLeaf {
    pub fn paint_as(&mut self, fade: Option<TabsFade>) {
        self.dirty |= self.fade != fade;
        self.fade = fade;
    }

    pub fn shown(&self) -> Option<&TabsFade> {
        self.fade.as_ref()
    }
}

impl Leaf for TabsFadeLeaf {
    fn measure(&mut self, known: SizeHint, available: SizeHint) -> Size {
        let of = |known: Option<f32>, available: Option<f32>| known.or(available).unwrap_or(0.0);
        Size {
            width: of(known.width, available.width),
            height: of(known.height, available.height),
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.dirty = false;
        if let Some(fade) = &self.fade {
            draw(cx, fade);
        }
    }

    fn paint_dirty(&self) -> bool {
        self.dirty
    }

    fn name(&self) -> &'static str {
        "TabsFade"
    }
}

fn draw(cx: &mut PaintCx<'_>, fade: &TabsFade) {
    let tabs = &fade.tabs;
    let whole = [
        tabs.raised,
        tabs.focus.filter(|_| tabs.focus != tabs.raised),
    ];
    let whole: Vec<TabSpan> = whole.into_iter().flatten().collect();
    let whole: Vec<_> = whole.iter().filter(|span| tabs.is_seen(**span)).collect();
    for span in &whole {
        push_clip_around(cx, tabs, **span);
    }
    let [left, right] = tabs.seen;
    let width = TabsFade::WIDTH.min((right - left) / 2.0);
    for (from, to, part) in [
        (left, left + width, fade.sides[0]),
        (right, right - width, fade.sides[1]),
    ] {
        if part > 0.0 {
            side(cx, [from, to], tabs.strip - LINE, faded(fade.ground, part));
        }
    }
    for _ in &whole {
        cx.pop_clip();
    }
}

/// Leaves out a tab with its outline: a hole goes around the other way.
fn push_clip_around(cx: &mut PaintCx<'_>, tabs: &TabsPaint, span: TabSpan) {
    const FAR: f32 = 1000.0;
    let (left, right) = (tabs.seen[0] - FAR, tabs.seen[1] + FAR);
    let mut path = Path::new()
        .move_to(left, -FAR)
        .line_to(left, FAR)
        .line_to(right, FAR)
        .line_to(right, -FAR)
        .close();
    for (i, [x, y]) in offset(&tabs.climb(span), LINE).into_iter().enumerate() {
        path = match i {
            0 => path.move_to(x, y),
            _ => path.line_to(x, y),
        };
    }
    cx.emit(PaintCmd::PushClip(ClipSpec {
        kind: ClipKind::Path(path.close().build()),
    }));
}

fn side(cx: &mut PaintCx<'_>, [from, to]: [f32; 2], height: f32, ground: ColorF) {
    // The strip itself goes a little further than its tabs do.
    let from = from + LINE / 2.0 * (from - to).signum();
    let bounds = LayoutRect::new(
        LayoutPoint::new(from.min(to), 0.0),
        LayoutPoint::new(from.max(to), height),
    );
    let at = |x: f32| LayoutPoint::new(x, 0.0);
    // The renderer takes the colours of a gradient as already multiplied by their alpha.
    let stop = |offset, color: ColorF| {
        let of = |part: f32| part * color.a;
        let color = ColorF::new(of(color.r), of(color.g), of(color.b), color.a);
        GradientStop { offset, color }
    };
    cx.emit(PaintCmd::DrawLinearGradient(LinearGradientItem {
        placement: CommonPlacement::new(bounds),
        gradient: LinearGradientPayload {
            start_point: at(from),
            end_point: at(to),
            extend_mode: ExtendMode::Clamp,
            stops: vec![stop(0.0, ground), stop(1.0, faded(ground, 0.0))],
        },
        tile_size: LayoutSize::new((to - from).abs(), height),
        tile_spacing: LayoutSize::new(0.0, 0.0),
    }));
}
