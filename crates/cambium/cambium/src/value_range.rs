//! The values that a slider, a divider or a number field goes through, and how one is said.
use std::cmp::Ordering;

use crate::{Key, KeyEvent, NamedKey};

/// The numbers between two bounds, in steps. A slider needs both bounds. A number field takes an
/// endless one, such as `f64::INFINITY`, as well.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueRange {
    pub min: f64,
    pub max: f64,
    /// How far an arrow key goes.
    pub step: f64,
    /// How far Page Up and Page Down go.
    pub page: f64,
    /// Only whole steps from `min` count, and the bounds themselves.
    pub snaps: bool,
    /// Left goes up and Right goes down.
    pub right_to_left: bool,
}

impl ValueRange {
    pub const fn new(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            step: 1.0,
            page: 10.0,
            snaps: true,
            right_to_left: false,
        }
    }

    pub const fn with_steps(self, step: f64, page: f64) -> Self {
        Self { step, page, ..self }
    }

    /// Whether the bounds are numbers in their order, and the steps lead somewhere.
    pub fn is_valid(&self) -> bool {
        let leads = |step: f64| step.is_finite() && step > 0.0;
        let ends = self.min.is_finite() && self.max.is_finite();
        ends && self.min <= self.max && leads(self.step) && leads(self.page)
    }

    /// The value that comes nearest to a number.
    pub fn fit(&self, number: f64) -> Option<f64> {
        // Bounds that are no numbers are in no order either.
        if self.min.partial_cmp(&self.max).is_none_or(Ordering::is_gt) || !number.is_finite() {
            return None;
        }
        let bounded = number.clamp(self.min, self.max);
        let first = if self.min.is_finite() { self.min } else { 0.0 };
        let steps = ((bounded - first) / self.step).round();
        if !self.snaps || !steps.is_finite() || bounded == self.min || bounded == self.max {
            return Some(bounded).filter(|value| value.is_finite());
        }
        let there = tidy(first + steps * self.step, [first, self.step]);
        Some(there.clamp(self.min, self.max))
    }

    /// How far along a value is, from 0 to 1.
    pub fn fraction(&self, value: f64) -> f64 {
        let span = self.max - self.min;
        if span > 0.0 && span.is_finite() {
            ((value - self.min) / span).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The value at a place along the way.
    pub fn at(&self, fraction: f64) -> Option<f64> {
        self.fit(self.min + (self.max - self.min) * fraction.clamp(0.0, 1.0))
    }

    /// Where a key leads from a value. `None` says that the key does not change values.
    pub fn go(&self, event: &KeyEvent, from: f64) -> Option<f64> {
        let Key::Named(key) = event.key else {
            return None;
        };
        if event.is_shortcut() {
            return None;
        }
        let across = if self.right_to_left { -1.0 } else { 1.0 };
        let by = match key {
            NamedKey::ArrowUp => self.step,
            NamedKey::ArrowDown => -self.step,
            NamedKey::ArrowRight => self.step * across,
            NamedKey::ArrowLeft => -self.step * across,
            NamedKey::PageUp => self.page,
            NamedKey::PageDown => -self.page,
            NamedKey::Home => return self.fit(self.min),
            NamedKey::End => return self.fit(self.max),
            _ => return None,
        };
        self.stepped(from, by)
    }

    /// The value so far from another.
    pub(crate) fn stepped(&self, from: f64, by: f64) -> Option<f64> {
        self.fit(tidy(from + by, [from, by]))
    }
}

/// Takes off what adding fractions leaves behind, as in 0.1 + 0.2.
fn tidy(sum: f64, parts: [f64; 2]) -> f64 {
    let decimals = |part: f64| {
        let part = number(part);
        part.split_once('.').map_or(0, |(_, after)| after.len())
    };
    match decimals(parts[0]).max(decimals(parts[1])) {
        decimals @ 0..=12 => format!("{sum:.decimals$}").parse().unwrap_or(sum),
        _ => sum,
    }
}

/// A number as short as it can be written.
pub(crate) fn number(value: f64) -> String {
    // Adding nothing turns -0 into 0.
    (value + 0.0).to_string()
}

/// How a value is said.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ValueText {
    #[default]
    Number,
    /// How far along it is between the bounds.
    Percent,
    /// The number and what comes after it, such as " px".
    Unit(String),
    /// The name of the last of these that the value has reached.
    Names(Vec<(f64, String)>),
}

impl ValueText {
    pub fn say(&self, range: &ValueRange, value: f64) -> String {
        match self {
            Self::Number => number(value),
            Self::Percent => format!("{:.0}%", range.fraction(value) * 100.0),
            Self::Unit(unit) => number(value) + unit,
            Self::Names(names) => {
                let mut reached = names.iter().rev();
                let name = reached.find(|(from, _)| *from <= value);
                name.map_or_else(|| number(value), |(_, name)| name.clone())
            },
        }
    }
}

#[cfg(test)]
mod tests;
