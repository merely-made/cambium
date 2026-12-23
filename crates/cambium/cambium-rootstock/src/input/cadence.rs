use std::time::Duration;

/// Counts presses that follow each other in one place. In text the second takes a word and the
/// third a paragraph.
#[derive(Clone, Copy, Debug)]
pub struct PressCadence {
    pub interval: Duration,
    /// How far apart two presses may be, in logical pixels.
    pub slop: f32,
    /// How far to count before starting over.
    pub most: u8,
    last: Option<(crate::Instant, (f32, f32), u8)>,
}

impl Default for PressCadence {
    fn default() -> Self {
        Self {
            interval: Duration::from_millis(500),
            slop: 4.0,
            most: 3,
            last: None,
        }
    }
}

impl PressCadence {
    pub fn up_to(most: u8) -> Self {
        Self {
            most,
            ..Self::default()
        }
    }

    pub fn press(&mut self, at: (f32, f32), now: crate::Instant) -> u8 {
        let count = match self.last {
            Some((then, place, count))
                if now.duration_since(then) <= self.interval
                    && (place.0 - at.0).abs() <= self.slop
                    && (place.1 - at.1).abs() <= self.slop
                    && count < self.most =>
            {
                count + 1
            },
            _ => 1,
        };
        self.last = Some((now, at, count));
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_count_up_only_when_close_in_time_and_place() {
        let start = crate::Instant::now();
        let after = |millis| start + Duration::from_millis(millis);
        let mut cadence = PressCadence::default();
        let mut press = |x, millis| cadence.press((x, 0.0), after(millis));
        assert_eq!(press(0.0, 0), 1);
        assert_eq!(press(3.0, 400), 2);
        assert_eq!(press(4.0, 900), 3);
        assert_eq!(press(4.0, 1_000), 1, "it starts over");
        assert_eq!(press(4.0, 1_100), 2);
        assert_eq!(press(40.0, 1_200), 1, "elsewhere");
        assert_eq!(press(40.0, 1_701), 1, "too late");
    }
}
