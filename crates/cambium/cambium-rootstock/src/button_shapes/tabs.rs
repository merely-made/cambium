//! The drawn edge of a panel with tabs: one leaf for each `TABS_SHAPE_ATTRIBUTE`, behind the strip
//! and the panel. It goes by where the tabs are laid out and by what they are doing. When another
//! tab is selected the raised part slides over to it, and nothing is laid out for that.
use std::collections::HashMap;

use cambium::{TABS_SHAPE_ATTRIBUTE, custom_leaf_key, is_disabled};
use layout_dom_api::LayoutDom;
use sprigging::{
    ColorF, LeafRegistry, TabContour, TabSpan, TabTouch, TabsColors, TabsPaint, TabsShapeLeaf,
    standing_out,
};

use super::{LEAST_RING_CONTRAST, Moment, Press, Properties, attribute, blended, is_within};
use crate::{NodeId, OwnedLayout, WindowDom};

/// How far inside its box a tab's outline has its sides, in px.
const INSET: f32 = 2.0;

#[derive(Default)]
pub(super) struct TabShapes {
    shown: HashMap<NodeId, Shown>,
}

struct Shown {
    key: u64,
    slide: Option<Slide>,
    presses: HashMap<NodeId, Press>,
}

/// The raised part on its way to a tab. Its place is one in the strip, however far that is scrolled.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slide {
    to: NodeId,
    from: TabSpan,
    at: TabSpan,
    began: Option<f64>,
}

impl Slide {
    fn resting(to: NodeId, at: TabSpan) -> Self {
        Self {
            to,
            from: at,
            at,
            began: None,
        }
    }

    /// Follows the selection. A turn on the way starts from where it has got to.
    fn follow(&mut self, to: NodeId, place: TabSpan, now: f64, duration: f64) {
        if to != self.to {
            self.to = to;
            self.from = self.at;
            self.began = Some(now);
        }
        let along = match self.began {
            Some(began) if duration > 0.0 => ((now - began) / duration).clamp(0.0, 1.0),
            _ => 1.0,
        };
        if along >= 1.0 {
            self.began = None;
        }
        // Quick at first and slowing down.
        let part = (1.0 - (1.0 - along).powi(3)) as f32;
        self.at = [0, 1].map(|side| self.from[side] + (place[side] - self.from[side]) * part);
    }

    fn is_moving(&self) -> bool {
        self.began.is_some()
    }
}

/// A tab of a strip: the box around all of it, and the element in it that is the tab.
struct Tab {
    around: NodeId,
    tab: NodeId,
    span: TabSpan,
}

fn has_role(dom: &WindowDom<'_>, node: NodeId, role: &str) -> bool {
    attribute(dom, node, "role") == Some(role)
}

fn tabs(dom: &WindowDom<'_>, layout: &OwnedLayout, strip: NodeId, left: f32) -> Vec<Tab> {
    let found = dom.dom_children(strip).filter_map(|around| {
        let tab = std::iter::once(around)
            .chain(dom.dom_children(around))
            .find(|node| has_role(dom, *node, "tab"))?;
        let (x, _, width, _) = layout.painted_rect(dom, around)?;
        let span = [x - left + INSET, x - left + width - INSET];
        Some(Tab { around, tab, span })
    });
    found.collect()
}

impl TabShapes {
    pub(super) fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// Brings the leaves up to what their tabs are doing. True while any of them is moving.
    pub(super) fn update(
        &mut self,
        dom: &WindowDom<'_>,
        layout: &OwnedLayout,
        leaves: &mut LeafRegistry<u64>,
        elements: &[NodeId],
        moment: &Moment,
    ) -> bool {
        let mut before = std::mem::take(&mut self.shown);
        let mut moving = false;
        for &leaf in elements {
            if attribute(dom, leaf, TABS_SHAPE_ATTRIBUTE).is_none() {
                continue;
            }
            let Some((key, panel)) = custom_leaf_key(dom, leaf).zip(dom.parent(leaf)) else {
                continue;
            };
            let old = before.remove(&leaf);
            if let Some(old) = old.as_ref().filter(|old| old.key != key) {
                leaves.remove(&old.key);
            }
            let mut shown = Shown {
                key,
                slide: old.as_ref().and_then(|old| old.slide),
                presses: old.map(|old| old.presses).unwrap_or_default(),
            };
            let read = Properties {
                layout,
                button: panel,
            };
            if let Some(paint) = shown.paint(dom, &read, moment) {
                match leaves.get_mut_as::<TabsShapeLeaf>(&key) {
                    Some(leaf) => leaf.paint_as(paint),
                    None => leaves.insert(key, Box::new(TabsShapeLeaf::new(paint))),
                }
            }
            moving |= shown.is_moving(&read, moment);
            self.shown.insert(leaf, shown);
        }
        for gone in before.into_values() {
            leaves.remove(&gone.key);
        }
        moving
    }
}

fn press_time(read: &Properties<'_>, moment: &Moment) -> f64 {
    match moment.reduced_motion {
        true => 0.0,
        false => read.milliseconds("shape-motion"),
    }
}

impl Shown {
    fn is_moving(&self, read: &Properties<'_>, moment: &Moment) -> bool {
        let duration = press_time(read, moment);
        let mut presses = self.presses.values();
        self.slide.is_some_and(|slide| slide.is_moving())
            || presses.any(|press| press.is_moving(moment.now_ms, duration))
    }

