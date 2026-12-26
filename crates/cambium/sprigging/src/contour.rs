//! The lines that button shapes follow. Each runs clockwise from the top left as four sides, and
//! its ends keep their form while the middle stretches with the label.

mod offset;
pub(crate) use offset::{offset, spread};

pub(crate) type P = [f32; 2];

/// The names are those a theme publishes in `--tabard-button-*-contour`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Contour {
    Rounded,
    #[default]
    Facets,
    Flare,
    Arch,
    Leaf,
    Rhombus,
    Ticket,
    Ribbon,
    Brace,
}

impl Contour {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "rounded" => Self::Rounded,
            "facets" => Self::Facets,
            "flare" => Self::Flare,
            "arch" => Self::Arch,
            "leaf" => Self::Leaf,
            "rhombus" => Self::Rhombus,
            "ticket" => Self::Ticket,
            "ribbon" => Self::Ribbon,
            "brace" => Self::Brace,
            _ => return None,
        })
    }
}

pub(crate) fn cubic(p: P, a: P, b: P, q: P, steps: usize) -> Vec<P> {
    (0..=steps)
        .map(|step| {
            let t = step as f32 / steps as f32;
            let u = 1.0 - t;
            [0, 1].map(|k| {
                u * u * u * p[k]
                    + 3.0 * u * u * t * a[k]
                    + 3.0 * u * t * t * b[k]
                    + t * t * t * q[k]
            })
        })
        .collect()
}

pub(crate) fn arc(x: f32, y: f32, r: f32, from: f32, to: f32) -> Vec<P> {
    (0..=10)
        .map(|step| {
            let t = (from + (to - from) * step as f32 / 10.0).to_radians();
            [x + r * t.cos(), y + r * t.sin()]
        })
        .collect()
}

/// The upper half of a right side, and then the same upside down.
fn with_mirrored(mut upper: Vec<P>, h: f32) -> Vec<P> {
    let lower: Vec<P> = upper
        .iter()
        .rev()
        .skip(1)
        .map(|[x, y]| [*x, h - y])
        .collect();
    upper.extend(lower);
    upper
}

pub(crate) struct Sides {
    pub(crate) top: Vec<P>,
    right: Vec<P>,
    pub(crate) bottom: Vec<P>,
    left: Vec<P>,
}

impl Sides {
    pub(crate) fn all(&self) -> Vec<P> {
        [&self.top, &self.right, &self.bottom, &self.left]
            .into_iter()
            .flatten()
            .copied()
            .collect()
    }

    /// `part` of the way from this contour to another in the same box.
    pub(crate) fn towards(&self, other: &Self, part: f32) -> Self {
        let side = |from: &[P], to: &[P]| {
            let pairs = along(from, 1.0, 28).into_iter().zip(along(to, 1.0, 28));
            pairs
                .map(|(p, q)| [0, 1].map(|k| p[k] + (q[k] - p[k]) * part))
                .collect()
        };
        Self {
            top: side(&self.top, &other.top),
            right: side(&self.right, &other.right),
            bottom: side(&self.bottom, &other.bottom),
            left: side(&self.left, &other.left),
        }
    }
}

/// It leans to the right. The sharp corners are tight, and the blunt ones rounder.
fn leaning(w: f32, h: f32, a: f32) -> Vec<P> {
    let lean = h * 0.62 * a;
    let length = lean.hypot(h);
    let down = |x: f32, y: f32, by: f32| [x - lean / length * by, y + h / length * by];
    let (tight, round) = ((h * 0.09).min(3.0), h * 0.3);
    let (sharp, blunt) = (w, w - lean);
    [
        cubic(
            [sharp - tight * 1.6, 0.0],
            [sharp - tight * 0.3, 0.0],
            down(sharp, 0.0, tight * 0.3),
            down(sharp, 0.0, tight),
            8,
        ),
        cubic(
            down(blunt, h, -round),
            down(blunt, h, -round * 0.35),
            [blunt - round * 0.35, h],
            [blunt - round, h],
            10,
        ),
    ]
    .concat()
}

