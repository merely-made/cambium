//! Whether people who can't tell colours apart see which control is in a state. Each is held against
//! one beside it that isn't in that state.
use std::collections::HashMap;

use accesskit::{AriaCurrent, Node, Role, Toggled};
use paint_list_api::{ColorF, PaintCmd};
use uxtree::conformance::StateLook;
use uxtree::envelope::TreeAddress;

use super::Painted;
use super::canvas::At;
use super::seen::{ENOUGH, is_bold, is_sign, look_over, ratio};
use super::window::{ROUNDING, Window, is_plain};
use crate::NodeId;

type Rect = (f32, f32, f32, f32);

/// The most that two colours can differ. A difference that isn't one of colour counts as much.
const APART: f64 = 21.0;

struct Pair {
    state: &'static str,
    held: NodeId,
    beside: NodeId,
}

#[derive(Default)]
pub(super) struct States {
    pairs: Vec<Pair>,
    /// By the place of the pair.
    looks: HashMap<usize, f64>,
    /// Whether some lie over a picture, or something else that the commands don't tell.
    pub(super) in_part: bool,
}

/// The states that a look has to show, and whether something is in one. None is for what can't be.
const STATES: [fn(&Node) -> Option<(&'static str, bool)>; 4] = [
    |said| Some(("selected", said.is_selected()?)),
    |said| {
        let state = match said.role() {
            Role::Button => "pressed",
            Role::Switch => "on",
            _ => "checked",
        };
        Some((state, said.toggled()? != Toggled::False))
    },
    |said| {
        let current = said.aria_current().unwrap_or(AriaCurrent::False);
        Some(("current", current != AriaCurrent::False))
    },
    // Words that say what is wrong show it too.
    |said| {
        let is_wrong = said.invalid().is_some() && said.error_message().is_none();
        Some(("invalid", is_wrong))
    },
];

/// What the look of two controls has to have in common, so that they can be compared.
#[derive(PartialEq, Eq, Hash)]
struct Kind<'a> {
    around: Option<NodeId>,
    role: Role,
    class: Option<&'a str>,
}

impl States {
    pub(super) fn of(window: &Window<'_>) -> Self {
        let mut alike: HashMap<Kind<'_>, Vec<(NodeId, &Node)>> = HashMap::new();
        for (node, said) in window.published().filter(|(_, said)| !said.is_disabled()) {
            let is_around = |node: &NodeId| window.said(*node).is_some_and(|said| !is_plain(said));
            let kind = Kind {
                around: window.chain(node).skip(1).find(is_around),
                role: said.role(),
                class: window
                    .attr(node, "class")
                    .and_then(|classes| classes.split_ascii_whitespace().next()),
            };
            alike.entry(kind).or_default().push((node, said));
        }
        let mut pairs = Vec::new();
        for alike in alike.values() {
            for state_of in STATES {
                let is_in = |(_, said): &(NodeId, &Node)| state_of(said);
                for (at, one) in alike.iter().enumerate() {
                    let Some((state, true)) = is_in(one).filter(|_| window.asks_for(one.0)) else {
                        continue;
                    };
                    let mut others: Vec<usize> = (0..alike.len()).collect();
                    others.sort_by_key(|other| other.abs_diff(at));
                    let is_out = |other: &usize| matches!(is_in(&alike[*other]), Some((_, false)));
                    if let Some(beside) = others.into_iter().find(is_out) {
                        let (held, beside) = (one.0, alike[beside].0);
                        pairs.push(Pair {
                            state,
                            held,
                            beside,
                        });
                    }
                }
            }
        }
        Self {
            pairs,
            ..Self::default()
        }
    }

    pub(super) fn look(&mut self, window: &Window<'_>, painted: &Painted) {
        for (at, pair) in self.pairs.iter().enumerate() {
            if self.looks.contains_key(&at) {
                continue;
            }
            let place = |node| Some((node, own_place(window, node)?));
            let (Some(held), Some(beside)) = (place(pair.held), place(pair.beside)) else {
                continue;
            };
            let looks = difference(window, painted, [held, beside]);
            self.in_part |= looks.is_none();
            self.looks.insert(at, looks.unwrap_or(APART));
        }
    }

    /// Whether this is in a state that wasn't in view yet, beside one that isn't.
    pub(super) fn lacks(&self, node: NodeId) -> bool {
        let mut pairs = self.pairs.iter().enumerate();
        pairs.any(|(at, pair)| pair.held == node && !self.looks.contains_key(&at))
    }

