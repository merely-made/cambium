//! Whether the words in a window can be read: what cuts them off, and which others lie over them.
use std::collections::HashMap;

use accesskit::Role;
use layout_dom_api::LayoutDom as _;
use paint_list_api::{PaintCmd, TextRunItem};
use uxtree::conformance::Unread;
use uxtree::envelope::TreeAddress;

use super::Painted;
use super::canvas::At;
use super::seen::{Text, is_sign, sayer, texts};
use super::window::{ROUNDING, Window};
use crate::{HostTree, NodeId};

/// How far letters reach above and below the middle of their line, in parts of the font's size.
const ABOVE: f32 = 0.35;
const BELOW: f32 = 0.45;
/// How far they reach at least to each side of their own middle.
const BESIDE: f32 = 0.1;
/// How far most letters reach above and below the line that they stand on, in the same parts.
const RISE: f32 = 0.6;
const DROP: f32 = 0.1;
/// How much of a letter lies under another one before they are hard to tell apart.
const SHARED: f32 = 0.3;
/// Runs whose letters stand less than this many pixels higher or lower are on one line.
const SAME_LINE: f32 = 0.5;
/// Lines that share fewer letters than this only touch.
const LETTERS: usize = 2;
/// Fainter than this nobody sees a line.
const FAINT: f32 = 0.1;

/// The words that a box cuts off wherever everything is scrolled to. What `lost` holds is out of
/// view itself, with all that is in it.
pub(super) fn cut<State>(
    window: &Window<'_>,
    tree: &impl HostTree<State>,
    lost: &HashMap<NodeId, [f64; 2]>,
) -> Vec<(TreeAddress, Unread)> {
    let is_moved = |around| tree.wheel_target(around).is_some();
    let middles = window.layout.letter_middles(window.dom);
    let cut = window.order.iter().filter_map(|text| {
        let [left, top, right, bottom] = *middles.get(text)?;
        let owner = window.dom.parent(*text)?;
        let is_passed_by = |around| {
            let is_field = window
                .said(around)
                .is_some_and(|said| moves_with_its_caret(said.role()));
            is_field || lost.contains_key(&around) || window.layout.is_shut(window.dom, around)
        };
        if !window.asks_for(owner)
            || is_sign(window, owner)
            || is_unseen(window, owner)
            || window.chain(owner).any(is_passed_by)
        {
            return None;
        }
        let size = window.layout.computed_px(owner, "font-size");
        let (left, right) = (left - size * BESIDE, right + size * BESIDE);
        let (top, bottom) = (top - size * ABOVE, bottom + size * BELOW);
        let letters = (left, top, right - left, bottom - top);
        let lost = window
            .layout
            .lost_of(window.dom, Some(owner), letters, is_moved);
        let mut lost = lost.map(|side| if side > ROUNDING { side.into() } else { 0.0 });
        if says_so(window, owner) {
            lost[0] = 0.0;
        }
        (lost != [0.0; 2]).then_some((window.address(sayer(window, owner)?), Unread::Cut(lost)))
    });
    let mut found: Vec<(TreeAddress, Unread)> = Vec::new();
    for (address, unread) in cut {
        if !found.iter().any(|(known, _)| *known == address) {
            found.push((address, unread));
        }
    }
    found
}

/// Where the caret goes, the words come into view.
fn moves_with_its_caret(role: Role) -> bool {
    use Role::*;
    let one_line = matches!(role, TextInput | PasswordInput | SearchInput | SpinButton);
    one_line || matches!(role, EditableComboBox | MultilineTextInput)
}

/// Whether dots or another sign stand where a box cuts off the end of a line.
fn says_so(window: &Window<'_>, owner: NodeId) -> bool {
    let value = |node, property| window.layout.computed_value(node, property);
    let is_inline = |node: &NodeId| value(*node, "display").as_deref() == Some("inline");
    let block = window.chain(owner).find(|node| !is_inline(node));
    let sign = block.and_then(|block| value(block, "text-overflow"));
    sign.is_some_and(|sign| sign != "clip")
}

fn is_unseen(window: &Window<'_>, owner: NodeId) -> bool {
    let visibility = window.layout.computed_value(owner, "visibility");
    visibility.is_some_and(|visibility| visibility != "visible")
}

/// Words that others are painted over, in as many views as it takes to see them all.
#[derive(Default)]
pub(super) struct Crossings(Vec<(TreeAddress, Unread)>);

