//! The drawn edge of a panel with tabs: one leaf for each `TABS_SHAPE_ATTRIBUTE`, behind the strip
//! and the panel. It goes by where the tabs are laid out and by what they are doing. When another
//! tab is selected the raised part slides over to it, and nothing is laid out for that.
use std::collections::HashMap;

use cambium::{
    TAB_WEARS_ATTRIBUTE, TABS_FADE_ATTRIBUTE, TABS_SHAPE_ATTRIBUTE, custom_leaf_key, is_disabled,
};
use layout_dom_api::LayoutDom;
use sprigging::{
    ColorF, LeafRegistry, TabContour, TabSpan, TabTouch, TabsColors, TabsFade, TabsFadeLeaf,
    TabsPaint, TabsShapeLeaf, standing_out,
};

use super::{LEAST_RING_CONTRAST, Mark, Moment, Press, Properties, attribute, blended, is_within};
use crate::{NodeId, OwnedLayout, WindowDom};

/// How far inside its box a tab's outline has its sides, in px.
const INSET: f32 = 2.0;

#[derive(Default)]
pub(super) struct TabShapes {
    shown: HashMap<NodeId, Shown>,
}

struct Shown {
    key: u64,
    fade: Option<u64>,
    slide: Option<Slide>,
    presses: HashMap<NodeId, Press>,
}

/// The raised part on its way to a tab. Its place is one in the strip, however far that is scrolled.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slide {
    to: NodeId,
    /// The tab it has left, until it gets there.
    left: Option<NodeId>,
    from: TabSpan,
    at: TabSpan,
    began: Option<f64>,
}

impl Slide {
    fn resting(to: NodeId, at: TabSpan) -> Self {
        Self {
            to,
            left: None,
            from: at,
            at,
            began: None,
        }
    }

    /// Follows the selection. A turn on the way starts from where it has got to.
    fn follow(&mut self, to: NodeId, place: TabSpan, now: f64, duration: f64) {
        if to != self.to {
            self.left = Some(self.to);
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
            self.left = None;
        }
        // Quick at first and slowing down.
        let part = (1.0 - (1.0 - along).powi(3)) as f32;
        self.at = [0, 1].map(|side| self.from[side] + (place[side] - self.from[side]) * part);
    }

    fn is_moving(&self) -> bool {
        self.began.is_some()
    }

    /// The state whose colour a name still has, if that is not the state of its tab. It goes by
    /// whether the raised part is around the middle of the tab, whose place is one in the strip.
    fn wears(&self, tab: NodeId, place: TabSpan) -> Option<&'static str> {
        let middle = (place[0] + place[1]) / 2.0;
        let is_there = self.at[0] <= middle && middle <= self.at[1];
        match self.is_moving() {
            true if tab == self.to && !is_there => Some("ordinary"),
            true if Some(tab) == self.left && is_there => Some("selected"),
            _ => None,
        }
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

/// The tabs of a panel and where they are, from the panel's own corner.
struct Strip {
    node: NodeId,
    tabs: Vec<Tab>,
    scrolled: f32,
    sides: TabSpan,
    bottom: f32,
    /// How wide the panel is.
    width: f32,
}

impl Strip {
    /// None while the strip has no place, as in a panel that is hidden.
    fn of(dom: &WindowDom<'_>, layout: &OwnedLayout, panel: NodeId) -> Option<Self> {
        let node = dom
            .dom_children(panel)
            .find(|node| has_role(dom, *node, "tablist"))?;
        let (left, top, width, _) = layout.painted_rect(dom, panel)?;
        let (x, y, strip_width, height) = layout.painted_rect(dom, node)?;
        Some(Self {
            node,
            tabs: tabs(dom, layout, node, left),
            scrolled: layout.element_scroll().get(&node).map_or(0.0, |by| by.0),
            sides: [x - left, x - left + strip_width],
            bottom: y - top + height,
            width,
        })
    }

    fn selected(&self, dom: &WindowDom<'_>) -> Option<&Tab> {
        let is_selected = |tab: NodeId| attribute(dom, tab, "aria-selected") == Some("true");
        self.tabs.iter().find(|tab| is_selected(tab.tab))
    }

    fn place(&self, tab: &Tab) -> TabSpan {
        tab.span.map(|x| x + self.scrolled)
    }

    /// Where the raised part has got to by now.
    fn slide(
        &self,
        dom: &WindowDom<'_>,
        before: Option<Slide>,
        read: &Properties<'_>,
        moment: &Moment,
    ) -> Option<Slide> {
        let tab = self.selected(dom)?;
        let place = self.place(tab);
        let mut slide = before.unwrap_or(Slide::resting(tab.around, place));
        slide.follow(tab.around, place, moment.now_ms, read.travel_time(moment));
        Some(slide)
    }

    /// The marks that names don't have yet, or still have.
    fn marks(&self, dom: &WindowDom<'_>, slide: Option<Slide>) -> Vec<Mark> {
        let wanted = self.tabs.iter().map(|tab| {
            let mark = slide.and_then(|slide| slide.wears(tab.around, self.place(tab)));
            (tab.around, TAB_WEARS_ATTRIBUTE, mark)
        });
        wanted
            .filter(|(tab, name, mark)| attribute(dom, *tab, name) != *mark)
            .collect()
    }

