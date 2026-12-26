//! The outlines of what a command draws.
use kurbo::{BezPath, Cap, Join, Stroke, StrokeOpts};
use paint_list_api::{DashPattern, PathCommand, PathData, StrokeCap, StrokeJoin};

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

pub(super) fn closed(path: &PathData) -> BezPath {
    traced(path, true)
}

pub(super) fn stroked(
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