impl Crossings {
    pub(super) fn look(&mut self, window: &Window<'_>, painted: &Painted) {
        let lines = painted.texts.iter();
        let mut lines: Vec<_> = lines.filter_map(|text| Line::of(painted, *text)).collect();
        end(&mut lines);
        for (at, under) in lines.iter().enumerate() {
            for over in &lines[at + 1..] {
                if !window.asks_for(under.owner) || !over.is_across(under, painted) {
                    continue;
                }
                let crossed = Unread::Crossed(words(window, over.owner));
                let found = sayer(window, under.owner).map(|node| (window.address(node), crossed));
                if let Some(found) = found.filter(|found| !self.0.contains(found)) {
                    self.0.push(found);
                }
            }
        }
    }

    pub(super) fn found(self) -> Vec<(TreeAddress, Unread)> {
        self.0
    }
}

/// Ends each run where the next one on its line begins: what is painted doesn't tell how wide a
/// last letter is, and a guess would reach into the words beside it.
fn end(lines: &mut [Line<'_>]) {
    let starts: Vec<_> = lines.iter().map(|line| line.letters[0]).collect();
    for line in lines {
        let last = line.letters.len() - 1;
        let [left, _, right, foot] = &mut line.letters[last];
        for [start, _, _, other] in &starts {
            if (*foot - other).abs() < SAME_LINE && *start > *left {
                *right = right.min(*start);
            }
        }
    }
}

fn words(window: &Window<'_>, owner: NodeId) -> String {
    let words = texts(window, owner).filter_map(|text| window.dom.text(text));
    let words = words.collect::<Vec<_>>().join(" ");
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line of text, as a view shows it.
struct Line<'a> {
    command: usize,
    owner: NodeId,
    run: &'a TextRunItem,
    /// Where the letters are in the window, all equally high.
    letters: Vec<[f32; 4]>,
    bounds: [f32; 4],
}

impl<'a> Line<'a> {
    fn of(painted: &'a Painted, (command, owner): Text) -> Option<Self> {
        let PaintCmd::DrawText(run) = &painted.commands[command] else {
            return None;
        };
        if run.color.a * painted.canvas.strength(command) < FAINT {
            return None;
        }
        let size = run.font_size;
        let following = run.glyphs.iter().skip(1).map(Some).chain([None]);
        let letters = run
            .glyphs
            .iter()
            .zip(following)
            .filter_map(|(glyph, next)| {
                let (x, y) = (glyph.point.x, glyph.point.y);
                let width = next.map(|next| next.point.x - x);
                let width = width.filter(|width| (0.0..=size).contains(width));
                let right = x + width.unwrap_or(size / 2.0);
                painted
                    .canvas
                    .shown_rect(command, [x, y - size * RISE, right, y + size * DROP])
            });
        let letters: Vec<_> = letters.collect();
        let bounds = letters.iter().copied().reduce(|one, other| {
            let [left, top, right, bottom] = one;
            let [x0, y0, x1, y1] = other;
            [left.min(x0), top.min(y0), right.max(x1), bottom.max(y1)]
        })?;
        Some(Self {
            command,
            owner: NodeId::from_raw(owner),
            run,
            letters,
            bounds,
        })
    }

    /// Whether this one, which is painted later, lies over another one that still shows there.
    fn is_across(&self, under: &Self, painted: &Painted) -> bool {
        if shared(&self.bounds, &under.bounds).is_none() || self.is_a_shadow_of(under) {
            return false;
        }
        let part = painted.canvas.part(under.bounds);
        let shows = |at: At| !painted.canvas.is_hidden(&part, under.command, at);
        let is_under = |letter: &&[f32; 4]| {
            let mut over = self.letters.iter();
            over.any(|over| {
                shared(letter, over).is_some_and(|(share, at)| share >= SHARED && shows(at))
            })
        };
        let met = under.letters.iter().filter(is_under).count();
        met >= LETTERS.min(under.letters.len()).min(self.letters.len())
    }

    /// The same letters painted once more, for a shadow or an outline.
    fn is_a_shadow_of(&self, other: &Self) -> bool {
        let letters = |line: &Self| line.run.glyphs.iter().map(|glyph| glyph.index);
        self.owner == other.owner && letters(self).eq(letters(other))
    }
}

/// How much two rectangles share, as a part of the smaller one across and down, whichever is less,
/// and the middle of it.
fn shared(one: &[f32; 4], other: &[f32; 4]) -> Option<(f32, At)> {
    let share = |from: usize, to: usize| {
        let (first, last) = (one[from].max(other[from]), one[to].min(other[to]));
        let least = (one[to] - one[from]).min(other[to] - other[from]);
        (last > first).then(|| ((last - first) / least, (first + last) / 2.0))
    };
    let ((across, x), (down, y)) = share(0, 2).zip(share(1, 3))?;
    Some((across.min(down), [x, y]))
}
