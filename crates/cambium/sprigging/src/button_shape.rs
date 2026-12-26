//! The shape behind a button: its focus ring, fill, press and edge. The label is the button's own.
use paint_list_api::items::PathData;

use crate::contour::{Contour, P, Sides, along, end_strokes, offset, sides};
use crate::{ColorF, Leaf, PaintCx, Path, Size, SizeHint, round_stroke};

macro_rules! named {
    ($(#[$note:meta])* $kind:ident { $($(#[$mark:meta])* $step:ident $name:literal,)* }) => {
        $(#[$note])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $kind { $($(#[$mark])* $step,)* }

        impl $kind {
            pub fn from_name(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$step),)* _ => None }
            }
        }
    };
}
pub(crate) use named;

named! { ButtonEdge {
    #[default] None "none",
    Outline "outline",
    Inner "inner",
    Ends "ends",
    Underline "underline",
    Double "double",
    TopAndBottom "top_and_bottom",
} }
named! { ButtonFill { #[default] None "none", Tint "tint", Solid "solid", } }
named! { ButtonPress { #[default] None "none", Contract "contract", Sink "sink", Flood "flood", } }

impl ButtonEdge {
    /// Where the middles of its straight lines lie in a button of this height.
    fn lines(self, h: f32) -> Vec<f32> {
        // Low buttons have their lines nearer the edge, clear of the tails of the letters.
        let low = (1.5 + (h - 24.0) * 0.375).clamp(1.5, 3.0);
        match self {
            Self::Underline => vec![h - low - 1.0],
            Self::Double => vec![h - low - 4.0, h - low],
            Self::TopAndBottom => vec![low, h - low],
            _ => Vec::new(),
        }
    }

    fn has_lines(self) -> bool {
        matches!(self, Self::Underline | Self::Double | Self::TopAndBottom)
    }
}

/// How far a pressed button of this kind of press goes down, in px.
pub const SINK_DEPTH: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonColors {
    /// The edge, and the flood of a button that isn't solid.
    pub accent: ColorF,
    pub fill: ColorF,
    /// What stands on `fill`.
    pub on_fill: ColorF,
    pub tint: ColorF,
    pub disabled: ColorF,
    /// It has to stand out on what the button stands on. See `standing_out`.
    pub focus: ColorF,
}

impl ButtonColors {
    fn faded(&self, alpha: f32) -> Self {
        let of = |color| faded(color, alpha);
        Self {
            accent: of(self.accent),
            fill: of(self.fill),
            on_fill: of(self.on_fill),
            tint: of(self.tint),
            disabled: of(self.disabled),
            focus: of(self.focus),
        }
    }

    /// How strongly `fill` may cover `tint` while the label, in `accent`, keeps its contrast of 4.5.
    fn most_flood(&self) -> f32 {
        let mix = |part: f32| mixed(self.tint, self.fill, part);
        let steps = (0..=30).rev().map(|step| step as f32 * 0.02);
        let mut kept = steps.filter(|part| contrast(self.accent, mix(*part)) >= 4.5);
        kept.next().unwrap_or(0.0)
    }

    /// How much darker a held `fill` gets, as far as the label on it keeps its contrast of 4.5.
    fn most_shade(&self) -> f32 {
        let black = ColorF::new(0.0, 0.0, 0.0, 1.0);
        let shaded = |part: f32| mixed(self.fill, black, part);
        let mut steps = (0..=14).rev().map(|step| step as f32 * 0.02);
        let kept = steps.find(|part| contrast(self.on_fill, shaded(*part)) >= 4.5);
        kept.unwrap_or(0.0)
    }
}

/// `color`, taken towards black or white only as far as it needs to stand out on `ground` by `least`.
pub fn standing_out(color: ColorF, ground: ColorF, least: f32) -> ColorF {
    let [black, white] = [0.0, 1.0].map(|part| ColorF::new(part, part, part, 1.0));
    let end = match contrast(black, ground) > contrast(white, ground) {
        true => black,
        false => white,
    };
    let mut steps = (0..=50).map(|step| mixed(color, end, step as f32 * 0.02));
    steps
        .find(|color| contrast(*color, ground) >= least)
        .unwrap_or(end)
}

/// `part` of the way from one colour to another.
fn mixed(from: ColorF, to: ColorF, part: f32) -> ColorF {
    let of = |from: f32, to: f32| from + (to - from) * part;
    ColorF::new(of(from.r, to.r), of(from.g, to.g), of(from.b, to.b), 1.0)
}

fn contrast(one: ColorF, other: ColorF) -> f32 {
    let light = |color: ColorF| {
        let linear = |part: f32| match part <= 0.04045 {
            true => part / 12.92,
            false => ((part + 0.055) / 1.055).powf(2.4),
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b) + 0.05
    };
    let (one, other) = (light(one), light(other));
    one.max(other) / one.min(other)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ButtonState {
    /// How far the press has come, from 0 to 1.
    pub press: f32,
    /// Whether the press may move the shape, or only shade it.
    pub still: bool,
    pub hovered: bool,
    pub selected: bool,
    pub shows_focus: bool,
    pub disabled: bool,
}

/// What a theme sets for a kind of button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonForm {
    pub contour: Contour,
    pub edge: ButtonEdge,
    pub fill: ButtonFill,
    pub press: ButtonPress,
    /// How pronounced the contour is, from 0 to 1.
    pub strength: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonPaint {
    pub form: ButtonForm,
    /// Another form that it is turning into, and how far it has come, from 0 to 1.
    pub towards: Option<(ButtonForm, f32)>,
    /// How wide the label is, in px. Straight lines go by it.
    pub word: f32,
    /// How wide the focus ring is, in px. More than fits in `ButtonShapeLeaf::MARGIN` isn't drawn.
    pub focus_width: f32,
    pub colors: ButtonColors,
    pub state: ButtonState,
}

impl ButtonPaint {
    /// The form that is the more visible one, which a press goes by.
    fn leading(&self) -> ButtonForm {
        match self.towards {
            Some((form, part)) if part >= 0.5 => form,
            _ => self.form,
        }
    }

    /// How far down the shape is painted. The label goes along.
    pub fn sink(&self) -> f32 {
        match self.leading().press {
            ButtonPress::Sink if !self.state.still => self.state.press * SINK_DEPTH,
            _ => 0.0,
        }
    }
}

/// Draws a button's shape inside a box that is `MARGIN` larger than the button on every side.
pub struct ButtonShapeLeaf {
    paint: ButtonPaint,
    dirty: bool,
}

impl ButtonShapeLeaf {
    /// Room for the focus ring, which lies outside the button.
    pub const MARGIN: f32 = 8.0;

    pub fn new(paint: ButtonPaint) -> Self {
        Self { paint, dirty: true }
    }

    pub fn paint_as(&mut self, paint: ButtonPaint) {
        self.dirty |= self.paint != paint;
        self.paint = paint;
    }

    pub fn shown(&self) -> &ButtonPaint {
        &self.paint
    }
}

impl Leaf for ButtonShapeLeaf {
    fn measure(&mut self, known: SizeHint, available: SizeHint) -> Size {
        let of = |known: Option<f32>, available: Option<f32>| known.or(available).unwrap_or(0.0);
        Size {
            width: of(known.width, available.width),
            height: of(known.height, available.height),
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.dirty = false;
        let size = cx.size();
        let (w, h) = (
            size.width - 2.0 * Self::MARGIN,
            size.height - 2.0 * Self::MARGIN,
        );
        if w > 0.0 && h > 0.0 {
            draw(cx, [Self::MARGIN; 2], [w, h], &self.paint);
        }
    }

    fn paint_dirty(&self) -> bool {
        self.dirty
    }

    fn name(&self) -> &'static str {
        "ButtonShape"
    }
}

fn traced(points: &[P], [x, y]: P) -> Path {
    let mut path = Path::new();
    for (i, p) in points.iter().enumerate() {
        path = match i {
            0 => path.move_to(p[0] + x, p[1] + y),
            _ => path.line_to(p[0] + x, p[1] + y),
        };
    }
    path
}

pub(crate) fn closed(points: &[P], at: P) -> PathData {
    traced(points, at).close().build()
}

fn open(points: &[P], at: P) -> PathData {
    traced(points, at).build()
}

/// Between the contour and the focus ring, in px.
const RING_GAP: f32 = 3.0;
/// A wider ring would leave the margin.
const MOST_RING_WIDTH: f32 = 4.0;

/// The middle of the focus ring, and its width. None without a width.
fn ring(contour: &[P], width: f32) -> Option<(Vec<P>, f32)> {
    let width = width.clamp(0.0, MOST_RING_WIDTH);
    (width > 0.0).then(|| (offset(contour, RING_GAP + width / 2.0), width))
}

/// How far inside the contour an inner line runs, in px.
const INSET: f32 = 2.5;

pub(crate) fn faded(color: ColorF, alpha: f32) -> ColorF {
    ColorF {
        a: color.a * alpha,
        ..color
    }
}

fn draw(cx: &mut PaintCx<'_>, origin: P, [width, h]: P, paint: &ButtonPaint) {
    let (state, colors) = (&paint.state, &paint.colors);
    let press = if state.disabled { 0.0 } else { state.press };
    let squeeze = match paint.leading().press {
        ButtonPress::Contract if !state.still => press * (h * 0.17).min(6.0),
        _ => 0.0,
    };
    let at = [origin[0] + squeeze, origin[1] + paint.sink()];
    let w = width - 2.0 * squeeze;
    let own = |form: &ButtonForm| sides(form.contour, w, h, form.strength);
    let mut outline = own(&paint.form);
    if let Some((form, part)) = &paint.towards {
        outline = outline.towards(&own(form), *part);
    }
    if state.shows_focus
        && let Some((ring, width)) = ring(&outline.all(), paint.focus_width)
    {
        cx.stroke_path(closed(&ring, at), round_stroke(colors.focus, width));
    }
    let long = (paint.word + 6.0 - 2.0 * squeeze).max(0.0);
    let place = Place { at, w, h, long };
    let Some((form, part)) = &paint.towards else {
        draw_form(cx, &place, &outline, &paint.form, paint, 1.0);
        return;
    };
    draw_form(cx, &place, &outline, &paint.form, paint, 1.0 - part);
    draw_form(cx, &place, &outline, form, paint, *part);
    // The strokes at the ends reach along the top and the bottom until they meet.
    let ends = |form: &ButtonForm| form.edge == ButtonEdge::Ends;
    let reach = match (ends(&paint.form), ends(form)) {
        (true, false) => *part,
        (false, true) => 1.0 - part,
        _ => return,
    };
    let line = if state.disabled {
        colors.disabled
    } else {
        colors.accent
    };
    for side in [&outline.top, &outline.bottom] {
        let back: Vec<P> = side.iter().rev().copied().collect();
        for from in [side, &back] {
            let stroke = open(&along(from, reach / 2.0, 14), at);
            cx.stroke_path(stroke, round_stroke(line, 1.6));
        }
    }
}

struct Place {
    at: P,
    w: f32,
    h: f32,
    /// How long straight lines are.
    long: f32,
}

/// Everything but the ring, in one form and `alpha` strong.
fn draw_form(
    cx: &mut PaintCx<'_>,
    &Place { at, w, h, long }: &Place,
    outline: &Sides,
    form: &ButtonForm,
    paint: &ButtonPaint,
    alpha: f32,
) {
    let (state, edge) = (&paint.state, &form.edge);
    let colors = &paint.colors.faded(alpha);
    let press = if state.disabled { 0.0 } else { state.press };
    let shape = closed(&outline.all(), at);
    let solid = form.fill == ButtonFill::Solid;
    let selected = state.selected;
    let shades = press > 0.0 && form.press != ButtonPress::None;
    let strong = !state.disabled && (state.hovered || shades);

    // Straight lines grow thicker under the pointer. A tint comes with a press, or with being
    // selected.
    let bare = edge.has_lines() && form.fill == ButtonFill::None;
    let fill = match form.fill {
        ButtonFill::None if bare => (shades || selected).then_some(colors.tint),
        ButtonFill::Solid if !state.disabled => Some(colors.fill),
        ButtonFill::Solid | ButtonFill::Tint => Some(colors.tint),
        ButtonFill::None => (strong || selected).then_some(colors.tint),
    };
    if let Some(fill) = fill {
        cx.fill_path(shape.clone(), fill);
    }
    if shades {
        let black = ColorF::new(0.0, 0.0, 0.0, 1.0);
        let shade = match form.press {
            _ if solid => Some(faded(black, press * paint.colors.most_shade() * alpha)),
            ButtonPress::Flood => Some(faded(colors.fill, press * paint.colors.most_flood())),
            _ => None,
        };
        if let Some(shade) = shade {
            cx.fill_path(shape.clone(), shade);
        }
    }

    let line = if state.disabled {
        colors.disabled
    } else {
        colors.accent
    };
    let on_fill = if solid && !state.disabled {
        colors.on_fill
    } else {
        line
    };
    // The contour as a whole. A selected button has it over whatever edge it has, but for bare lines.
    let width = match (edge, selected, strong) {
        _ if bare => None,
        (_, true, _) => Some(2.0),
        (ButtonEdge::Outline, _, true) => Some(1.8),
        (ButtonEdge::Outline, ..) => Some(1.2),
        (ButtonEdge::None, _, true) => Some(1.2),
        _ if solid => Some(if strong { 1.8 } else { 1.0 }),
        _ => None,
    };
    if let Some(width) = width {
        cx.stroke_path(shape, round_stroke(line, width));
    }
    match edge {
        ButtonEdge::None | ButtonEdge::Outline => {},
        // The line of a selected one takes its place.
        ButtonEdge::Inner if solid && selected => {},
        edge if edge.has_lines() && selected && !bare => {},
        ButtonEdge::Inner => {
            let alpha = if strong { 0.95 } else { 0.55 };
            let color = faded(on_fill, alpha);
            cx.stroke_path(
                closed(&offset(&outline.all(), -INSET), at),
                round_stroke(color, 1.0),
            );
        },
        ButtonEdge::Ends => {
            let weight = if selected || strong { 1.4 } else { 1.0 };
            for end in end_strokes(form.contour, outline, h, weight) {
                cx.fill_path(closed(&end, at), line);
            }
        },
        ButtonEdge::Underline | ButtonEdge::Double | ButtonEdge::TopAndBottom => {
            let thick = if selected || strong { 2.0 } else { 1.25 };
            for y in edge.lines(h) {
                let (x, y) = (at[0] + (w - long) / 2.0, at[1] + y - thick / 2.0);
                cx.fill_rect(x, y, long, thick, on_fill);
            }
        },
    }
    // An edge hardly shows against a solid fill, so a selected one has another inside it.
    if solid && selected {
        let inner = closed(&offset(&outline.all(), -INSET), at);
        cx.stroke_path(inner, round_stroke(on_fill, 1.8));
    }
}

#[cfg(test)]
#[path = "button_shape/tests.rs"]
mod tests;
