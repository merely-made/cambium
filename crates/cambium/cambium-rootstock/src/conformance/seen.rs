//! How much words and controls stand out from what is painted behind them.
use std::collections::{HashMap, HashSet};

use accesskit::{Node, Role};
use genet_livery::{BoxOrigin, PositioningScheme};
use layout_dom_api::LayoutDom as _;
use paint_list_api::{ColorF, PaintCmd, TextRunItem};
use uxtree::conformance::{Contrast, Seen};
use uxtree::envelope::TreeAddress;

use super::Painted;
use super::canvas::At;
use super::window::{Window, is_plain};
use crate::NodeId;
use crate::owned_layout::{Content, custom_leaf_key};

/// WCAG 1.4.3, in px: from 18 pt on, or from 14 pt when bold.
const LARGE: f32 = 24.0;
const LARGE_IN_BOLD: f32 = 18.66;
const BOLD: f32 = 700.0;
/// WCAG 1.4.11.
pub(super) const ENOUGH: f64 = 3.0;
/// Less than this nobody sees.
pub(super) const SEEN: f64 = 1.01;
/// How many letters of a line are looked at.
const LETTERS: usize = 7;

/// The commands that paint an element: from `from` on its own box, and what it holds up to `to`.
#[derive(Clone, Copy)]
pub(super) struct Stretch {
    from: usize,
    pub(super) to: usize,
}

pub(super) type Stretches = HashMap<u64, Stretch>;
/// The command of a line of text, and the element it lies in.
pub(super) type Text = (usize, u64);

/// What was measured, in as many views as it took.
#[derive(Default)]
pub(super) struct Contrasts {
    least: HashMap<(TreeAddress, bool), Contrast>,
    order: Vec<(TreeAddress, bool)>,
    /// The most of each control: its mark may be out of view where only a part of it is seen.
    edges: Vec<(TreeAddress, Contrast)>,
    /// The elements whose words were in view.
    read: HashSet<u64>,
    /// The controls whose edge was found, or was in view as a whole.
    met: HashSet<NodeId>,
    /// Whether some lie over a picture, or something else that the commands don't tell.
    pub(super) in_part: bool,
}

impl Contrasts {
    pub(super) fn look(&mut self, window: &Window<'_>, painted: &Painted) {
        for (command, owner) in &painted.texts {
            let PaintCmd::DrawText(run) = &painted.commands[*command] else {
                continue;
            };
            let Some((node, of)) = words(window, *owner, run) else {
                continue;
            };
            let ratio = match text_ratio(painted, *command, run) {
                Measured::Hidden => continue,
                Measured::Ratio(ratio) => Some(ratio),
                Measured::Unknown => None,
            };
            self.read.insert(*owner);
            let Some(ratio) = ratio else {
                self.in_part = true;
                continue;
            };
            let key = (window.address(node), of == Seen::Mark);
            let here = Contrast { of, ratio };
            let known = self.least.entry(key).or_insert_with(|| {
                self.order.push(key);
                here
            });
            if is_worse(&here, known) {
                *known = here;
            }
        }
        for (node, said) in window.published().filter(|(_, said)| has_an_edge(said)) {
            if self.met.contains(&node) {
                continue;
            }
            let of = Seen::Edge;
            let ratio = match edge_ratio(window, painted, node, said) {
                Measured::Hidden => continue,
                Measured::Ratio(ratio) => ratio,
                Measured::Unknown => {
                    self.in_part = true;
                    self.met.insert(node);
                    continue;
                },
            };
            let address = window.address(node);
            match self.edges.iter_mut().find(|(known, _)| *known == address) {
                Some((_, known)) => known.ratio = known.ratio.max(ratio),
                None => self.edges.push((address, Contrast { of, ratio })),
            }
            if ratio >= ENOUGH || window.is_whole(node) {
                self.met.insert(node);
            }
        }
    }

    /// Whether this has words or an edge that weren't in view yet.
    pub(super) fn lacks(&self, window: &Window<'_>, node: NodeId) -> bool {
        if window.is_text(node) {
            let text = window.dom.text(node).unwrap_or_default();
            let owner = window.dom.parent(node);
            let is_read =
                owner.is_none_or(|owner| self.read.contains(&window.dom.opaque_id(owner)));
            return !text.trim().is_empty() && !is_read;
        }
        window.said(node).is_some_and(has_an_edge) && !self.met.contains(&node)
    }

