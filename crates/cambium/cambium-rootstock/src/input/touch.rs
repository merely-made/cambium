use cambium::PointerButton;
use cambium::history::{By, Route, Step};

use super::PointerPlace;
use crate::meristem_bounds::RootView;
use crate::owned_layout::touch_action::TouchActionFlags;
use crate::Host;

const TOUCH_SLOP_PX: f32 = 8.0;
const MIN_INERTIA_VELOCITY: f32 = 80.0;
const STOP_INERTIA_VELOCITY: f32 = 20.0;
const INERTIA_DECAY_PER_SEC: f32 = 4.5;
const VELOCITY_WINDOW_MS: f64 = 120.0;

#[derive(Clone, Copy, Debug)]
struct VelocitySample {
    dx: f32,
    dy: f32,
    time_ms: f64,
}

#[derive(Debug)]
enum TouchGesture {
    Idle,
    DirectPointer {
        id: i32,
    },
    Pending {
        id: i32,
        origin: (f32, f32),
        last: (f32, f32),
        last_ms: f64,
        allowed: TouchActionFlags,
    },
    Panning {
        id: i32,
        origin: (f32, f32),
        last: (f32, f32),
        last_ms: f64,
        allowed: TouchActionFlags,
        samples: Vec<VelocitySample>,
    },
}

#[derive(Clone, Copy, Debug)]
struct ScrollInertia {
    point: (f32, f32),
    vx: f32,
    vy: f32,
    last_ms: f64,
    allowed: TouchActionFlags,
}

#[derive(Debug)]
pub(crate) struct TouchState {
    active_pointers: Vec<i32>,
    gesture: TouchGesture,
    inertia: Option<ScrollInertia>,
}

impl Default for TouchState {
    fn default() -> Self {
        Self {
            active_pointers: Vec::new(),
            gesture: TouchGesture::Idle,
            inertia: None,
        }
    }
}

impl TouchState {
    pub(crate) fn clear_inertia(&mut self) {
        self.inertia = None;
    }

    pub(crate) fn has_inertia(&self) -> bool {
        self.inertia.is_some()
    }

    /// A finger that rests does not tap any more. It has opened a menu, say.
    pub(crate) fn call_off_tap(&mut self) {
        if matches!(self.gesture, TouchGesture::Pending { .. }) {
            self.gesture = TouchGesture::Idle;
        }
    }
}

