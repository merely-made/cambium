//! What colour a window is at a point, worked out from its paint list. A picture, a gradient or a
//! filter leaves that open, and so does a window that can be seen through.
use kurbo::{BezPath, Cap, Join, Shape as _, Stroke, StrokeOpts};
use paint_list_api::{
    BorderDetails, BorderItem, BorderRadius, BorderStyle, ClipKind, ColorF, DashPattern, FilterOp,
    LayerSpec, LayoutRect, LayoutSize, LayoutTransform, MixBlendMode, NormalBorder, PaintCmd,
    PathCommand, PathData, PlaneTransform, StrokeCap, StrokeJoin, TransformSpec,
};

mod shadow;
#[cfg(test)]
mod tests;

use shadow::Shadow;

/// A point, across and down.
pub(super) type At = [f32; 2];

const OPAQUE: f32 = 0.999;

enum Area {
    Rect(LayoutRect),
    Round(LayoutRect, BorderRadius),
    Path(BezPath),
}

impl Area {
    fn holds(&self, at: At) -> bool {
        match self {
            Self::Rect(rect) => is_in(rect, at),
            Self::Round(rect, radius) => is_in_round(rect, radius, at),
            Self::Path(path) => path.winding(kurbo::Point::new(at[0].into(), at[1].into())) != 0,
        }
    }

    fn bounds(&self) -> [f32; 4] {
        match self {
            Self::Rect(rect) | Self::Round(rect, _) => {
                [rect.min.x, rect.min.y, rect.max.x, rect.max.y]
            },
            Self::Path(path) => {
                let bounds = path.bounding_box();
                [bounds.x0, bounds.y0, bounds.x1, bounds.y1].map(|side| side as f32)
            },
        }
    }
}

enum Fill {
    /// One colour, or none if the commands don't tell it.
    Plain(Area, Option<ColorF>),
    Border(BorderItem, NormalBorder),
    Shadow(Shadow),
}

#[derive(Clone, Copy)]
enum Tone {
    /// With the opacity multiplied in.
    Known(ColorF),
    Unknown,
}

impl Tone {
    const NOTHING: Self = Self::Known(ColorF::TRANSPARENT);

    fn of(color: ColorF) -> Self {
        Self::Known(faded(ColorF { a: 1.0, ..color }, color.a))
    }

    fn over(self, below: Self) -> Self {
        match (self, below) {
            (Self::Known(above), _) if above.a >= OPAQUE => self,
            (Self::Known(above), _) if above.a <= 0.0 => below,
            (Self::Known(above), Self::Known(below)) => {
                let below = faded(below, 1.0 - above.a);
                Self::Known(ColorF::new(
                    above.r + below.r,
                    above.g + below.g,
                    above.b + below.b,
                    above.a + below.a,
                ))
            },
            _ => Self::Unknown,
        }
    }
}

fn faded(color: ColorF, by: f32) -> ColorF {
    ColorF::new(color.r * by, color.g * by, color.b * by, color.a * by)
}

/// Where a command stands: its transform, the clip and the layer around it.
#[derive(Clone, Copy)]
struct Place {
    transform: usize,
    clip: Option<usize>,
    layer: usize,
}

struct Draw {
    command: usize,
    place: Place,
    /// In the window.
    bounds: [f32; 4],
    fill: Fill,
}

struct Clip {
    around: Option<usize>,
    transform: usize,
    area: Area,
    /// Whether it leaves only what is outside of it.
    is_hole: bool,
}

struct Layer {
    around: usize,
    opacity: f32,
    /// Whether it is laid over what is below without a filter or a mask.
    is_plain: bool,
}

struct Transform {
    out: PlaneTransform,
    back: Option<PlaneTransform>,
}

impl Transform {
    fn of(transform: &LayoutTransform) -> Self {
        let out = PlaneTransform {
            m: transform.to_array(),
        };
        let back = out.plane_inverse();
        Self { out, back }
    }
}

pub(super) struct Canvas {
    clear: ColorF,
    size: [f32; 2],
    transforms: Vec<Transform>,
    clips: Vec<Clip>,
    layers: Vec<Layer>,
    draws: Vec<Draw>,
    places: Vec<Place>,
}

/// The draws that can matter in a part of the window.
pub(super) struct Part(Vec<usize>);

