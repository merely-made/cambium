//! The drawn shapes behind buttons, and in `tabs` those of panels with tabs. For buttons: one leaf for
//! each `BUTTON_SHAPE_ATTRIBUTE`, painted from the button's `--shape-*` properties and from what the
//! button is doing. A press is paint alone. The shape is drawn again and the label is offset, and
//! nothing is laid out.
use std::collections::HashMap;

use cambium::{
    BUTTON_LABEL_ATTRIBUTE, BUTTON_SHAPE_ATTRIBUTE, BUTTON_SHOWS_ATTRIBUTE, custom_leaf_key,
    is_disabled,
};
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use sprigging::{
    ButtonColors, ButtonEdge, ButtonFill, ButtonForm, ButtonPaint, ButtonPress, ButtonShapeLeaf,
    ButtonState, ColorF, Contour, LeafRegistry, standing_out,
};

use crate::meristem_bounds::RootView;
use crate::owned_layout::parse_css_color;
use crate::{Host, NodeId, OwnedLayout, WindowDom};

mod still;
mod tabs;
mod travel;
pub(crate) use still::is_drawn;
use tabs::TabShapes;
use travel::Travel;

/// However short a press is, it shows for this long.
const LEAST_HOLD_MS: f64 = 80.0;

/// What a focus ring needs against its ground. A little over 3, for the rounding to whole colours.
const LEAST_RING_CONTRAST: f32 = 3.05;

#[derive(Default)]
pub(crate) struct ButtonShapes {
    shown: HashMap<NodeId, Shown>,
    tabs: TabShapes,
    /// A test or a capture holds the time still here.
    pub(crate) clock_ms: Option<f64>,
}

/// What the buttons go by, besides the pointer.
#[derive(Clone, Copy)]
pub(crate) struct Moment {
    pub(crate) focused: Option<NodeId>,
    /// The window is not the one in use.
    pub(crate) away: bool,
    pub(crate) reduced_motion: bool,
    pub(crate) now_ms: f64,
}

struct Shown {
    key: u64,
    press: Press,
    travel: Option<Travel>,
}

/// An attribute that the host puts on an element or takes off it.
pub(crate) type Mark = (NodeId, &'static str, Option<&'static str>);

/// A press goes in, stays while it is held, and comes out again. It always gets all the way in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Press {
    began: Option<f64>,
    let_go: Option<f64>,
}

impl Press {
    fn follow(&mut self, held: bool, now: f64, duration: f64) {
        match (held, self.began, self.let_go) {
            (true, None, _) | (true, _, Some(_)) => {
                // A second press takes over from where the first has got to.
                let depth = self.depth(now, duration);
                let part = 1.0 - (1.0 - depth).cbrt();
                self.began = Some(now - part * duration);
                self.let_go = None;
            },
            (false, Some(began), None) => {
                self.let_go = Some(now.max(began + duration.max(LEAST_HOLD_MS)));
            },
            _ => {},
        }
        if self.let_go.is_some_and(|let_go| now >= let_go + duration) {
            *self = Self::default();
        }
    }

    /// From 0 to 1, quick at first and slowing down.
    fn depth(&self, now: f64, duration: f64) -> f64 {
        let eased = |since: f64| match duration {
            d if d <= 0.0 => 1.0,
            d => 1.0 - (1.0 - (since / d).clamp(0.0, 1.0)).powi(3),
        };
        match (self.began, self.let_go) {
            (Some(_), Some(let_go)) if now >= let_go => 1.0 - eased(now - let_go),
            (Some(began), _) => eased(now - began),
            _ => 0.0,
        }
    }

    fn is_moving(&self, now: f64, duration: f64) -> bool {
        self.let_go.is_some() || self.began.is_some_and(|began| now < began + duration)
    }
}

/// `over` as it looks on `under`.
fn blended(over: ColorF, under: ColorF) -> ColorF {
    let of = |over_part: f32, under: f32| under + (over_part - under) * over.a;
    ColorF::new(
        of(over.r, under.r),
        of(over.g, under.g),
        of(over.b, under.b),
        1.0,
    )
}

struct Properties<'a> {
    layout: &'a OwnedLayout,
    button: NodeId,
}

