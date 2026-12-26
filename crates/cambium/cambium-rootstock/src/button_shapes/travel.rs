//! In a group, the look of the primary button goes along with the focus, so that a
//! focused button that Enter presses is always the solid one.
use cambium::{BUTTON_GROUP_ATTRIBUTE, BUTTON_SHAPE_ATTRIBUTE, BUTTON_WEARS_ATTRIBUTE, ButtonKind};
use layout_dom_api::LayoutDom;

use super::{ButtonShapes, Mark, Moment, Properties, attribute};
use crate::{NodeId, OwnedLayout, WindowDom};

/// How far a button has come from the ordinary look to the primary one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Travel {
    from: f64,
    to: f64,
    began: f64,
}

impl Travel {
    fn resting(main: bool) -> Self {
        let to = f64::from(u8::from(main));
        Self {
            from: to,
            to,
            began: 0.0,
        }
    }

    /// A turn on the way starts from where it has got to.
    fn follow(&mut self, main: bool, now: f64, duration: f64) {
        let to = Self::resting(main).to;
        if to != self.to {
            *self = Self {
                from: self.part(now, duration),
                to,
                began: now,
            };
        }
    }

    /// From 0 to 1, quick at first and slowing down.
    pub(super) fn part(&self, now: f64, duration: f64) -> f64 {
        let along = match duration {
            d if d <= 0.0 => 1.0,
            d => ((now - self.began) / d).clamp(0.0, 1.0),
        };
        self.from + (self.to - self.from) * (1.0 - (1.0 - along).powi(3))
    }

    pub(super) fn is_moving(&self, now: f64, duration: f64) -> bool {
        self.from != self.to && now < self.began + duration
    }
}

/// The kind of a button whose look can travel.
fn kind(dom: &WindowDom<'_>, button: NodeId) -> Option<ButtonKind> {
    let mut children = dom.dom_children(button);
    let name = children.find_map(|child| attribute(dom, child, BUTTON_SHAPE_ATTRIBUTE))?;
    [ButtonKind::Ordinary, ButtonKind::Primary]
        .into_iter()
        .find(|kind| kind.name() == name)
}

fn group(dom: &WindowDom<'_>, button: NodeId) -> Option<NodeId> {
    std::iter::successors(dom.parent(button), |node| dom.parent(*node))
        .find(|node| attribute(dom, *node, BUTTON_GROUP_ATTRIBUTE).is_some())
}

/// What a button has on, if that is not the look of its own kind.
fn wears(dom: &WindowDom<'_>, button: NodeId, part: f64) -> Option<&'static str> {
    let shown = match part >= 0.5 {
        true => ButtonKind::Primary,
        false => ButtonKind::Ordinary,
    };
    (kind(dom, button) != Some(shown)).then_some(shown.name())
}

impl Properties<'_> {
    pub(super) fn travel_time(&self, moment: &Moment) -> f64 {
        // A theme with less motion stops the short movements first.
        match moment.reduced_motion || self.milliseconds("shape-motion") <= 0.0 {
            true => 0.0,
            false => self.milliseconds("shape-slow-motion"),
        }
    }

    /// Where a button is on the way by now. None outside a group, and where the look stays put.
    pub(super) fn travel(
        &self,
        dom: &WindowDom<'_>,
        before: Option<Travel>,
        moment: &Moment,
    ) -> Option<Travel> {
        let (kind, group) = kind(dom, self.button).zip(group(dom, self.button))?;
        if self.number("shape-follow-focus") == Some(0.0) {
            return None;
        }
        let is_live = |node: &NodeId| dom.is_live(*node);
        let focused = moment.focused.filter(is_live).filter(|node| {
            self::kind(dom, *node).is_some() && self::group(dom, *node) == Some(group)
        });
        let main = !moment.away
            && match focused {
                Some(focused) => focused == self.button,
                None => kind == ButtonKind::Primary,
            };
        let mut travel = before.unwrap_or(Travel::resting(main));
        travel.follow(main, moment.now_ms, self.travel_time(moment));
        Some(travel)
    }

    /// Whether the label still has the colour of the other look.
    pub(super) fn is_behind(&self, dom: &WindowDom<'_>, part: Option<f64>) -> bool {
        let wanted = part.and_then(|part| wears(dom, self.button, part));
        attribute(dom, self.button, BUTTON_WEARS_ATTRIBUTE) != wanted
    }
}

impl ButtonShapes {
    /// The marks to put on buttons and tabs before a layout, so that it has the right colours for
    /// their labels.
    pub(crate) fn marks(
        &self,
        dom: &WindowDom<'_>,
        layout: &OwnedLayout,
        mut moment: Moment,
    ) -> Vec<Mark> {
        moment.now_ms = self.clock_ms.unwrap_or(moment.now_ms);
        let mut marks = self.tabs.marks(dom, layout, &moment);
        for (leaf, shown) in &self.shown {
            let Some(button) = Some(*leaf)
                .filter(|leaf| dom.is_live(*leaf))
                .and_then(|leaf| dom.parent(leaf))
            else {
                continue;
            };
            let read = Properties { layout, button };
            let travel = read.travel(dom, shown.travel, &moment);
            let part = travel.map(|travel| travel.part(moment.now_ms, read.travel_time(&moment)));
            if read.is_behind(dom, part) {
                let mark = part.and_then(|part| wears(dom, button, part));
                marks.push((button, BUTTON_WEARS_ATTRIBUTE, mark));
            }
        }
        marks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_that_turns_back_starts_from_where_it_is() {
        let mut travel = Travel::resting(false);
        assert!(!travel.is_moving(0.0, 240.0));
        travel.follow(true, 1000.0, 240.0);
        assert_eq!(travel.part(1000.0, 240.0), 0.0);
        let part = travel.part(1040.0, 240.0);
        assert!(part > 0.3 && part < 0.6, "{part}");
        travel.follow(false, 1040.0, 240.0);
        assert!((travel.part(1040.0, 240.0) - part).abs() < 1e-9);
        assert!(travel.part(1100.0, 240.0) < part && travel.is_moving(1100.0, 240.0));
        assert_eq!(travel.part(1280.0, 240.0), 0.0);
        assert!(!travel.is_moving(1280.0, 240.0));
    }

    #[test]
    fn without_motion_it_is_there_at_once() {
        let mut travel = Travel::resting(false);
        travel.follow(true, 1000.0, 0.0);
        assert_eq!(travel.part(1000.0, 0.0), 1.0);
        assert!(!travel.is_moving(1000.0, 0.0));
    }
}