impl Canvas {
    pub(super) fn new(commands: &[PaintCmd], size: [f32; 2], clear: ColorF) -> Self {
        let mut canvas = Self {
            clear,
            size,
            transforms: vec![Transform::of(&LayoutTransform::identity())],
            clips: Vec::new(),
            layers: vec![Layer {
                around: 0,
                opacity: 1.0,
                is_plain: true,
            }],
            draws: Vec::new(),
            places: Vec::with_capacity(commands.len()),
        };
        let mut now = Place {
            transform: 0,
            clip: None,
            layer: 0,
        };
        let mut moved = vec![LayoutTransform::identity()];
        let mut outer: Vec<usize> = Vec::new();
        for (command, painted) in commands.iter().enumerate() {
            canvas.places.push(now);
            match painted {
                PaintCmd::PushTransform(spec) => {
                    let around = *moved.last().expect("the window's own stays");
                    let within = within(spec).then(&around);
                    moved.push(within);
                    outer.push(now.transform);
                    now.transform = canvas.transforms.len();
                    canvas.transforms.push(Transform::of(&within));
                },
                PaintCmd::PopTransform => {
                    if let Some(transform) = outer.pop() {
                        moved.pop();
                        now.transform = transform;
                    }
                },
                PaintCmd::PushClip(spec) => {
                    let area = match &spec.kind {
                        ClipKind::Rect(rect) => Area::Rect(*rect),
                        ClipKind::RoundedRect { rect, radius, .. } => Area::Round(*rect, *radius),
                        ClipKind::Path(path) => Area::Path(closed(path)),
                    };
                    let clip = canvas.clips.len();
                    canvas.clips.push(Clip {
                        around: now.clip,
                        transform: now.transform,
                        area,
                        is_hole: matches!(spec.kind, ClipKind::RoundedRect { clip_out: true, .. }),
                    });
                    now.clip = Some(clip);
                },
                PaintCmd::PopClip => {
                    now.clip = now.clip.and_then(|clip| canvas.clips[clip].around);
                },
                PaintCmd::PushLayer(spec) => {
                    let layer = canvas.layers.len();
                    canvas.layers.push(layer_of(spec, now.layer));
                    now.layer = layer;
                },
                PaintCmd::PopLayer => now.layer = canvas.layers[now.layer].around,
                painted => {
                    for fill in fills(painted) {
                        canvas.add(command, now, fill);
                    }
                },
            }
        }
        canvas
    }

    fn add(&mut self, command: usize, place: Place, fill: Fill) {
        let local = match &fill {
            Fill::Plain(area, _) => area.bounds(),
            Fill::Border(border, _) => Area::Rect(border.placement.bounds).bounds(),
            Fill::Shadow(shadow) => shadow.bounds(),
        };
        let window = [0.0, 0.0, self.size[0], self.size[1]];
        let seen = &self.transforms[place.transform].out;
        if let Some(bounds) = seen.projected_bounds(local, window) {
            self.draws.push(Draw {
                command,
                place,
                bounds,
                fill,
            });
        }
    }

    /// The part of the window with what is drawn between two corners.
    pub(super) fn part(&self, [left, top, right, bottom]: [f32; 4]) -> Part {
        let meets = |draw: &Draw| {
            let [x0, y0, x1, y1] = draw.bounds;
            x0 <= right && x1 >= left && y0 <= bottom && y1 >= top
        };
        let draws = self.draws.iter().enumerate();
        Part(
            draws
                .filter(|(_, draw)| meets(draw))
                .map(|(at, _)| at)
                .collect(),
        )
    }

    /// Where a point of a command is in the window. None if it is clipped away there.
    pub(super) fn shown(&self, command: usize, local: At) -> Option<At> {
        let place = self.places[command];
        let at = self.transforms[place.transform].out.project_point(local)?;
        let inside = |at: f32, size: f32| (0.0..size).contains(&at);
        let is_shown = inside(at[0], self.size[0])
            && inside(at[1], self.size[1])
            && self.is_through(place.clip, at);
        is_shown.then_some(at)
    }

    fn is_through(&self, mut clip: Option<usize>, at: At) -> bool {
        while let Some(index) = clip {
            let around = &self.clips[index];
            let back = self.transforms[around.transform].back.as_ref();
            let local = back.and_then(|back| back.project_point(at));
            if !local.is_some_and(|local| around.area.holds(local) != around.is_hole) {
                return false;
            }
            clip = around.around;
        }
        true
    }

    /// The colour of the window at a point, as painted by what comes before a command.
    pub(super) fn before(&self, part: &Part, command: usize, at: At) -> Option<ColorF> {
        self.settled(self.painted(part, command, at))
    }

    /// The colour behind a command at a point, and with this one over it.
    pub(super) fn with_ink(
        &self,
        part: &Part,
        command: usize,
        at: At,
        ink: ColorF,
    ) -> Option<[ColorF; 2]> {
        let mut held = self.painted(part, command, at);
        self.enter(&mut held, self.places[command].layer);
        let mut inked = held.clone();
        let (_, below) = inked.last_mut().expect("the window stays");
        *below = Tone::of(ink).over(*below);
        Some([self.settled(held)?, self.settled(inked)?])
    }

