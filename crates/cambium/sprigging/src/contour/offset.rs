//! A line that keeps the same distance from a contour all along.
use super::P;

/// The closed line `distance` outside the contour, or inside it when negative.
///
/// Every point is moved straight out, with a round turn at a corner. Where the contour
/// turns tighter than the distance, points end up nearer or farther, and those are left out.
pub(crate) fn offset(points: &[P], distance: f32) -> Vec<P> {
    let points = &spread(points, 1.5);
    let next = |i: usize| (i + 1) % points.len();
    let area: f32 = (0..points.len())
        .map(|i| cross(points[i], points[next(i)]))
        .sum();
    let out = distance * area.signum();
    let normal = |i: usize| {
        let (p, q) = (points[i], points[next(i)]);
        let length = (q[0] - p[0]).hypot(q[1] - p[1]);
        [(q[1] - p[1]) / length, (p[0] - q[0]) / length]
    };
    let mut moved = Vec::new();
    for i in 0..points.len() {
        let (before, after) = (normal((i + points.len() - 1) % points.len()), normal(i));
        let dot = before[0] * after[0] + before[1] * after[1];
        let turn = cross(before, after).atan2(dot);
        let from = before[1].atan2(before[0]);
        let mut push = |angle: f32, away: f32| {
            let (sin, cos) = angle.sin_cos();
            moved.push([points[i][0] + cos * away, points[i][1] + sin * away]);
        };
        if turn * out.signum() > 0.3 {
            let steps = (turn.abs() / 0.3).ceil() as usize;
            (0..=steps).for_each(|step| push(from + turn * step as f32 / steps as f32, out));
        } else {
            push(from + turn / 2.0, out / (turn / 2.0).cos().max(0.5));
        }
    }
    moved.retain(|p| {
        let away = (0..points.len()).map(|i| apart(*p, points[i], points[next(i)]));
        (away.fold(f32::MAX, f32::min) - distance.abs()).abs() < 0.05
    });
    straightened(&moved)
}

fn cross(p: P, q: P) -> f32 {
    p[0] * q[1] - p[1] * q[0]
}

/// How far a point is from a stretch of line.
fn apart(p: P, a: P, b: P) -> f32 {
    let (along, to) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let length = along[0] * along[0] + along[1] * along[1];
    let part = match length > 0.0 {
        true => ((to[0] * along[0] + to[1] * along[1]) / length).clamp(0.0, 1.0),
        false => 0.0,
    };
    (to[0] - along[0] * part).hypot(to[1] - along[1] * part)
}

/// The same closed line, with points no further apart than `most` and none twice.
pub(crate) fn spread(points: &[P], most: f32) -> Vec<P> {
    let mut all = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        let length = (q[0] - p[0]).hypot(q[1] - p[1]);
        if length < 0.001 {
            continue;
        }
        let steps = (length / most).ceil();
        all.extend((0..steps as usize).map(|step| {
            let part = step as f32 / steps;
            [p[0] + (q[0] - p[0]) * part, p[1] + (q[1] - p[1]) * part]
        }));
    }
    all
}

/// Leaves out the points that lie on the line anyway, or hardly apart from the one before.
fn straightened(points: &[P]) -> Vec<P> {
    let mut kept: Vec<P> = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let next = points[(i + 1) % points.len()];
        if kept.last().is_none_or(|last| {
            let step = (p[0] - last[0]).hypot(p[1] - last[1]);
            step > 0.2 && apart(*p, *last, next) > 0.002
        }) {
            kept.push(*p);
        }
    }
    kept
}
