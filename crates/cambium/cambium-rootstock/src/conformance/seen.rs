//! How much words and controls stand out from what is painted behind them.
use std::collections::HashMap;

use accesskit::{Node, Role};
use layout_dom_api::LayoutDom as _;
use paint_list_api::{ColorF, PaintCmd, TextRunItem};
use uxtree::conformance::{Contrast, Seen};
use uxtree::envelope::TreeAddress;

use super::Painted;
use super::canvas::At;
use super::window::{Window, is_plain};
use crate::NodeId;
use crate::owned_layout::Content;

/// WCAG 1.4.3, in px: from 18 pt on, or from 14 pt when bold.
const LARGE: f32 = 24.0;
const LARGE_IN_BOLD: f32 = 18.66;
const BOLD: f32 = 700.0;
/// How many letters of a line are looked at.
const LETTERS: usize = 7;

/// The commands that paint an element: from `from` on its own box, and what it holds up to `to`.
#[derive(Clone, Copy)]
pub(super) struct Stretch {
    from: usize,
    pub(super) to: usize,
}

pub(super) type Stretches = HashMap<u64, Stretch>;
/// A line of text, its command, and the element it lies in.
type Text<'a> = (usize, &'a TextRunItem, u64);

/// What was measured, and whether that is all there is.
pub(super) fn contrasts(
    window: &Window<'_>,
    painted: &Painted,
    stretches: &Stretches,
    texts: Vec<Text<'_>>,
) -> (Vec<(TreeAddress, Contrast)>, bool) {
    let mut least: HashMap<(TreeAddress, bool), Contrast> = HashMap::new();
    let mut order = Vec::new();
    let mut all = true;
    for (command, run, owner) in texts {
        let Some((node, of)) = words(window, owner, run) else {
            continue;
        };
        let ratio = match text_ratio(painted, command, run) {
            Measured::Ratio(ratio) => ratio,
            Measured::Hidden => continue,
            Measured::Unknown => {
                all = false;
                continue;
            },
        };
        let key = (window.address(node), of == Seen::Mark);
        let here = Contrast { of, ratio };
        let known = least.entry(key).or_insert_with(|| {
            order.push(key);
            here
        });
        if is_worse(&here, known) {
            *known = here;
        }
    }
    let texts = order.iter().map(|key| (key.0, least[key]));
    let mut found: Vec<(TreeAddress, Contrast)> = texts.collect();
    for (node, _) in window.published().filter(|(_, said)| has_an_edge(said)) {
        let stretch = stretches.get(&window.dom.opaque_id(node));
        let Some(stretch) = stretch else { continue };
        match edge_ratio(window, painted, node, *stretch) {
            Measured::Ratio(ratio) => {
                let of = Seen::Edge;
                found.push((window.address(node), Contrast { of, ratio }));
            },
            Measured::Hidden => {},
            Measured::Unknown => all = false,
        }
    }
    (found, all)
}

enum Measured {
    Ratio(f64),
    /// Nothing of it is in view.
    Hidden,
    /// It lies over a picture, or something else that the commands don't tell.
    Unknown,
}

/// Which of two is further from what it needs, given that large text needs less.
fn is_worse(one: &Contrast, other: &Contrast) -> bool {
    let share = |of: &Contrast| match of.of {
        Seen::Text => of.ratio / 1.5,
        _ => of.ratio,
    };
    share(one) < share(other)
}

/// Where each element is painted, and each line of text with the element it lies in.
pub(super) fn stretches(painted: &Painted) -> (Stretches, Vec<Text<'_>>) {
    let mut stretches = HashMap::new();
    let mut texts = Vec::new();
    let mut open: Vec<u64> = Vec::new();
    let mut next = 0;
    for (command, item) in painted.commands.iter().enumerate() {
        match item {
            PaintCmd::HitTest(item) => {
                match painted.marks[item.tag as usize] {
                    Content::Begins(node) => {
                        let stretch = Stretch {
                            from: next,
                            to: command,
                        };
                        stretches.insert(node, stretch);
                        open.push(node);
                    },
                    Content::Ends(node) => {
                        while open.pop().is_some_and(|open| open != node) {}
                        if let Some(stretch) = stretches.get_mut(&node) {
                            stretch.to = command;
                        }
                    },
                }
                next = command + 1;
            },
            PaintCmd::DrawText(run) if !run.glyphs.is_empty() => {
                texts.extend(open.last().map(|owner| (command, run, *owner)));
            },
            _ => {},
        }
    }
    (stretches, texts)
}

