use std::collections::HashMap;
use std::hash::Hash;
use web_time::{Duration, Instant};

pub fn wheel_axes(dx: f32, dy: f32, shift: bool) -> (f32, f32) {
    if shift && dx == 0.0 {
        (dy, 0.0)
    } else {
        (dx, dy)
    }
}

pub const SCROLLBAR_HOLD: Duration = Duration::from_millis(900);
pub const SCROLLBAR_FADE: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct ScrollbarFade<K: Copy + Eq + Hash> {
    last_activity: HashMap<K, Instant>,
}

impl<K: Copy + Eq + Hash> ScrollbarFade<K> {
    pub fn new() -> Self {
        Self {
            last_activity: HashMap::new(),
        }
    }

    pub fn note(&mut self, target: K, now: Instant) {
        self.last_activity.insert(target, now);
    }

    pub fn alpha(&self, target: K, now: Instant) -> f32 {
        let Some(&at) = self.last_activity.get(&target) else {
            return 0.0;
        };
        let elapsed = now.saturating_duration_since(at);
        if elapsed <= SCROLLBAR_HOLD {
            1.0
        } else {
            let fading = elapsed - SCROLLBAR_HOLD;
            (1.0 - fading.as_secs_f32() / SCROLLBAR_FADE.as_secs_f32()).max(0.0)
        }
    }

    pub fn any_visible(&mut self, now: Instant) -> bool {
        let gone = SCROLLBAR_HOLD + SCROLLBAR_FADE;
        self.last_activity
            .retain(|_, &mut at| now.saturating_duration_since(at) < gone);
        !self.last_activity.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_turns_a_vertical_wheel_sideways() {
        assert_eq!(wheel_axes(0.0, -40.0, true), (-40.0, 0.0));
        assert_eq!(wheel_axes(0.0, -40.0, false), (0.0, -40.0));
        assert_eq!(wheel_axes(12.0, -3.0, true), (12.0, -3.0));
    }

    #[test]
    fn bars_hold_then_fade_then_vanish() {
        let mut fade: ScrollbarFade<u8> = ScrollbarFade::new();
        let t0 = Instant::now();
        fade.note(1, t0);

        assert_eq!(fade.alpha(1, t0), 1.0, "opaque immediately");
        assert_eq!(
            fade.alpha(1, t0 + SCROLLBAR_HOLD),
            1.0,
            "still opaque at the end of the hold"
        );
        let mid = fade.alpha(1, t0 + SCROLLBAR_HOLD + SCROLLBAR_FADE / 2);
        assert!((mid - 0.5).abs() < 0.05, "half-faded mid-fade, got {mid}");
        assert_eq!(
            fade.alpha(
                1,
                t0 + SCROLLBAR_HOLD + SCROLLBAR_FADE + Duration::from_millis(1)
            ),
            0.0,
            "gone after the fade"
        );
        assert_eq!(fade.alpha(2, t0), 0.0);

        assert!(fade.any_visible(t0 + SCROLLBAR_HOLD), "visible during hold");
        assert!(
            !fade.any_visible(t0 + SCROLLBAR_HOLD + SCROLLBAR_FADE + Duration::from_millis(1)),
            "nothing visible after the fade"
        );
        assert!(
            fade.last_activity.is_empty(),
            "fully-faded entries are dropped"
        );
    }
}
