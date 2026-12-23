//! Finds where the text of fields is painted, on the screen and up to a screen away from it.
use super::lines::{Lines, Part};
use super::shapes::{Character, Shape, group, union};
use super::style::TextStyle;
use crate::owned_layout::{BlankLines, LINE_BREAKS, LaidText};
use crate::{NodeId, OwnedLayout};
use genet_livery::TextRect;
use layout_dom_api::LayoutDom;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// Boxes keep to this part of a pixel, so that text which moves with its field stays as it was.
const GRID: f32 = 64.0;

/// The layout a field was measured in and the part of its content that was on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Seen {
    generation: u64,
    origin: (f32, f32),
    screen: [f32; 4],
}

impl Seen {
    pub fn of<D: LayoutDom<NodeId = NodeId>>(
        dom: &D,
        layout: &OwnedLayout,
        field: NodeId,
    ) -> Option<Self> {
        let (origin, screen) = layout.content_on_screen(dom, field)?;
        Some(Self {
            generation: layout.generation(),
            origin,
            screen,
        })
    }

    fn is_near(&self, rect: TextRect) -> bool {
        let (x, y) = (rect.x - self.origin.0, rect.y - self.origin.1);
        let [left, top, right, bottom] = self.screen;
        let (across, down) = (right - left, bottom - top);
        x <= right + across
            && x + rect.width >= left - across
            && y <= bottom + down
            && y + rect.height >= top - down
    }

    /// The same box relative to the field.
    fn local(&self, rect: TextRect) -> TextRect {
        let snap = |edge: f32| (edge * GRID).round() / GRID;
        let (x, y) = (rect.x - self.origin.0, rect.y - self.origin.1);
        let (left, top) = (snap(x), snap(y));
        TextRect {
            x: left,
            y: top,
            width: snap(x + rect.width) - left,
            height: snap(y + rect.height) - top,
        }
    }
}

/// A character, or a part of one, and its box in the document.
struct Letter {
    bytes: Range<usize>,
    rect: TextRect,
    rtl: bool,
}

/// A field's text as it is painted.
pub(super) struct Painted<'a, D> {
    dom: &'a D,
    layout: &'a OwnedLayout,
    field: NodeId,
    seen: Seen,
    text: LaidText<'a>,
    letters: Vec<Letter>,
    styles: HashMap<NodeId, Rc<TextStyle>>,
}

impl<'a, D: LayoutDom<NodeId = NodeId>> Painted<'a, D> {
    /// None when the field shows other text than `value`.
    pub fn new(
        dom: &'a D,
        layout: &'a OwnedLayout,
        field: NodeId,
        value: &str,
        seen: Seen,
    ) -> Option<Self> {
        let text = LaidText::committed(dom, field, value)?;
        text.is_shown(layout).then(|| Self {
            dom,
            layout,
            field,
            seen,
            text,
            letters: Vec::new(),
            styles: HashMap::new(),
        })
    }

    /// Collects the letters of several fields in one pass over the window's text.
    pub fn find_letters(layout: &OwnedLayout, mut fields: Vec<&mut Self>) {
        let mut owners = HashMap::new();
        for (nth, field) in fields.iter().enumerate() {
            for (node, start, text) in field.text.parts() {
                owners.insert(node, (nth, start, text));
            }
        }
        if owners.is_empty() {
            return;
        }
        let mut last = None;
        for cluster in layout.fragments().text_clusters() {
            let owner = match last {
                Some((node, owner)) if node == cluster.node => owner,
                _ => owners.get(&cluster.node).copied(),
            };
            last = Some((cluster.node, owner));
            let Some((nth, start, text)) = owner else {
                continue;
            };
            if !text[cluster.range.clone()].starts_with(LINE_BREAKS) {
                fields[nth].letters.push(Letter {
                    bytes: start + cluster.range.start..start + cluster.range.end,
                    rect: cluster.rect,
                    rtl: cluster.rtl,
                });
            }
        }
        for field in fields {
            field.letters.sort_by_key(|letter| letter.bytes.start);
        }
    }

    /// Gives the text on the screen and near it its shapes, and takes them from the rest.
    pub fn measure(mut self, lines: &mut Lines) {
        let letters = std::mem::take(&mut self.letters);
        let mut blank = None;
        let mut at = 0;
        for (start, part) in lines.parts_mut() {
            let from = at;
            let end = start + part.bytes;
            at += letters[from..].partition_point(|letter| letter.bytes.start < end);
            let own = &letters[from..at];
            let shapes = if own.is_empty() {
                let (above, below) = (letters[..from].last(), letters.get(from));
                let shape = self.blank(start, part, above, below, &mut blank);
                shape.into_iter().collect()
            } else if own.iter().any(|letter| self.seen.is_near(letter.rect)) {
                self.shapes(start, part, own)
            } else {
                Vec::new()
            };
            part.shape(shapes);
        }
    }

    fn shapes(&mut self, start: usize, part: &Part, letters: &[Letter]) -> Vec<Shape> {
        let mut letters = letters.iter().peekable();
        let mut end = start;
        let characters: Vec<_> = part
            .lengths
            .iter()
            .map(|length| {
                let start = end;
                end += usize::from(*length);
                let mut place: Option<(TextRect, bool)> = None;
                while let Some(letter) = letters.next_if(|letter| letter.bytes.start < end) {
                    let rect = self.seen.local(letter.rect);
                    place = Some(match place {
                        Some((so_far, rtl)) => (union(so_far, rect), rtl),
                        None => (rect, letter.rtl),
                    });
                }
                Character {
                    place,
                    style: self.style_at(start),
                }
            })
            .collect();
        group(&characters)
    }

    /// The shape of a part that paints nothing. It stands where a caret would, between the letters
    /// around it.
    fn blank(
        &mut self,
        start: usize,
        part: &Part,
        above: Option<&Letter>,
        below: Option<&Letter>,
        known: &mut Option<BlankLines>,
    ) -> Option<Shape> {
        let (above, below) = (
            above.map(|letter| letter.rect),
            below.map(|letter| letter.rect),
        );
        if let (Some(above), Some(below)) = (above, below)
            && !self.seen.is_near(union(above, below))
        {
            return None;
        }
        if known
            .as_ref()
            .is_none_or(|lines| !lines.bytes.contains(&start))
        {
            let breaks = self.text.breaks_around(start);
            *known = self.layout.blank_lines(self.field, breaks, above, below);
        }
        let lines = known.as_ref()?;
        let rect = TextRect {
            width: 0.0,
            ..lines.at(start)
        };
        let count = part.lengths.len();
        self.seen.is_near(rect).then(|| Shape {
            chars: 0..count,
            rect: self.seen.local(rect),
            rtl: lines.rtl,
            style: self.style_at(start),
            positions: vec![0.0; count],
            widths: vec![0.0; count],
        })
    }

    fn style_at(&mut self, byte: usize) -> Rc<TextStyle> {
        let holder = self
            .text
            .part(byte)
            .and_then(|(node, ..)| self.dom.parent(node));
        self.style_of(holder.unwrap_or(self.field))
    }

    fn style_of(&mut self, node: NodeId) -> Rc<TextStyle> {
        if let Some(style) = self.styles.get(&node) {
            return style.clone();
        }
        let mut style = TextStyle::of(self.layout, node);
        if node != self.field
            && let Some(parent) = self.dom.parent(node)
        {
            style.lie_on(&self.style_of(parent));
        }
        let style = Rc::new(style);
        self.styles.insert(node, style.clone());
        style
    }
}

#[cfg(test)]
mod tests;
