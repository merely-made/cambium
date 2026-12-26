//! The rules that need more than the tree: words as painted, places, contrast and routes.
use std::collections::HashSet;

use super::roles::shows_its_name;
use super::{Check, Contrast, Rule, Seen, StateLook, Target, Unread};

/// WCAG 2.5.8, in px.
const LEAST_TARGET: f64 = 24.0;
/// From here on a difference in lightness is enough without one in shape, by WCAG's G183.
const TOLD_APART: f64 = 3.0;

impl Contrast {
    fn needed(&self) -> f64 {
        match self.of {
            Seen::Text => 4.5,
            Seen::LargeText | Seen::Edge | Seen::Mark | Seen::FocusMark => 3.0,
        }
    }

    fn what(&self) -> &'static str {
        match self.of {
            Seen::Text => "text",
            Seen::LargeText => "large text",
            Seen::Edge => "an edge",
            Seen::Mark => "a mark",
            Seen::FocusMark => "a focus mark",
        }
    }
}

impl Target {
    fn is_small(&self) -> bool {
        self.width < LEAST_TARGET || self.height < LEAST_TARGET
    }

    fn middle(&self) -> (f64, f64) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    /// How far a point is from this.
    fn distance(&self, (x, y): (f64, f64)) -> f64 {
        let across = (self.x - x).max(x - self.x - self.width).max(0.0);
        let down = (self.y - y).max(y - self.y - self.height).max(0.0);
        across.hypot(down)
    }

    /// Whether a circle of 24 px in the middle of this one meets the other, or its circle when that
    /// is small too.
    fn is_crowded_by(&self, other: &Self) -> bool {
        let (x, y) = self.middle();
        let (other_x, other_y) = other.middle();
        let has_circle = other.is_small() && !other.is_cut;
        other.distance((x, y)) < LEAST_TARGET * 0.5
            || has_circle && (x - other_x).hypot(y - other_y) < LEAST_TARGET
    }
}