    pub(super) fn found(self) -> Vec<(TreeAddress, Contrast)> {
        let texts = self.order.iter().map(|key| (key.0, self.least[key]));
        texts.chain(self.edges.iter().copied()).collect()
    }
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
pub(super) fn stretches(commands: &[PaintCmd], marks: &[Content]) -> (Stretches, Vec<Text>) {
    let mut stretches = HashMap::new();
    let mut texts = Vec::new();
    let mut open: Vec<u64> = Vec::new();
    let mut next = 0;
    for (command, item) in commands.iter().enumerate() {
        match item {
            PaintCmd::HitTest(item) => {
                match marks[item.tag as usize] {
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
                texts.extend(open.last().map(|owner| (command, *owner)));
            },
            _ => {},
        }
    }
    (stretches, texts)
}

pub(super) fn texts(window: &Window<'_>, owner: NodeId) -> impl Iterator<Item = NodeId> {
    let children = window.dom.dom_children(owner);
    children.filter(|node| window.is_text(*node))
}

/// Whether the words of an element are none, but an arrow or a tick.
pub(super) fn is_sign(window: &Window<'_>, owner: NodeId) -> bool {
    let words = texts(window, owner).filter_map(|text| window.dom.text(text));
    let words = words.collect::<Vec<_>>().join(" ");
    !words.trim().is_empty() && !words.contains(char::is_alphanumeric)
}

/// What says the words of a line, and how much they have to stand out.
fn words(window: &Window<'_>, owner: u64, run: &TextRunItem) -> Option<(NodeId, Seen)> {
    let owner = NodeId::from_raw(owner);
    let of = if is_sign(window, owner) {
        Seen::Mark
    } else if run.font_size >= LARGE || run.font_size >= LARGE_IN_BOLD && is_bold(window, owner) {
        Seen::LargeText
    } else {
        Seen::Text
    };
    Some((sayer(window, owner)?, of))
}

/// What says the words of an element in the published tree.
pub(super) fn sayer(window: &Window<'_>, owner: NodeId) -> Option<NodeId> {
    let is_said = |node: &NodeId| window.said(*node).is_some_and(|said| !is_plain(said));
    let mut own = texts(window, owner);
    let own = own.find(|text| window.said(*text).is_some());
    own.or_else(|| window.chain(owner).find(is_said))
}

pub(super) fn is_bold(window: &Window<'_>, node: NodeId) -> bool {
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
    let is_field = matches!(
        said.role(),
        ComboBox
            | EditableComboBox
            | MultilineTextInput
            | PasswordInput
            | SearchInput
            | SpinButton
            | TextInput
    );
    is_field || is_known_by_its_mark(said)
}

/// The words of these don't show what they are and how they stand.
fn is_known_by_its_mark(said: &Node) -> bool {
    use Role::*;
    matches!(said.role(), CheckBox | RadioButton | Slider | Switch)
}

/// How much what paints a control changes what was there before, where it does so the most.
fn edge_ratio(window: &Window<'_>, painted: &Painted, node: NodeId, said: &Node) -> Measured {
    let stretch = |node| painted.stretches.get(&window.dom.opaque_id(node)).copied();
    let (Some(own), Some(rect)) = (stretch(node), window.layout.visible_rect(window.dom, node))
    else {
        return Measured::Hidden;
    };
    let mut most = change(painted, own, rect);
    let mut is_told = true;
    let mut parts = vec![node];
    while let Some(part) = parts.pop() {
        parts.extend(window.dom.dom_children(part));
        is_told &= custom_leaf_key(window.dom, part).is_none();
        is_told &= !has_a_positioned_pseudo(window, part);
        // What is positioned gets painted after what it lies in.
        let later = stretch(part).filter(|later| later.from < own.from || later.to > own.to);
        let rect = window.layout.visible_rect(window.dom, part);
        if let Some((later, rect)) = later.zip(rect) {
            most = most
                .into_iter()
                .chain(change(painted, later, rect))
                .reduce(f64::max);
        }
    }
    let Some(most) = most.filter(|most| *most >= ENOUGH || is_told) else {
        return Measured::Unknown;
    };
    if most > SEEN {
        return Measured::Ratio(most);
    }
    let is_on_it = |command: &usize| (own.from..own.to).contains(command);
    let has_words = painted.texts.iter().any(|(command, _)| is_on_it(command));
    if has_words && !is_known_by_its_mark(said) {
        return Measured::Hidden;
    }
    // One of several controls that share what is painted, as the two of a corner to resize do.
    let around = window.dom.parent(node);
    match around.filter(|around| window.is_as_large_as(*around, node)) {
        Some(around) => edge_ratio(window, painted, around, said),
        None => Measured::Ratio(most),
    }
}

/// Whether a `::before` or an `::after` is positioned. The commands don't tell which are its own.
fn has_a_positioned_pseudo(window: &Window<'_>, node: NodeId) -> bool {
    use PositioningScheme::{Absolute, Fixed};
    let boxes = window.layout.fragments().boxes();
    let mut own = boxes.boxes_for_node(node).iter().map(|id| &boxes[*id]);
    own.any(|one| {
        let is_pseudo = matches!(one.origin, BoxOrigin::Pseudo { .. });
        is_pseudo && matches!(one.positioning, Absolute | Fixed)
    })
}

/// How much some of the commands change a part of the window, where they do so the most.
fn change(painted: &Painted, stretch: Stretch, rect: (f32, f32, f32, f32)) -> Option<f64> {
    let (x, y, width, height) = rect;
    let canvas = &painted.canvas;
    let part = canvas.part([x, y, x + width, y + height]);
    let mut most: Option<f64> = None;
    look_over(rect, |at: At| {
        let before = canvas.before(&part, stretch.from, at);
        let after = canvas.before(&part, stretch.to, at);
        if let Some((before, after)) = before.zip(after) {
            let ratio = ratio(before, after);
            most = Some(most.map_or(ratio, |most| most.max(ratio)));
        }
    });
    most
}

/// Goes over a rectangle in three lines across and three down, at the middle of each pixel.
pub(super) fn look_over((x, y, width, height): (f32, f32, f32, f32), mut look: impl FnMut(At)) {
    let steps = |from: f32, length: f32| {
        let first = from.floor() + 0.5;
        (0..length.ceil() as usize).map(move |step| first + step as f32)
    };
    for share in [0.25, 0.5, 0.75] {
        steps(x, width).for_each(|at| look([at, y + height * share]));
        steps(y, height).for_each(|at| look([x + width * share, at]));
    }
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