impl Properties<'_> {
    fn text(&self, name: &str) -> Option<String> {
        self.layout.computed_custom_property(self.button, name)
    }

    fn named<T: Default>(&self, name: &str, parse: fn(&str) -> Option<T>) -> T {
        let text = self.text(name);
        text.and_then(|text| parse(text.trim())).unwrap_or_default()
    }

    /// A colour that can't be read, `currentColor` for one, is that of the button's text.
    fn color(&self, name: &str) -> ColorF {
        let read = |text: String| match text.trim() {
            "transparent" => Some(ColorF::TRANSPARENT),
            text => parse_css_color(text),
        };
        let named = self.text(name).and_then(read);
        named
            .or_else(|| parse_css_color(&self.layout.computed_value(self.button, "color")?))
            .unwrap_or(ColorF::new(0.5, 0.5, 0.5, 1.0))
    }

    /// How wide the focus ring is, in px.
    fn focus_width(&self) -> f32 {
        self.text("shape-focus-width")
            .and_then(|width| width.trim().strip_suffix("px")?.trim().parse().ok())
            .unwrap_or(2.0)
    }

    /// The theme's focus colour, made to stand out on what is painted behind the button.
    fn focus(&self, dom: &WindowDom<'_>) -> ColorF {
        let color = self.color("shape-focus");
        let ground = self.ground(dom);
        ground.map_or(color, |ground| {
            standing_out(color, ground, LEAST_RING_CONTRAST)
        })
    }

    /// None if nothing behind the button has a colour that covers what is below it.
    fn ground(&self, dom: &WindowDom<'_>) -> Option<ColorF> {
        let mut over: Vec<ColorF> = Vec::new();
        let mut behind = std::iter::successors(dom.parent(self.button), |node| dom.parent(*node));
        let mut ground = behind.find_map(|node| {
            let color = self.layout.computed_value(node, "background-color")?;
            let color = parse_css_color(&color)?;
            if color.a < 1.0 {
                over.push(color);
            }
            (color.a >= 1.0).then_some(color)
        })?;
        for color in over.into_iter().rev() {
            ground = blended(color, ground);
        }
        Some(ground)
    }

    /// What the theme sets, in the properties that begin with `prefix`.
    fn form(&self, prefix: &str) -> ButtonForm {
        let name = |field: &str| format!("{prefix}-{field}");
        ButtonForm {
            contour: self.named(&name("contour"), Contour::from_name),
            edge: self.named(&name("edge"), ButtonEdge::from_name),
            fill: self.named(&name("fill"), ButtonFill::from_name),
            press: self.named(&name("press"), ButtonPress::from_name),
            strength: self
                .number(&name("strength"))
                .unwrap_or(0.55)
                .clamp(0.0, 1.0),
        }
    }

    fn number(&self, name: &str) -> Option<f32> {
        self.text(name)?.trim().parse().ok()
    }

    fn milliseconds(&self, name: &str) -> f64 {
        let Some(text) = self.text(name) else {
            return 0.0;
        };
        let text = text.trim();
        let (number, unit) = match text.strip_suffix("ms") {
            Some(number) => (number, 1.0),
            None => (text.strip_suffix('s').unwrap_or(text), 1000.0),
        };
        number
            .trim()
            .parse()
            .map_or(0.0, |number: f64| number * unit)
    }
}

fn attribute<'a>(dom: &'a WindowDom<'_>, node: NodeId, name: &str) -> Option<&'a str> {
    dom.attribute(node, &Namespace::default(), &LocalName::from(name))
}

fn is_within(dom: &WindowDom<'_>, node: Option<NodeId>, button: NodeId) -> bool {
    std::iter::successors(node.filter(|node| dom.is_live(*node)), |node| {
        dom.parent(*node)
    })
    .any(|node| node == button)
}

impl ButtonShapes {
    pub(crate) fn is_empty(&self) -> bool {
        self.shown.is_empty() && self.tabs.is_empty()
    }