    pub(super) fn found(mut self, window: &Window<'_>) -> (Vec<(TreeAddress, StateLook)>, bool) {
        self.in_part |= self.looks.len() < self.pairs.len();
        let pairs = self.pairs.iter().enumerate();
        let looks = pairs.filter_map(|(at, pair)| {
            let state = pair.state;
            let ratio = *self.looks.get(&at)?;
            Some((window.address(pair.held), StateLook { state, ratio }))
        });
        (looks.collect(), self.in_part)
    }
}

/// The nearest around something, itself included, that has the role of `node`.
fn nearest_like(window: &Window<'_>, node: NodeId, inner: NodeId) -> Option<NodeId> {
    let role = window.said(node)?.role();
    let is_like = |at: &NodeId| window.said(*at).is_some_and(|said| said.role() == role);
    window.chain(inner).find(is_like)
}

/// Where a control is without the others like it that it holds, if that is all in view. A branch of
/// a tree is the row over its first twig.
fn own_place(window: &Window<'_>, node: NodeId) -> Option<Rect> {
    let place = |node| window.layout.painted_rect(window.dom, node);
    let (x, y, width, height) = place(node)?;
    let is_twig = |twig: &NodeId| {
        let mut around = window.chain(*twig).skip(1);
        nearest_like(window, node, *twig) == Some(*twig) && around.any(|at| at == node)
    };
    let twigs = window.published().map(|(twig, _)| twig).filter(is_twig);
    let tops = twigs.filter_map(|twig| Some(place(twig)?.1));
    let first = tops.fold(y + height, f32::min);
    let own = if first > y { first - y } else { height };
    let seen = window.layout.visible_rect(window.dom, node)?;
    let is_in_view = seen.0 <= x + ROUNDING
        && seen.1 <= y + ROUNDING
        && seen.0 + seen.2 >= x + width - ROUNDING
        && seen.1 + seen.3 >= y + own - ROUNDING;
    is_in_view.then_some((x, y, width, own))
}

/// How far two controls are from looking the same, where they are so the most. None when nobody can
/// tell.
fn difference(
    window: &Window<'_>,
    painted: &Painted,
    [(held, one), (beside, other)]: [(NodeId, Rect); 2],
) -> Option<f64> {
    let [words, others] = [held, beside].map(|node| words(window, painted, node));
    if words.signs != others.signs || words.are_bold != others.are_bold {
        return Some(APART);
    }
    let inks = words.ink.zip(others.ink);
    let mut most = inks.map_or(1.0, |(one, other)| ratio(one, other));
    let canvas = &painted.canvas;
    let [part, beside] =
        [one, other].map(|(x, y, width, height)| canvas.part([x, y, x + width, y + height]));
    let mut is_known = true;
    look_over(one, |at| {
        let there: At = [
            other.0 + from_the_nearer_edge(at[0] - one.0, one.2, other.2),
            other.1 + from_the_nearer_edge(at[1] - one.1, one.3, other.3),
        ];
        let colors = [
            canvas.before(&part, usize::MAX, at),
            canvas.before(&beside, usize::MAX, there),
        ];
        match colors {
            [Some(one), Some(other)] => most = most.max(ratio(one, other)),
            _ => is_known = false,
        }
    });
    (is_known || most >= ENOUGH).then_some(most)
}

/// Where a place of one length is on another. Two controls differ in length by the words in them,
/// and what shows a state lies along their edges.
fn from_the_nearer_edge(at: f32, length: f32, other: f32) -> f32 {
    let half = other * 0.5;
    match at * 2.0 <= length {
        true => at.min(half),
        false => (other - (length - at)).max(half),
    }
}

struct Words {
    /// How many signs that aren't words are there, such as a tick.
    signs: usize,
    are_bold: bool,
    ink: Option<ColorF>,
}

fn words(window: &Window<'_>, painted: &Painted, node: NodeId) -> Words {
    let mut words = Words {
        signs: 0,
        are_bold: false,
        ink: None,
    };
    for (command, owner) in &painted.texts {
        let owner = NodeId::from_raw(*owner);
        let PaintCmd::DrawText(run) = &painted.commands[*command] else {
            continue;
        };
        if nearest_like(window, node, owner) != Some(node) {
            continue;
        }
        if is_sign(window, owner) {
            words.signs += 1;
        } else if words.ink.is_none() {
            words.ink = Some(run.color);
            words.are_bold = is_bold(window, owner);
        }
    }
    words
}
