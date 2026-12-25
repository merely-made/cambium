use std::f32::consts::{PI, TAU};

use accesskit::{Action, ActionData};

use crate::{
    ColorF, Leaf, LeafAction, LeafButton, LeafEvent, LeafInput, LeafKey, LeafPhase, PaintCx, Path,
    Size, SizeHint, round_stroke,
};

const START: f32 = 135.0 * PI / 180.0;
const SWEEP: f32 = 270.0 * PI / 180.0;
/// This close to the centre, as a share of the radius, the angle says nothing.
const DEAD_CENTRE: f32 = 0.2;

/// What a turn of the dial asks for. The app decides whether it happens.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DialTurn {
    /// The pointer took hold. Nothing is asked for yet.
    Held,
    /// This stop: shown while the drag goes on, asked for when it ends.
    To(usize),
    /// The drag ended where it began.
    Unmoved,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialColors {
    pub track: ColorF,
    pub stop: ColorF,
    pub value: ColorF,
    pub needle: ColorF,
    pub applied: ColorF,
}

impl Default for DialColors {
    fn default() -> Self {
        let color = |r, g, b| ColorF { r, g, b, a: 1.0 };
        Self {
            track: color(0.20, 0.20, 0.24),
            stop: color(0.55, 0.57, 0.62),
            value: color(0.40, 0.60, 0.95),
            needle: color(0.90, 0.90, 0.92),
            applied: color(0.95, 0.72, 0.35),
        }
    }
}

struct Grab {
    angle: Option<f32>,
    place: f32,
    moved: bool,
}

/// A dial that rests only on its stops. The value it is given may lie between them or past an
/// end; the needle then stays on the dial and `text` carries the truth.
pub struct Dial {
    stops: Vec<f64>,
    value: f64,
    applied: Option<f64>,
    text: String,
    preview: Option<usize>,
    grab: Option<Grab>,
    colors: DialColors,
    pub page: usize,
    pub arc_width: f32,
    intrinsic: Size,
    dirty: bool,
}

impl Dial {
    /// `stops` run from low to high.
    pub fn new(stops: Vec<f64>, intrinsic: Size) -> Self {
        assert!(
            stops.len() > 1 && stops.is_sorted_by(|a, b| a < b),
            "a dial needs two or more stops, rising"
        );
        Self {
            value: stops[0],
            stops,
            applied: None,
            text: String::new(),
            preview: None,
            grab: None,
            colors: DialColors::default(),
            page: 3,
            arc_width: 4.0,
            intrinsic,
            dirty: true,
        }
    }

    /// What was asked for, and what took effect where that is known.
    pub fn set_reading(&mut self, value: f64, applied: Option<f64>) {
        if (value, applied) != (self.value, self.applied) {
            self.value = value;
            self.applied = applied;
            self.dirty = true;
        }
    }

    /// What assistive technology reads as the value.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn set_colors(&mut self, colors: DialColors) {
        if colors != self.colors {
            self.colors = colors;
            self.dirty = true;
        }
    }

    pub fn preview(&self) -> Option<usize> {
        self.preview
    }

    /// Where a value sits along the dial, counted in stops.
    fn place(&self, value: f64) -> f32 {
        let above = self.stops.partition_point(|stop| *stop <= value);
        if above == 0 {
            return 0.0;
        }
        let Some(next) = self.stops.get(above) else {
            return self.last() as f32;
        };
        let below = self.stops[above - 1];
        (above - 1) as f32 + ((value - below) / (next - below)) as f32
    }

    fn last(&self) -> usize {
        self.stops.len() - 1
    }

    fn nearest(&self, place: f32) -> usize {
        place.round().clamp(0.0, self.last() as f32) as usize
    }

    fn shown_place(&self) -> f32 {
        self.preview
            .map_or_else(|| self.place(self.value), |stop| stop as f32)
    }

    fn angle(&self, place: f32) -> f32 {
        START + SWEEP * place / self.last() as f32
    }

    fn set_preview(&mut self, preview: Option<usize>) -> bool {
        let changed = preview != self.preview;
        self.preview = preview;
        self.dirty |= changed;
        changed
    }

    fn drag(&mut self, local: (f32, f32), event: &LeafEvent) -> Option<DialTurn> {
        let (dx, dy) = (
            local.0 - event.size.width * 0.5,
            local.1 - event.size.height * 0.5,
        );
        let radius = event.size.width.min(event.size.height) * 0.5;
        let angle = (dx.hypot(dy) > radius * DEAD_CENTRE).then(|| dy.atan2(dx));
        if event.phase == LeafPhase::Begin {
            self.grab = Some(Grab {
                angle,
                place: self.place(self.value),
                moved: false,
            });
            event.request_capture();
            return Some(DialTurn::Held);
        }
        if let LeafPhase::Cancel(_) = event.phase {
            self.grab = None;
            self.set_preview(None);
            return None;
        }
        let last = self.last() as f32;
        let grab = self.grab.as_mut()?;
        if let Some(angle) = angle {
            if let Some(from) = grab.angle {
                let turned = (angle - from + PI).rem_euclid(TAU) - PI;
                grab.place = (grab.place + turned / SWEEP * last).clamp(0.0, last);
                grab.moved |= turned != 0.0;
            }
            grab.angle = Some(angle);
        }
        let (place, moved) = (grab.place, grab.moved);
        let stop = self.nearest(place);
        if event.phase == LeafPhase::Update {
            let from = self.preview;
            let started = moved && (from.is_some() || stop != self.nearest(self.place(self.value)));
            return (started && self.set_preview(Some(stop))).then_some(DialTurn::To(stop));
        }
        self.grab = None;
        // A drag that never reached another stop asks for nothing, even off the ladder.
        let previewed = self.preview.is_some() || stop != self.nearest(self.place(self.value));
        self.set_preview(None);
        Some(if moved && previewed {
            DialTurn::To(stop)
        } else {
            DialTurn::Unmoved
        })
    }

    fn keyed(&self, key: &LeafKey) -> Option<DialTurn> {
        let here = self.nearest(self.place(self.value));
        Some(match key {
            LeafKey::Right | LeafKey::Up => DialTurn::Up,
            LeafKey::Left | LeafKey::Down => DialTurn::Down,
            LeafKey::PageUp => DialTurn::To((here + self.page).min(self.last())),
            LeafKey::PageDown => DialTurn::To(here.saturating_sub(self.page)),
            LeafKey::Home => DialTurn::To(0),
            LeafKey::End => DialTurn::To(self.last()),
            _ => return None,
        })
    }
}