    /// Brings the leaves up to what their buttons are doing. True while any of them is moving.
    pub(crate) fn update(
        &mut self,
        dom: &WindowDom<'_>,
        layout: &mut OwnedLayout,
        leaves: &mut LeafRegistry<u64>,
        elements: impl Iterator<Item = NodeId>,
        mut moment: Moment,
    ) -> bool {
        let now = self.clock_ms.unwrap_or(moment.now_ms);
        moment.now_ms = now;
        let interaction = layout.interaction();
        let mut before = std::mem::take(&mut self.shown);
        let mut moving = false;
        let mut offsets = HashMap::new();
        let elements: Vec<NodeId> = elements.collect();
        moving |= self.tabs.update(dom, layout, leaves, &elements, &moment);
        for leaf in elements {
            if attribute(dom, leaf, BUTTON_SHAPE_ATTRIBUTE).is_none() {
                continue;
            }
            let Some((key, button)) = custom_leaf_key(dom, leaf).zip(dom.parent(leaf)) else {
                continue;
            };
            let (mut press, travel) =
                before
                    .remove(&leaf)
                    .map_or((Press::default(), None), |shown| {
                        if shown.key != key {
                            leaves.remove(&shown.key);
                        }
                        (shown.press, shown.travel)
                    });
            let read = Properties { layout, button };
            let duration = match moment.reduced_motion {
                true => 0.0,
                false => read.milliseconds("shape-motion"),
            };
            let disabled = is_disabled(dom, button);
            let hovered = is_within(dom, interaction.hovered, button);
            // Letting go anywhere else is not a click, so a button that the pointer has left comes out.
            let held = !disabled && hovered && is_within(dom, interaction.pressed, button);
            press.follow(held, now, duration);
            moving |= press.is_moving(now, duration);
            let shows = attribute(dom, button, BUTTON_SHOWS_ATTRIBUTE).unwrap_or_default();
            let shows = |state| shows.split_ascii_whitespace().any(|shown| shown == state);
            let depth = if shows("press") {
                1.0
            } else {
                press.depth(now, duration) as f32
            };
            let label = dom
                .dom_children(button)
                .find(|child| attribute(dom, *child, BUTTON_LABEL_ATTRIBUTE).is_some());
            let word = label.and_then(|label| layout.start_and_width(label));
            let word = word.map_or(0.0, |(_, width)| width);
            let travel = read.travel(dom, travel, &moment);
            let time = read.travel_time(&moment);
            let part = travel.map(|travel| travel.part(now, time));
            moving |= travel.is_some_and(|travel| travel.is_moving(now, time));
            moving |= read.is_behind(dom, part);
            let (form, towards) = match part {
                None => (read.form("shape"), None),
                Some(part) if part <= 0.0 => (read.form("shape-rest"), None),
                Some(part) if part >= 1.0 => (read.form("shape-main"), None),
                Some(part) => {
                    let main = read.form("shape-main");
                    (read.form("shape-rest"), Some((main, part as f32)))
                },
            };
            let paint = ButtonPaint {
                form,
                towards,
                word,
                focus_width: read.focus_width(),
                colors: ButtonColors {
                    accent: read.color("shape-accent"),
                    fill: read.color("shape-fill-color"),
                    on_fill: read.color("shape-on-fill"),
                    tint: read.color("shape-tint"),
                    disabled: read.color("shape-disabled"),
                    focus: read.focus(dom),
                },
                state: ButtonState {
                    press: depth,
                    // Reduced motion shortens the press to nothing, and no motion stops it.
                    still: read.milliseconds("shape-slow-motion") <= 0.0,
                    hovered: shows("hover") || hovered,
                    selected: ["aria-pressed", "aria-selected"]
                        .iter()
                        .any(|name| matches!(attribute(dom, button, name), Some("true" | "mixed"))),
                    shows_focus: shows("focus")
                        || (interaction.focus_shows && interaction.focused == Some(button)),
                    disabled,
                },
            };
            if paint.sink() != 0.0 {
                offsets.extend(label.map(|label| (dom.opaque_id(label), (0.0, paint.sink()))));
            }
            match leaves.get_mut_as::<ButtonShapeLeaf>(&key) {
                Some(leaf) => leaf.paint_as(paint),
                None => leaves.insert(key, Box::new(ButtonShapeLeaf::new(paint))),
            }
            self.shown.insert(leaf, Shown { key, press, travel });
        }
        for gone in before.into_values() {
            leaves.remove(&gone.key);
        }
        layout.offset_content(offsets);
        moving
    }
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// Buttons move by this time instead of the real one, for a test or a capture of one moment.
    pub fn set_press_clock(&mut self, now_ms: f64) {
        self.s.button_shapes.clock_ms = Some(now_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_goes_in_stays_and_comes_out() {
        let mut press = Press::default();
        press.follow(true, 1000.0, 120.0);
        assert_eq!(press.depth(1000.0, 120.0), 0.0);
        let half = press.depth(1060.0, 120.0);
        assert!(half > 0.5 && half < 1.0, "{half}");
        press.follow(true, 1200.0, 120.0);
        assert_eq!(press.depth(1200.0, 120.0), 1.0);
        assert!(!press.is_moving(1200.0, 120.0));
        press.follow(false, 1300.0, 120.0);
        assert!(press.is_moving(1300.0, 120.0));
        let half = press.depth(1360.0, 120.0);
        assert!(half > 0.0 && half < 0.5, "{half}");
        press.follow(false, 1420.0, 120.0);
        assert_eq!(press, Press::default());
    }

    #[test]
    fn a_tap_still_goes_all_the_way_in() {
        for duration in [120.0, 0.0] {
            let mut press = Press::default();
            press.follow(true, 0.0, duration);
            press.follow(false, 10.0, duration);
            let full = duration.max(LEAST_HOLD_MS);
            assert_eq!(press.depth(full - 0.01, duration).round(), 1.0);
            press.follow(false, full + duration, duration);
            assert_eq!(press, Press::default());
        }
    }

    #[test]
    fn a_press_during_the_way_out_starts_from_there() {
        let mut press = Press::default();
        press.follow(true, 0.0, 120.0);
        press.follow(false, 200.0, 120.0);
        let depth = press.depth(240.0, 120.0);
        press.follow(true, 240.0, 120.0);
        assert!((press.depth(240.0, 120.0) - depth).abs() < 1e-6);
        assert!(press.depth(260.0, 120.0) > depth);
    }
}