    /// None while the strip has no place, as in a panel that is hidden.
    fn paint(
        &mut self,
        dom: &WindowDom<'_>,
        read: &Properties<'_>,
        moment: &Moment,
    ) -> Option<TabsPaint> {
        let (layout, panel) = (read.layout, read.button);
        let interaction = layout.interaction();
        let strip = dom
            .dom_children(panel)
            .find(|node| has_role(dom, *node, "tablist"))?;
        let (left, top, width, _) = layout.painted_rect(dom, panel)?;
        let (strip_x, strip_y, strip_width, strip_height) = layout.painted_rect(dom, strip)?;
        let scrolled = layout.element_scroll().get(&strip).map_or(0.0, |by| by.0);
        let tabs = tabs(dom, layout, strip, left);

        let selected = tabs
            .iter()
            .find(|tab| attribute(dom, tab.tab, "aria-selected") == Some("true"));
        self.slide = selected.map(|tab| {
            let place = tab.span.map(|x| x + scrolled);
            let mut slide = self.slide.unwrap_or(Slide::resting(tab.around, place));
            slide.follow(tab.around, place, moment.now_ms, read.travel_time(moment));
            slide
        });
        let raised = self.slide.map(|slide| slide.at.map(|x| x - scrolled));

        let duration = press_time(read, moment);
        let mut presses = std::mem::take(&mut self.presses);
        let mut touched = Vec::new();
        for tab in &tabs {
            let is_selected = selected.is_some_and(|selected| selected.tab == tab.tab);
            let usable = !is_selected && !is_disabled(dom, tab.tab);
            let hovered = usable && is_within(dom, interaction.hovered, tab.around);
            // The button that closes a tab is beside it, and is not a press on the tab.
            let on_button = dom
                .dom_children(tab.around)
                .filter(|node| has_role(dom, *node, "button"))
                .any(|button| is_within(dom, interaction.pressed, button));
            let held = hovered && !on_button && is_within(dom, interaction.pressed, tab.around);
            let mut press = presses.remove(&tab.around).unwrap_or_default();
            press.follow(held, moment.now_ms, duration);
            let depth = press.depth(moment.now_ms, duration) as f32;
            if press != Press::default() {
                self.presses.insert(tab.around, press);
            }
            if usable && (hovered || depth > 0.0) {
                touched.push(TabTouch {
                    span: tab.span,
                    press: depth,
                });
            }
        }

        let [line, fill, tint] =
            ["line", "fill", "tint"].map(|of| read.color(&format!("tabs-{of}")));
        let focused = tabs
            .iter()
            .filter(|_| interaction.focus_shows)
            .find(|tab| interaction.focused == Some(tab.tab));
        let is_raised = focused
            .is_some_and(|focused| selected.is_some_and(|selected| selected.tab == focused.tab));
        let behind = match focused {
            Some(_) if is_raised => Some(fill),
            Some(tab) if touched.iter().any(|touch| touch.span == tab.span) => Some(tint),
            _ => None,
        };
        Some(TabsPaint {
            contour: read.named("tabs-contour", TabContour::from_name),
            strength: read.number("tabs-strength").unwrap_or(0.55).clamp(0.0, 1.0),
            mirrored: layout.reads_right_to_left(strip),
            strip: strip_y - top + strip_height,
            seen: [
                (strip_x - left).max(sprigging::TAB_LINE / 2.0),
                (strip_x - left + strip_width).min(width - sprigging::TAB_LINE / 2.0),
            ],
            raised,
            touched,
            focus: focused.and_then(|tab| if is_raised { raised } else { Some(tab.span) }),
            colors: TabsColors {
                line,
                fill,
                tint,
                focus: focus_color(dom, read, behind),
            },
        })
    }
}

/// The theme's focus colour, made to stand out on what the tab has behind it.
fn focus_color(dom: &WindowDom<'_>, read: &Properties<'_>, behind: Option<ColorF>) -> ColorF {
    let color = read.color("shape-focus");
    let ground = match (behind, read.ground(dom)) {
        (Some(over), Some(ground)) => Some(blended(over, ground)),
        (Some(over), None) => Some(over).filter(|over| over.a >= 1.0),
        (None, ground) => ground,
    };
    ground.map_or(color, |ground| {
        standing_out(color, ground, LEAST_RING_CONTRAST)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes() -> [NodeId; 2] {
        use layout_dom_api::LayoutDomMut as _;
        let mut dom = genet_scripted_dom::ScriptedDom::new();
        [0, 1].map(|_| dom.create_element(cambium::html_qual("div")))
    }

    #[test]
    fn the_raised_part_slides_and_turns_back_from_where_it_is() {
        let [one, two] = nodes();
        let (here, there) = ([0.0, 50.0], [100.0, 180.0]);
        let mut slide = Slide::resting(one, here);
        slide.follow(one, here, 1000.0, 240.0);
        assert!(!slide.is_moving());
        slide.follow(two, there, 1000.0, 240.0);
        assert_eq!(slide.at, here);
        slide.follow(two, there, 1040.0, 240.0);
        let [left, right] = slide.at;
        assert!(left > 20.0 && left < 80.0 && right - left > 50.0 && right - left < 80.0);
        slide.follow(one, here, 1040.0, 240.0);
        assert_eq!(slide.at, [left, right]);
        slide.follow(one, here, 1280.0, 240.0);
        assert_eq!(slide.at, here);
        assert!(!slide.is_moving());
    }

    #[test]
    fn it_is_there_at_once_without_motion_and_when_only_the_layout_changes() {
        let [one, two] = nodes();
        let mut slide = Slide::resting(one, [0.0, 50.0]);
        slide.follow(one, [10.0, 70.0], 1000.0, 240.0);
        assert_eq!((slide.at, slide.is_moving()), ([10.0, 70.0], false));
        slide.follow(two, [100.0, 180.0], 1000.0, 0.0);
        assert_eq!((slide.at, slide.is_moving()), ([100.0, 180.0], false));
    }
}