    /// The layers that are open where a command stands, each with its colour at a point.
    fn painted(&self, part: &Part, command: usize, at: At) -> Vec<(usize, Tone)> {
        let mut held = vec![(0, Tone::of(self.clear))];
        let draws = part.0.iter().map(|draw| &self.draws[*draw]);
        for draw in draws.take_while(|draw| draw.command < command) {
            if let Some(tone) = self.tone(draw, at) {
                self.enter(&mut held, draw.place.layer);
                let (_, below) = held.last_mut().expect("the window stays");
                *below = tone.over(*below);
            }
        }
        held
    }

    /// Whether something that nobody can see through is painted over a point after a command.
    pub(super) fn is_hidden(&self, part: &Part, command: usize, at: At) -> bool {
        let draws = part.0.iter().map(|draw| &self.draws[*draw]);
        let mut later = draws.skip_while(|draw| draw.command < command);
        later.any(|draw| match self.tone(draw, at) {
            Some(Tone::Known(color)) => color.a * self.opacity(draw.place.layer) >= OPAQUE,
            Some(Tone::Unknown) => true,
            None => false,
        })
    }

    fn opacity(&self, mut layer: usize) -> f32 {
        let mut opacity = 1.0;
        while layer != 0 {
            opacity *= self.layers[layer].opacity;
            layer = self.layers[layer].around;
        }
        opacity
    }

    fn tone(&self, draw: &Draw, at: At) -> Option<Tone> {
        let [left, top, right, bottom] = draw.bounds;
        if at[0] < left || at[0] > right || at[1] < top || at[1] > bottom {
            return None;
        }
        let back = self.transforms[draw.place.transform].back.as_ref()?;
        let local = back.project_point(at)?;
        let tone = match &draw.fill {
            Fill::Plain(area, color) => {
                let tone = color.map_or(Tone::Unknown, Tone::of);
                area.holds(local).then_some(tone)
            },
            Fill::Border(border, sides) => border_at(border, sides, local).map(Tone::of),
            Fill::Shadow(shadow) => shadow.at(local).map(Tone::of),
        }?;
        self.is_through(draw.place.clip, at).then_some(tone)
    }

    fn enter(&self, held: &mut Vec<(usize, Tone)>, layer: usize) {
        let mut into = Vec::new();
        let mut around = layer;
        while !held.iter().any(|(layer, _)| *layer == around) {
            into.push(around);
            around = self.layers[around].around;
        }
        while held.last().is_some_and(|(layer, _)| *layer != around) {
            self.leave(held);
        }
        let into = into.into_iter().rev();
        held.extend(into.map(|layer| (layer, Tone::NOTHING)));
    }

    /// Lays the innermost layer over what is below it.
    fn leave(&self, held: &mut Vec<(usize, Tone)>) {
        let Some((layer, tone)) = held.pop() else {
            return;
        };
        let layer = &self.layers[layer];
        let tone = match tone {
            Tone::Known(color) if color.a <= 0.0 => tone,
            Tone::Known(color) if layer.is_plain => Tone::Known(faded(color, layer.opacity)),
            _ => Tone::Unknown,
        };
        if let Some((_, below)) = held.last_mut() {
            *below = tone.over(*below);
        }
    }

    fn settled(&self, mut held: Vec<(usize, Tone)>) -> Option<ColorF> {
        while held.len() > 1 {
            self.leave(&mut held);
        }
        match held.pop()? {
            (_, Tone::Known(color)) if color.a >= OPAQUE => Some(color),
            _ => None,
        }
    }
}

fn within(spec: &TransformSpec) -> LayoutTransform {
    let moved = LayoutTransform::translation(spec.origin.x, spec.origin.y, 0.0);
    spec.transform.then(&moved)
}

fn layer_of(spec: &LayerSpec, around: usize) -> Layer {
    let mut opacity = spec.opacity;
    let mut is_plain = spec.mix_blend_mode == MixBlendMode::Normal && spec.mask.is_none();
    for filter in &spec.filters {
        match filter {
            FilterOp::Opacity(by) => opacity *= by,
            _ => is_plain = false,
        }
    }
    Layer {
        around,
        opacity,
        is_plain,
    }
}

