use super::style::TextStyle;
use crate::owned_layout::on_one_line;
use genet_livery::TextRect;
use std::ops::Range;
use std::rc::Rc;

/// Boxes that miss each other by less than this touch.
const TOUCH: f32 = 1.0;

/// Characters painted side by side in one direction. Positions run from the edge reading starts at.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shape {
    pub chars: Range<usize>,
    /// Relative to the field and as if that had not scrolled.
    pub rect: TextRect,
    pub rtl: bool,
    pub style: Rc<TextStyle>,
    pub positions: Vec<f32>,
    pub widths: Vec<f32>,
}

/// A character's box, if it paints anything, and which way it reads.
pub(super) struct Character {
    pub place: Option<(TextRect, bool)>,
    pub style: Rc<TextStyle>,
}

struct Open<'a> {
    start: usize,
    boxes: Vec<Option<TextRect>>,
    last: TextRect,
    line: TextRect,
    rtl: bool,
    style: &'a Rc<TextStyle>,
}

impl Open<'_> {
    fn continues(&self, rect: TextRect, rtl: bool, style: &Rc<TextStyle>) -> bool {
        let gap = if rtl {
            rect.x + rect.width - self.last.x
        } else {
            rect.x - (self.last.x + self.last.width)
        };
        rtl == self.rtl
            && gap.abs() <= TOUCH
            && on_one_line(self.line, rect)
            && (Rc::ptr_eq(style, self.style) || style == self.style)
    }

    fn close(self, end: usize) -> Shape {
        let right = self.line.x + self.line.width;
        let mut reached = 0.0;
        let (positions, widths) = self
            .boxes
            .iter()
            .map(|rect| {
                let (position, width) = match rect {
                    Some(rect) if self.rtl => (right - (rect.x + rect.width), rect.width),
                    Some(rect) => (rect.x - self.line.x, rect.width),
                    None => (reached, 0.0),
                };
                reached = position + width;
                (position, width)
            })
            .unzip();
        Shape {
            chars: self.start..end,
            rect: self.line,
            rtl: self.rtl,
            style: self.style.clone(),
            positions,
            widths,
        }
    }
}

pub(super) fn union(a: TextRect, b: TextRect) -> TextRect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    TextRect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

/// Groups characters into shapes. One without a box, such as a line break, stays with the last.
pub(super) fn group(characters: &[Character]) -> Vec<Shape> {
    let mut shapes = Vec::new();
    let mut open: Option<Open<'_>> = None;
    for (index, character) in characters.iter().enumerate() {
        let Some((rect, rtl)) = character.place else {
            if let Some(open) = &mut open {
                open.boxes.push(None);
            }
            continue;
        };
        match &mut open {
            Some(open) if open.continues(rect, rtl, &character.style) => {
                open.boxes.push(Some(rect));
                (open.last, open.line) = (rect, union(open.line, rect));
            },
            _ => {
                let start = if open.is_some() { index } else { 0 };
                let mut boxes = vec![None; index - start];
                boxes.push(Some(rect));
                let next = Open {
                    start,
                    boxes,
                    last: rect,
                    line: rect,
                    rtl,
                    style: &character.style,
                };
                shapes.extend(open.replace(next).map(|open| open.close(index)));
            },
        }
    }
    shapes.extend(open.map(|open| open.close(characters.len())));
    shapes
}

#[cfg(test)]
mod tests;