    /// How much of a fade each side has. It comes on with the first px that are out of sight.
    fn hidden(&self) -> [f32; 2] {
        let sides = self.tabs.iter().map(|tab| tab.span);
        let [left, right] = sides.fold(self.sides, |[left, right], [near, far]| {
            [left.min(near - INSET), right.max(far + INSET)]
        });
        [self.sides[0] - left, right - self.sides[1]].map(|out| match out > 0.5 {
            true => (out / TabsFade::WIDTH).min(1.0),
            false => 0.0,
        })
    }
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
    /// The marks to put on tabs before a layout, for their names to have the right colour in it.
    pub(super) fn marks(
        &self,
        dom: &WindowDom<'_>,
        layout: &OwnedLayout,
        moment: &Moment,
    ) -> Vec<Mark> {
        let mut marks = Vec::new();
        for (leaf, shown) in &self.shown {
            let live = Some(*leaf).filter(|leaf| dom.is_live(*leaf));
            let Some(panel) = live.and_then(|leaf| dom.parent(leaf)) else {
                continue;
            };
            let read = Properties {
                layout,
                button: panel,
            };
            if let Some(strip) = Strip::of(dom, layout, panel) {
                let slide = strip.slide(dom, shown.slide, &read, moment);
                marks.extend(strip.marks(dom, slide));
            }
        }
        marks
    }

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
            let mut old = before.remove(&leaf);
            let over = dom
                .dom_children(panel)
                .find(|node| attribute(dom, *node, TABS_FADE_ATTRIBUTE).is_some());
            let mut shown = Shown {
                key,
                fade: over.and_then(|over| custom_leaf_key(dom, over)),
                slide: old.as_ref().and_then(|old| old.slide),
                presses: old
                    .as_mut()
                    .map(|old| std::mem::take(&mut old.presses))
                    .unwrap_or_default(),
            };
            if let Some(old) = &old {
                for gone in old
                    .keys()
                    .filter(|key| !shown.keys().any(|kept| kept == *key))
                {
                    leaves.remove(&gone);
                }
            }
            let read = Properties {
                layout,
                button: panel,
            };
            if let Some(strip) = Strip::of(dom, layout, panel) {
                let paint = shown.paint(dom, &read, moment, &strip);
                moving |= !strip.marks(dom, shown.slide).is_empty();
                if let Some(key) = shown.fade {
                    if leaves.get_mut_as::<TabsFadeLeaf>(&key).is_none() {
                        leaves.insert(key, Box::new(TabsFadeLeaf::default()));
                    }
                    let fade = faded_ends(dom, &read, &strip, &paint);
                    if let Some(leaf) = leaves.get_mut_as::<TabsFadeLeaf>(&key) {
                        leaf.paint_as(fade);
                    }
                }
                match leaves.get_mut_as::<TabsShapeLeaf>(&key) {
                    Some(leaf) => leaf.paint_as(paint),
                    None => leaves.insert(key, Box::new(TabsShapeLeaf::new(paint))),
                }
            }
            moving |= shown.is_moving(&read, moment);
            self.shown.insert(leaf, shown);
        }
        for gone in before.into_values() {
            for key in gone.keys() {
                leaves.remove(&key);
            }
        }
        moving
    }
}

/// None while all tabs are in sight, or where nothing behind the strip has a colour of its own.
fn faded_ends(
    dom: &WindowDom<'_>,
    read: &Properties<'_>,
    strip: &Strip,
    paint: &TabsPaint,
) -> Option<TabsFade> {
    let sides = strip.hidden();
    let is_needed = sides.iter().any(|part| *part > 0.0);
    is_needed
        .then(|| read.ground(dom))
        .flatten()
        .map(|ground| TabsFade {
            tabs: paint.clone(),
            ground,
            sides,
        })
}

fn press_time(read: &Properties<'_>, moment: &Moment) -> f64 {
    match moment.reduced_motion {
        true => 0.0,
        false => read.milliseconds("shape-motion"),
    }
}

impl Shown {
    fn keys(&self) -> impl Iterator<Item = u64> {
        [Some(self.key), self.fade].into_iter().flatten()
    }

    fn is_moving(&self, read: &Properties<'_>, moment: &Moment) -> bool {
        let duration = press_time(read, moment);
        let mut presses = self.presses.values();
        self.slide.is_some_and(|slide| slide.is_moving())
            || presses.any(|press| press.is_moving(moment.now_ms, duration))
    }

    fn paint(
        &mut self,
        dom: &WindowDom<'_>,
        read: &Properties<'_>,
        moment: &Moment,
        strip: &Strip,
    ) -> TabsPaint {
        let layout = read.layout;
        let interaction = layout.interaction();
        let tabs = &strip.tabs;
        let selected = strip.selected(dom);
        self.slide = strip.slide(dom, self.slide, read, moment);
        let raised = self.slide.map(|slide| slide.at.map(|x| x - strip.scrolled));

        let duration = press_time(read, moment);
        let mut presses = std::mem::take(&mut self.presses);
        let mut touched = Vec::new();
        for tab in tabs {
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
        TabsPaint {
            contour: read.named("tabs-contour", TabContour::from_name),
            strength: read.number("tabs-strength").unwrap_or(0.55).clamp(0.0, 1.0),
            mirrored: layout.reads_right_to_left(strip.node),
            strip: strip.bottom,
            seen: [
                strip.sides[0].max(sprigging::TAB_LINE / 2.0),
                strip.sides[1].min(strip.width - sprigging::TAB_LINE / 2.0),
            ],
            raised,
            touched,
            focus_width: read
                .text("tabs-focus-width")
                .and_then(|width| width.trim().strip_suffix("px")?.trim().parse().ok())
                .unwrap_or(2.0),
            focus: focused.and_then(|tab| if is_raised { raised } else { Some(tab.span) }),
            colors: TabsColors {
                line,
                fill,
                tint,
                focus: focus_color(dom, read, behind),
            },
        }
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