impl Check<'_> {
    pub(super) fn what_is_measured(&mut self) {
        self.shown_words();
        self.what_is_unrouted();
        self.what_is_covered();
        self.what_is_unmarked();
        self.what_is_faint();
        self.what_looks_alike();
        self.what_is_small();
        self.what_is_cut_off();
        self.what_is_unread();
        match &self.facts.tab_stops {
            Some(stops) => {
                let stops = stops.iter().filter_map(|stop| self.reading.place(*stop));
                let mut stops: Vec<usize> = stops.collect();
                stops.sort_unstable();
                self.the_tab_stops(&stops);
            },
            None => self.unchecked.push(Rule::TabStop),
        }
    }

    fn shown_words(&mut self) {
        let Some(shown) = &self.facts.shown else {
            self.unchecked.push(Rule::LabelInName);
            return;
        };
        for at in 0..self.reading.len() {
            let Some(shown) = shown.get(&self.reading.address(at)) else {
                continue;
            };
            let (name, seen) = (spoken(&self.reading.name(at)), spoken(shown));
            if shows_its_name(self.reading.role(at)) && !name.contains(&seen) && seen != "  " {
                self.find(Rule::LabelInName, at, format!("shows {:?}", shown.trim()));
            }
        }
    }

    fn what_is_unrouted(&mut self) {
        let Some(unrouted) = &self.facts.unrouted else {
            self.unchecked.push(Rule::Route);
            return;
        };
        for (address, action) in unrouted {
            self.find_at(
                Rule::Route,
                *address,
                format!("offers {action:?}, and nothing takes it"),
            );
        }
    }

    fn what_is_covered(&mut self) {
        let Some(covered) = &self.facts.covered else {
            self.unchecked.push(Rule::FocusCovered);
            return;
        };
        for (address, by) in covered {
            self.find_at(Rule::FocusCovered, *address, format!("is hidden by {by}"));
        }
    }

    fn what_is_unmarked(&mut self) {
        let Some(unmarked) = &self.facts.unmarked else {
            self.unchecked.push(Rule::FocusVisible);
            return;
        };
        for address in unmarked {
            self.find_at(
                Rule::FocusVisible,
                *address,
                "looks the same with the focus",
            );
        }
    }

    fn what_is_faint(&mut self) {
        let Some(contrasts) = &self.facts.contrasts else {
            self.unchecked.push(Rule::Contrast);
            return;
        };
        let idle = self.reading.labels_out_of_use();
        for (address, contrast) in contrasts {
            let Some(at) = self.reading.place(*address) else {
                continue;
            };
            let is_idle = self.reading.is_off(at)
                || idle.contains(&at)
                || self
                    .reading
                    .holders(at)
                    .any(|holder| idle.contains(&holder));
            if contrast.ratio < contrast.needed() && !is_idle {
                let (what, needed) = (contrast.what(), contrast.needed());
                let measured = format!("has {what} at {:.2} to 1, under {needed}", contrast.ratio);
                self.find(Rule::Contrast, at, measured);
            }
        }
    }

    fn what_looks_alike(&mut self) {
        let Some(states) = &self.facts.states else {
            self.unchecked.push(Rule::StateVisible);
            return;
        };
        for (address, StateLook { state, ratio }) in states {
            if *ratio < TOLD_APART {
                let measured = format!(
                    "is {state}, and only {ratio:.2} to 1 from one that isn't, under {TOLD_APART}"
                );
                self.find_at(Rule::StateVisible, *address, measured);
            }
        }
    }

    fn what_is_cut_off(&mut self) {
        let Some(cut_off) = &self.facts.cut_off else {
            self.unchecked.push(Rule::Reflow);
            return;
        };
        for (address, sides) in cut_off {
            let lost = lost("its", *sides);
            let measured = format!("has {lost} out of view, wherever it is scrolled to");
            self.find_at(Rule::Reflow, *address, measured);
        }
        for (address, by) in &self.facts.too_wide {
            let measured =
                format!("is {by:.0} px too wide, so the window scrolls sideways as well as down");
            self.find_at(Rule::Reflow, *address, measured);
        }
    }

    fn what_is_unread(&mut self) {
        let Some(unread) = &self.facts.unread else {
            self.unchecked.push(Rule::Words);
            return;
        };
        for (address, unread) in unread {
            let measured = match unread {
                Unread::Cut(sides) => {
                    let lost = lost("its words'", *sides);
                    format!("has {lost} cut off, and nothing says so")
                },
                Unread::Crossed(by) => format!("has the words {by:?} painted across its own"),
            };
            self.find_at(Rule::Words, *address, measured);
        }
    }

    fn what_is_small(&mut self) {
        let Some(targets) = &self.facts.targets else {
            self.unchecked.push(Rule::TargetSize);
            return;
        };
        let mut found = HashSet::new();
        for (address, target) in targets {
            if target.is_exempt || !target.is_small() || found.contains(address) {
                continue;
            }
            let beside = targets
                .iter()
                .filter(|(other, place)| other != address && place.view == target.view);
            let mut crowding = beside.filter(|(_, other)| target.is_crowded_by(other));
            let Some((next, _)) = crowding.next() else {
                continue;
            };
            let next = self.reading.place(*next).map(|at| self.reading.called(at));
            let next = next.unwrap_or_else(|| "something".into());
            let (width, height) = (target.width, target.height);
            let measured = format!("is {width:.0} by {height:.0} px and close to {next}");
            found.insert(*address);
            self.find_at(Rule::TargetSize, *address, measured);
        }
    }
}

/// How much of the sides of something is missing.
fn lost(whose: &str, sides: [f64; 2]) -> String {
    let sides = sides.iter().zip(["width", "height"]);
    let lost = sides.filter(|(lost, _)| **lost > 0.0);
    let lost = lost.map(|(lost, side)| format!("{lost:.0} px of {whose} {side}"));
    lost.collect::<Vec<_>>().join(" and ")
}

/// The words as someone would say them, between spaces.
fn spoken(text: &str) -> String {
    let letters = text
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' });
    let letters: String = letters.flat_map(char::to_lowercase).collect();
    format!(
        " {} ",
        letters.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}