/// What says the words of a line, and how much they have to stand out.
fn words(window: &Window<'_>, owner: u64, run: &TextRunItem) -> Option<(NodeId, Seen)> {
    let owner = NodeId::from_raw(owner);
    let children = window.dom.dom_children(owner);
    let texts: Vec<NodeId> = children.filter(|node| window.is_text(*node)).collect();
    let words = texts.iter().filter_map(|text| window.dom.text(*text));
    let words = words.collect::<Vec<_>>().join(" ");
    let is_sign = !words.trim().is_empty() && !words.contains(char::is_alphanumeric);
    let of = if is_sign {
        Seen::Mark
    } else if run.font_size >= LARGE || run.font_size >= LARGE_IN_BOLD && is_bold(window, owner) {
        Seen::LargeText
    } else {
        Seen::Text
    };
    let own = texts.into_iter().find(|text| window.said(*text).is_some());
    let around = || {
        let is_said = |node: &NodeId| window.said(*node).is_some_and(|said| !is_plain(said));
        window.chain(owner).find(is_said)
    };
    Some((own.or_else(around)?, of))
}

fn is_bold(window: &Window<'_>, node: NodeId) -> bool {
    let weight = window.layout.computed_value(node, "font-weight");
    let weight = weight.and_then(|weight| match weight.as_str() {
        "bold" => Some(BOLD),
        weight => weight.parse().ok(),
    });
    weight.is_some_and(|weight| weight >= BOLD)
}

fn text_ratio(painted: &Painted, command: usize, run: &TextRunItem) -> Measured {
    let canvas = &painted.canvas;
    // About the middle of a small letter.
    let within = |at: paint_list_api::LayoutPoint| {
        [at.x + run.font_size * 0.25, at.y - run.font_size * 0.25]
    };
    let step = run.glyphs.len().div_ceil(LETTERS);
    let letters = run
        .glyphs
        .iter()
        .step_by(step)
        .map(|glyph| within(glyph.point));
    let shown: Vec<At> = letters.filter_map(|at| canvas.shown(command, at)).collect();
    let Some(part) = around(&shown) else {
        return Measured::Hidden;
    };
    let part = canvas.part(part);
    let ratio = |at: &At| {
        let [below, ink] = canvas.with_ink(&part, command, *at, run.color)?;
        Some(ratio(below, ink))
    };
    let least = shown.iter().filter_map(ratio).reduce(f64::min);
    least.map_or(Measured::Unknown, Measured::Ratio)
}

fn around(points: &[At]) -> Option<[f32; 4]> {
    let mut points = points.iter();
    let [x, y] = *points.next()?;
    Some(
        points.fold([x, y, x, y], |[left, top, right, bottom], [x, y]| {
            [left.min(*x), top.min(*y), right.max(*x), bottom.max(*y)]
        }),
    )
}

/// Controls that a person finds by their shape and not by their words.
fn has_an_edge(said: &Node) -> bool {
    use Role::*;
    matches!(
        said.role(),
        CheckBox
            | ComboBox
            | EditableComboBox
            | MultilineTextInput
            | PasswordInput
            | RadioButton
            | SearchInput
            | Slider
            | SpinButton
            | Switch
            | TextInput
    )
}

/// How much what paints a control changes what was there before, where it does so the most.
fn edge_ratio(window: &Window<'_>, painted: &Painted, node: NodeId, stretch: Stretch) -> Measured {
    let Some((x, y, width, height)) = window.layout.visible_rect(window.dom, node) else {
        return Measured::Hidden;
    };
    let canvas = &painted.canvas;
    let part = canvas.part([x, y, x + width, y + height]);
    let mut most: Option<f64> = None;
    let mut look = |at: At| {
        let before = canvas.before(&part, stretch.from, at);
        let after = canvas.before(&part, stretch.to, at);
        if let (Some(before), Some(after)) = (before, after) {
            let ratio = ratio(before, after);
            most = Some(most.map_or(ratio, |most| most.max(ratio)));
        }
    };
    // Three lines across and three down, at the middle of each pixel.
    let steps = |from: f32, length: f32| {
        let first = from.floor() + 0.5;
        (0..length.ceil() as usize).map(move |step| first + step as f32)
    };
    for share in [0.25, 0.5, 0.75] {
        steps(x, width).for_each(|at| look([at, y + height * share]));
        steps(y, height).for_each(|at| look([x + width * share, at]));
    }
    most.map_or(Measured::Unknown, Measured::Ratio)
}

/// WCAG's contrast ratio of two colours.
pub(super) fn ratio(one: ColorF, other: ColorF) -> f64 {
    let luminance = |color: ColorF| {
        let linear = |part: f32| {
            let part = f64::from(part.clamp(0.0, 1.0));
            match part <= 0.04045 {
                true => part / 12.92,
                false => ((part + 0.055) / 1.055).powf(2.4),
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}