impl Leaf for Dial {
    fn event(&mut self, event: &LeafEvent) -> Option<LeafAction> {
        let turn = match &event.input {
            LeafInput::Pointer {
                local,
                button: LeafButton::Primary,
                ..
            } => self.drag(*local, event)?,
            LeafInput::Key { key, modifiers } => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return None;
                }
                let turn = self.keyed(key)?;
                event.prevent_default();
                (self.grab.is_none()).then_some(turn)?
            },
            LeafInput::Semantic { action, data } => {
                let turn = match (action, data) {
                    (Action::Increment, _) => DialTurn::Up,
                    (Action::Decrement, _) => DialTurn::Down,
                    (Action::SetValue, Some(ActionData::NumericValue(value)))
                        if value.is_finite() =>
                    {
                        DialTurn::To(self.nearest(self.place(*value)))
                    },
                    _ => return None,
                };
                (self.grab.is_none()).then_some(turn)?
            },
            _ => return None,
        };
        Some(LeafAction::new(turn))
    }

    fn accessibility(&self, node: &mut accesskit::Node) {
        let (low, high) = (self.stops[0], self.stops[self.last()]);
        node.set_role(accesskit::Role::Slider);
        let shown = self.preview.map_or(self.value, |stop| self.stops[stop]);
        node.set_numeric_value(shown.clamp(low, high));
        node.set_min_numeric_value(low);
        node.set_max_numeric_value(high);
        if !self.text.is_empty() {
            node.set_value(self.text.as_str());
        }
        node.add_action(Action::SetValue);
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
    }

    fn measure(&mut self, _known: SizeHint, _available: SizeHint) -> Size {
        self.intrinsic
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let size = cx.size();
        let (x, y) = (size.width * 0.5, size.height * 0.5);
        let r = (size.width.min(size.height) * 0.5 - self.arc_width).max(1.0);
        let on = |angle: f32, far: f32| (x + far * r * angle.cos(), y + far * r * angle.sin());
        let arc = |to: f32| Path::new().arc(x, y, r, START, to).build();
        let needle = self.angle(self.shown_place());
        cx.stroke_path(arc(START + SWEEP), round_stroke(self.colors.track, self.arc_width));
        if needle > START {
            cx.stroke_path(arc(needle), round_stroke(self.colors.value, self.arc_width));
        }
        for stop in 0..self.stops.len() {
            let angle = self.angle(stop as f32);
            cx.stroke_path(
                Path::polyline(&[on(angle, 0.78), on(angle, 0.88)]),
                round_stroke(self.colors.stop, 1.0),
            );
        }
        if let Some(applied) = self.applied {
            let (px, py) = on(self.angle(self.place(applied)), 0.68);
            cx.fill_path(
                Path::circle(px, py, self.arc_width * 0.6),
                self.colors.applied,
            );
        }
        cx.stroke_path(
            Path::polyline(&[on(needle, 0.15), on(needle, 0.6)]),
            round_stroke(self.colors.needle, self.arc_width * 0.66),
        );
        self.dirty = false;
    }

    fn paint_dirty(&self) -> bool {
        self.dirty
    }
}