fn fills(painted: &PaintCmd) -> Vec<Fill> {
    let unknown = |bounds: LayoutRect| vec![Fill::Plain(Area::Rect(bounds), None)];
    let stroke = |path: &PathData, width, cap, join, dash: Option<&DashPattern>, color| {
        Fill::Plain(
            Area::Path(stroked(path, width, cap, join, dash)),
            Some(color),
        )
    };
    match painted {
        PaintCmd::DrawRect(rect) => {
            vec![Fill::Plain(
                Area::Rect(rect.placement.bounds),
                Some(rect.color),
            )]
        },
        PaintCmd::DrawLine(line) => {
            vec![Fill::Plain(
                Area::Rect(line.placement.bounds),
                Some(line.color),
            )]
        },
        PaintCmd::DrawStroke(line) => {
            let dash = line.dash.as_ref();
            vec![stroke(
                &line.path, line.width, line.cap, line.join, dash, line.color,
            )]
        },
        PaintCmd::DrawPath(shape) => {
            let filled = shape
                .fill
                .map(|color| Fill::Plain(Area::Path(closed(&shape.path)), Some(color)));
            let edge = shape.stroke.as_ref().map(|edge| {
                let dash = edge.dash.as_ref();
                stroke(
                    &shape.path,
                    edge.width,
                    edge.cap,
                    edge.join,
                    dash,
                    edge.color,
                )
            });
            filled.into_iter().chain(edge).collect()
        },
        PaintCmd::DrawBorder(border) => match &border.details {
            BorderDetails::Normal(sides) => vec![Fill::Border(border.clone(), *sides)],
            BorderDetails::NinePatch(_) => unknown(border.placement.bounds),
        },
        PaintCmd::DrawLinearGradient(item) => unknown(item.placement.bounds),
        PaintCmd::DrawRadialGradient(item) => unknown(item.placement.bounds),
        PaintCmd::DrawConicGradient(item) => unknown(item.placement.bounds),
        PaintCmd::DrawImage(item) => unknown(item.placement.bounds),
        PaintCmd::DrawRepeatingImage(item) => unknown(item.placement.bounds),
        PaintCmd::DrawExternalTexture(item) => unknown(item.placement.bounds),
        PaintCmd::DrawShadow(item) => vec![Fill::Shadow(Shadow::of(item))],
        PaintCmd::DrawBackdropBlur(item) => unknown(item.bounds),
        _ => Vec::new(),
    }
}

/// The colour of a border at a point. None where it is not.
fn border_at(border: &BorderItem, sides: &NormalBorder, at: At) -> Option<ColorF> {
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

fn is_in(rect: &LayoutRect, [x, y]: At) -> bool {
    (rect.min.x..rect.max.x).contains(&x) && (rect.min.y..rect.max.y).contains(&y)
}

fn is_in_round(rect: &LayoutRect, radius: &BorderRadius, at: At) -> bool {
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

fn traced(path: &PathData, closes: bool) -> BezPath {
    let point = |at: paint_list_api::LayoutPoint| kurbo::Point::new(at.x.into(), at.y.into());
    let mut traced = BezPath::new();
    for command in &path.commands {
        let is_started = !traced.elements().is_empty();
        match *command {
            PathCommand::MoveTo(to) => {
                if is_started && closes {
                    traced.close_path();
                }
                traced.move_to(point(to));
            },
            _ if !is_started => {},
            PathCommand::LineTo(to) => traced.line_to(point(to)),
            PathCommand::QuadTo { control, to } => traced.quad_to(point(control), point(to)),
            PathCommand::CurveTo {
                control1,
                control2,
                to,
            } => traced.curve_to(point(control1), point(control2), point(to)),
            PathCommand::Close => traced.close_path(),
        }
    }
    if closes && !traced.elements().is_empty() {
        traced.close_path();
    }
    traced
}

fn closed(path: &PathData) -> BezPath {
    traced(path, true)
}

fn stroked(
    path: &PathData,
    width: f32,
    cap: StrokeCap,
    join: StrokeJoin,
    dash: Option<&DashPattern>,
) -> BezPath {
    let cap = match cap {
        StrokeCap::Butt => Cap::Butt,
        StrokeCap::Round => Cap::Round,
        StrokeCap::Square => Cap::Square,
    };
    let join = match join {
        StrokeJoin::Bevel => Join::Bevel,
        StrokeJoin::Miter => Join::Miter,
        StrokeJoin::Round => Join::Round,
    };
    let mut style = Stroke::new(width.into()).with_caps(cap).with_join(join);
    if let Some(dash) = dash {
        let intervals = dash.intervals.iter().map(|length| f64::from(*length));
        style = style.with_dashes(dash.offset.into(), intervals);
    }
    kurbo::stroke(traced(path, false), &style, &StrokeOpts::default(), 0.05)
}