fn compute_release_velocity(samples: &[VelocitySample], now_ms: f64) -> (f32, f32) {
    let cutoff = now_ms - VELOCITY_WINDOW_MS;
    let mut sum_dx = 0.0f32;
    let mut sum_dy = 0.0f32;
    let mut earliest = f64::INFINITY;
    let mut latest = f64::NEG_INFINITY;
    let mut count = 0usize;
    for sample in samples {
        if sample.time_ms >= cutoff {
            sum_dx += sample.dx;
            sum_dy += sample.dy;
            earliest = earliest.min(sample.time_ms);
            latest = latest.max(sample.time_ms);
            count += 1;
        }
    }
    if count == 0 {
        return (0.0, 0.0);
    }
    let dt_ms = (latest - earliest).max(16.0);
    let dt_s = (dt_ms / 1000.0) as f32;
    (sum_dx / dt_s, sum_dy / dt_s)
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn has_touch_inertia(&self) -> bool {
        self.s.touch.has_inertia()
    }

    fn effective_touch_action_at(&self, x: f32, y: f32) -> TouchActionFlags {
        let Some(node) = self.hit_at(x, y) else {
            return TouchActionFlags::AUTO;
        };
        let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_ref()) else {
            return TouchActionFlags::AUTO;
        };
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        layout.effective_touch_action(&view, node)
    }

    fn apply_touch_scroll(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        if dx == 0.0 && dy == 0.0 {
            return false;
        }
        if !self.input_layout_is_displayed() {
            return false;
        }
        let scrolled = if let (Some(runner), Some(layout)) =
            (self.s.runner.as_ref(), self.s.layout.as_mut())
        {
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            let view = crate::WindowDom::new(&dom_ref, runner.mount());
            let in_use = |node| runner.unavailable(node) != Some(cambium::Unavailable::Behind);
            layout.scroll_at_target(&view, (x, y), (dx, dy), in_use)
        } else {
            None
        };
        if let Some(target) = scrolled {
            self.aim_at_scrolled(target);
            self.handled_by(By::Scrolling);
            self.s.scrollbar_fade.note(target, crate::Instant::now());
            if let Some(window) = self.s.window.as_ref() {
                window.request_redraw();
            }
            true
        } else {
            false
        }
    }

    fn push_page(&mut self, (x, y): (f32, f32), (dx, dy): (f32, f32)) {
        self.recorded(Route::Pointer, Step::Drag { moves: 1 }, |host| {
            host.apply_touch_scroll(x, y, dx, dy);
        });
    }

    pub fn touch_start(&mut self, id: i32, x: f32, y: f32, timestamp_ms: f64) {
        self.s.touch.clear_inertia();
        if !self.s.touch.active_pointers.contains(&id) {
            self.s.touch.active_pointers.push(id);
        }
        if self.s.touch.active_pointers.len() > 1 {
            if matches!(self.s.touch.gesture, TouchGesture::DirectPointer { .. }) {
                self.cancel_pointer();
            }
            self.s.touch.gesture = TouchGesture::Idle;
            return;
        }
        self.s.pointer_id = id;
        self.s.cursor = (x, y);
        self.s.pointer = PointerPlace::Inside;
        let allowed = self.effective_touch_action_at(x, y);
        if !allowed.allows_any_pan() {
            self.s.touch.gesture = TouchGesture::DirectPointer { id };
            self.press();
            self.click_only_within(TOUCH_SLOP_PX);
            return;
        }
        self.s.touch.gesture = TouchGesture::Pending {
            id,
            origin: (x, y),
            last: (x, y),
            last_ms: timestamp_ms,
            allowed,
        };
    }

    pub fn touch_move(&mut self, id: i32, x: f32, y: f32, timestamp_ms: f64) {
        self.s.pointer_id = id;
        match &mut self.s.touch.gesture {
            TouchGesture::Idle => {},
            TouchGesture::DirectPointer { id: active } if *active == id => {
                self.pointer_moved(x, y);
            },
            TouchGesture::Pending {
                id: active,
                origin,
                last,
                last_ms,
                allowed,
            } if *active == id => {
                let total_x = x - origin.0;
                let total_y = y - origin.1;
                let (allowed_dx, allowed_dy) = allowed.filter_delta(-total_x, -total_y);
                let moved = allowed_dx.hypot(allowed_dy);
                if moved < TOUCH_SLOP_PX {
                    *last = (x, y);
                    *last_ms = timestamp_ms;
                    return;
                }
                let origin_copy = *origin;
                let allowed_copy = *allowed;
                let delta_x = -(x - origin_copy.0);
                let delta_y = -(y - origin_copy.1);
                let (dx, dy) = allowed_copy.filter_delta(delta_x, delta_y);
                let sample = VelocitySample {
                    dx,
                    dy,
                    time_ms: timestamp_ms,
                };
                self.s.touch.gesture = TouchGesture::Panning {
                    id,
                    origin: origin_copy,
                    last: (x, y),
                    last_ms: timestamp_ms,
                    allowed: allowed_copy,
                    samples: vec![sample],
                };
                self.s.cursor = (x, y);
                self.push_page(origin_copy, (dx, dy));
            },
            TouchGesture::Panning {
                id: active,
                origin,
                last,
                last_ms,
                allowed,
                samples,
            } if *active == id => {
                let raw_dx = -(x - last.0);
                let raw_dy = -(y - last.1);
                let origin_copy = *origin;
                let allowed_copy = *allowed;
                let (dx, dy) = allowed_copy.filter_delta(raw_dx, raw_dy);
                *last = (x, y);
                *last_ms = timestamp_ms;
                samples.push(VelocitySample {
                    dx,
                    dy,
                    time_ms: timestamp_ms,
                });
                let cutoff = timestamp_ms - VELOCITY_WINDOW_MS;
                samples.retain(|s| s.time_ms >= cutoff);
                self.s.cursor = (x, y);
                self.push_page(origin_copy, (dx, dy));
            },
            _ => {},
        }
    }

    pub fn touch_end(&mut self, id: i32, x: f32, y: f32, timestamp_ms: f64) {
        self.s.touch.active_pointers.retain(|&p| p != id);
        self.s.pointer_id = id;
        let gesture = std::mem::replace(&mut self.s.touch.gesture, TouchGesture::Idle);
        match gesture {
            TouchGesture::DirectPointer { id: active } if active == id => {
                self.pointer_moved(x, y);
                self.release_button(PointerButton::Primary);
                self.pointer_left();
            },
            TouchGesture::Pending { id: active, .. } if active == id => {
                self.pointer_moved(x, y);
                self.click();
                self.pointer_left();
            },
            TouchGesture::Panning {
                id: active,
                origin,
                allowed,
                samples,
                ..
            } if active == id => {
                if self.s.preferences.motion == crate::Motion::Full {
                    let (vx, vy) = compute_release_velocity(&samples, timestamp_ms);
                    let (vx, vy) = allowed.filter_delta(vx, vy);
                    if vx.hypot(vy) >= MIN_INERTIA_VELOCITY {
                        self.s.touch.inertia = Some(ScrollInertia {
                            point: origin,
                            vx,
                            vy,
                            last_ms: timestamp_ms,
                            allowed,
                        });
                        if let Some(window) = self.s.window.as_ref() {
                            window.request_redraw();
                        }
                    }
                }
            },
            other => {
                self.s.touch.gesture = other;
            },
        }
    }

    /// A finger is gone without having been lifted. One that was lifted is gone already, and
    /// what it set in motion goes on.
    pub fn touch_cancel(&mut self, id: i32) {
        if !self.s.touch.active_pointers.contains(&id) {
            return;
        }
        self.s.touch.active_pointers.retain(|&p| p != id);
        self.s.touch.clear_inertia();
        let active_matches = match self.s.touch.gesture {
            TouchGesture::DirectPointer { id: active }
            | TouchGesture::Pending { id: active, .. }
            | TouchGesture::Panning { id: active, .. } => active == id,
            TouchGesture::Idle => false,
        };
        if active_matches {
            if matches!(self.s.touch.gesture, TouchGesture::DirectPointer { .. }) {
                self.cancel_pointer();
            }
            self.s.touch.gesture = TouchGesture::Idle;
        }
    }

    pub fn step_touch_inertia(&mut self, now_ms: f64) -> bool {
        let Some(mut inertia) = self.s.touch.inertia else {
            return false;
        };
        let dt_ms = (now_ms - inertia.last_ms).max(0.0);
        if dt_ms <= 0.0 {
            return true;
        }
        let dt = (dt_ms / 1000.0).min(0.05) as f32;
        inertia.last_ms = now_ms;
        let (dx, dy) = inertia.allowed.filter_delta(inertia.vx * dt, inertia.vy * dt);
        let moved = self.apply_touch_scroll(inertia.point.0, inertia.point.1, dx, dy);
        if !moved {
            self.s.touch.inertia = None;
            return false;
        }
        let decay = (-INERTIA_DECAY_PER_SEC * dt).exp();
        inertia.vx *= decay;
        inertia.vy *= decay;
        if inertia.vx.hypot(inertia.vy) < STOP_INERTIA_VELOCITY {
            self.s.touch.inertia = None;
            return false;
        }
        self.s.touch.inertia = Some(inertia);
        true
    }
}