/// The contour in a box of `w` by `h`. `a` is how pronounced it is, from 0 to 1.
pub(crate) fn sides(contour: Contour, w: f32, h: f32, a: f32) -> Sides {
    let turned = |side: &[P]| side.iter().map(|[x, y]| [w - x, h - y]).collect::<Vec<_>>();
    let (mut top, mut left) = (None, None);
    let right = match contour {
        Contour::Rounded => {
            let r = (h * 0.5 * a).max(0.01);
            [
                arc(w - r, r, r, -90.0, 0.0),
                arc(w - r, h - r, r, 0.0, 90.0),
            ]
            .concat()
        },
        Contour::Facets => {
            let d = h * 0.5 * a;
            vec![[w - d, 0.0], [w, h / 2.0], [w - d, h]]
        },
        Contour::Flare => {
            let (e, s) = (h * 0.32 * a, h * 0.16 * a);
            top = Some(cubic([0.0, 0.0], [w * 0.3, s], [w * 0.7, s], [w, 0.0], 20));
            cubic([w, 0.0], [w - e, h * 0.3], [w - e, h * 0.7], [w, h], 14)
        },
        Contour::Arch => {
            let d = h * 1.1 * a;
            left = Some(cubic([0.0, h], [d * 0.6, h], [d * 0.3, 0.0], [d, 0.0], 20));
            cubic(
                [w - d, 0.0],
                [w - d * 0.3, 0.0],
                [w - d * 0.6, h],
                [w, h],
                20,
            )
        },
        // An oval with a point at each side.
        Contour::Leaf => {
            let d = (h * (0.35 + 0.95 * a)).min(w / 2.0);
            let lip = h * (0.1 + 0.1 * a);
            let upper = cubic(
                [w - d, 0.0],
                [w - d * 0.45, 0.0],
                [w - d * 0.2, h / 2.0 - lip],
                [w, h / 2.0],
                18,
            );
            with_mirrored(upper, h)
        },
        Contour::Rhombus => leaning(w, h, a),
        Contour::Ticket => {
            let (r, c) = (h * 0.2 * a + 0.01, h * 0.16 * a + 0.01);
            [
                arc(w, 0.0, c, 180.0, 90.0),
                arc(w, h / 2.0, r, 270.0, 90.0),
                arc(w, h, c, 270.0, 180.0),
            ]
            .concat()
        },
        Contour::Ribbon => {
            left = Some(vec![[0.0, h], [0.0, 0.0]]);
            vec![[w, 0.0], [w - h * 0.42 * a, h / 2.0], [w, h]]
        },
        Contour::Brace => {
            let q = h * (0.12 + 0.3 * a);
            let x = w - q * 0.45;
            let mut side = cubic(
                [w - q, 0.0],
                [w - q * 0.5, 0.0],
                [x, h * 0.1],
                [x, h * 0.26],
                14,
            );
            side.extend(cubic(
                [x, h * 0.26],
                [x, h * 0.42],
                [w - q * 0.3, h * 0.47],
                [w, h * 0.5],
                14,
            ));
            with_mirrored(side, h)
        },
    };
    let left = left.unwrap_or_else(|| turned(&right));
    let bottom = match &top {
        Some(top) => turned(top),
        None => vec![right[right.len() - 1], left[0]],
    };
    Sides {
        top: top.unwrap_or_else(|| vec![left[left.len() - 1], right[0]]),
        bottom,
        right,
        left,
    }
}

/// Points at even distances along the first `part` of a line.
pub(crate) fn along(points: &[P], part: f32, steps: usize) -> Vec<P> {
    let length = |pair: &[P]| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
    let total: f32 = points.windows(2).map(length).sum();
    let place = |step: usize| {
        let mut left = total * part * step as f32 / steps as f32;
        for pair in points.windows(2) {
            let here = length(pair);
            if left <= here && here > 0.0 {
                return [0, 1].map(|k| pair[0][k] + (pair[1][k] - pair[0][k]) * left / here);
            }
            left -= here;
        }
        points[points.len() - 1]
    };
    (0..=steps).map(place).collect()
}

/// A stroke whose width follows `width` along the line, as one closed outline.
pub(crate) fn taper(points: &[P], width: impl Fn(f32) -> f32) -> Vec<P> {
    let mut length = vec![0.0];
    for pair in points.windows(2) {
        let step = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
        length.push(length[length.len() - 1] + step);
    }
    let last = points.len() - 1;
    let total = length[last];
    let (mut near, mut far) = (Vec::new(), Vec::new());
    for (i, p) in points.iter().enumerate() {
        let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(last)]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = match dx.hypot(dy) {
            0.0 => 1.0,
            l => l,
        };
        let half = width(length[i] / total) / 2.0;
        near.push([p[0] - dy / l * half, p[1] + dx / l * half]);
        far.push([p[0] + dy / l * half, p[1] - dx / l * half]);
    }
    near.extend(far.into_iter().rev());
    near
}

/// The strokes along both ends, thicker in the middle than at the tips. `weight` scales them.
pub(crate) fn end_strokes(contour: Contour, sides: &Sides, h: f32, weight: f32) -> [Vec<P>; 2] {
    use std::f32::consts::PI;
    let m = h / 34.0 * weight;
    [&sides.left, &sides.right].map(|end| {
        taper(end, |t| match contour {
            Contour::Brace => m * (0.7 + 2.9 * (2.0 * PI * t).sin().abs()),
            // An angle is straight, so its stroke is nearly even and stays clear at the tips.
            Contour::Facets => m * (1.7 + 0.6 * (PI * t).sin()),
            _ => m * (0.6 + 2.2 * (PI * t).sin()),
        })
    })
}
