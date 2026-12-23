//! Where a caret goes by what is painted: under a press, along a line and from line to line.
use super::text_measure::{LINE_BREAKS, LaidText, Letter, TextPlane, on_one_line, union};
use super::*;
use genet_livery::TextRect;
use genet_text::{BoundaryKind, segments};
use std::ops::Range;

/// Carets closer together than this stand in one place.
const SAME_PLACE: f32 = 0.05;

/// Where a key sends a caret.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CaretStep {
    /// To where the painted line starts or ends.
    LineEdge { end: bool },
    /// By a line, or by as many as a page of this height moves when one line stays.
    Lines { down: bool, page: f32 },
    /// By a letter.
    Across { right: bool },
}

/// What a press takes hold of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PressUnit {
    #[default]
    Place,
    Word,
    Paragraph,
}

/// A selection that moved, and how far across it wants to stand on the lines after that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Moved {
    pub selection: VisualSelection,
    pub across: Option<f32>,
}

/// A line as it is painted.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    /// Without the line break that ends it.
    bytes: Range<usize>,
    /// The next line goes on with the same paragraph.
    wraps: bool,
    rect: TextRect,
}

impl Line {
    fn start(&self) -> VisualCaret {
        downstream(self.bytes.start)
    }

    fn end(&self) -> VisualCaret {
        VisualCaret {
            byte: self.bytes.end,
            affinity: if self.wraps {
                VisualAffinity::Upstream
            } else {
                VisualAffinity::Downstream
            },
        }
    }
}

fn downstream(byte: usize) -> VisualCaret {
    VisualCaret {
        byte,
        affinity: VisualAffinity::Downstream,
    }
}

impl OwnedLayout {
    pub(crate) fn placed_text<'a, D: LayoutDom<NodeId = NodeId>>(
        &'a self,
        dom: &'a D,
        field: NodeId,
        value: &'a str,
    ) -> Option<PlacedText<'a>> {
        PlacedText::of(self.text_plane(), dom, field, value)
    }

    /// A point of the window as a point among the letters of a field.
    pub(crate) fn text_point<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        field: NodeId,
        x: f32,
        y: f32,
    ) -> (f32, f32) {
        let (scroll_x, scroll_y) = self.content_scroll(dom, field);
        (x + scroll_x, y + scroll_y)
    }

    pub(crate) fn reads_right_to_left(&self, field: NodeId) -> bool {
        self.text_plane().right_to_left(field)
    }
}

/// A field's text, with each letter where it is painted.
pub(crate) struct PlacedText<'a> {
    plane: TextPlane<'a>,
    field: NodeId,
    value: &'a str,
    text: LaidText<'a>,
    letters: Vec<Letter>,
}

impl<'a> PlacedText<'a> {
    /// None when the field shows another text than `value`.
    pub fn of<D: LayoutDom<NodeId = NodeId>>(
        plane: TextPlane<'a>,
        dom: &'a D,
        field: NodeId,
        value: &'a str,
    ) -> Option<Self> {
        let text = LaidText::committed(dom, field, value)?;
        text.is_shown(plane).then(|| Self {
            letters: plane.letters(&[&text]).pop().unwrap_or_default(),
            plane,
            field,
            value,
            text,
        })
    }

    /// What a press at a point takes hold of, from its start to its end.
    pub fn held_at(&self, x: f32, y: f32, unit: PressUnit) -> Option<VisualSelection> {
        let line = self.line_at(y)?;
        let letter = self.letter_at(&line, x);
        let byte = letter.map_or(line.bytes.start, |letter| letter.bytes.start);
        let bytes = match unit {
            PressUnit::Place => {
                let caret = self.nearest(&line, x);
                return Some(VisualSelection {
                    anchor: caret,
                    focus: caret,
                });
            },
            PressUnit::Word => self.word_at(byte),
            PressUnit::Paragraph => self.paragraph(byte),
        };
        Some(VisualSelection {
            anchor: downstream(bytes.start),
            focus: VisualCaret {
                byte: bytes.end,
                affinity: if bytes.is_empty() {
                    VisualAffinity::Downstream
                } else {
                    VisualAffinity::Upstream
                },
            },
        })
    }

    /// Moves a selection. None where the painted text says no more than the text itself.
    pub fn moved(
        &self,
        from: VisualSelection,
        step: CaretStep,
        extend: bool,
        across: Option<f32>,
    ) -> Option<Moved> {
        let (first, last) = if from.anchor.byte <= from.focus.byte {
            (from.anchor, from.focus)
        } else {
            (from.focus, from.anchor)
        };
        let collapses = !extend && first.byte != last.byte;
        let leaving = |forward: bool| match (collapses, forward) {
            (false, _) => from.focus,
            (true, true) => last,
            (true, false) => first,
        };
        let mut kept = None;
        let focus = match step {
            CaretStep::LineEdge { end } => {
                let line = self.line_of(leaving(end))?;
                if end { line.end() } else { line.start() }
            },
            CaretStep::Lines { down, page } => {
                let caret = leaving(down);
                let line = self.line_of(caret)?;
                let x = across.or_else(|| self.edge(caret)).unwrap_or(line.rect.x);
                kept = Some(x);
                match self.beyond(&line, down, page - line.rect.height) {
                    Some(line) => self.nearest(&line, x),
                    None => {
                        // A field may have its own use for these keys while it shows one line.
                        self.beside(&line, !down)?;
                        downstream(if down { self.value.len() } else { 0 })
                    },
                }
            },
            CaretStep::Across { .. } if !self.reads_both_ways() => return None,
            CaretStep::Across { right } if collapses => {
                leaving(right != self.reads_right_to_left())
            },
            CaretStep::Across { right } => self.stepped(from.focus, right),
        };
        Some(Moved {
            selection: VisualSelection {
                anchor: if extend { from.anchor } else { focus },
                focus,
            },
            across: kept,
        })
    }

    pub fn reads_right_to_left(&self) -> bool {
        self.plane.right_to_left(self.field)
    }

    fn reads_both_ways(&self) -> bool {
        self.reads_right_to_left() || self.letters.iter().any(|letter| letter.rtl)
    }

    fn letters_in(&self, bytes: &Range<usize>) -> &[Letter] {
        let at = |byte| {
            self.letters
                .partition_point(|letter| letter.bytes.start < byte)
        };
        &self.letters[at(bytes.start)..at(bytes.end)]
    }

    /// The word around a byte, or what lies between two words.
    fn word_at(&self, byte: usize) -> Range<usize> {
        let paragraph = self.paragraph(byte);
        let text = &self.value[paragraph.clone()];
        let at = byte - paragraph.start;
        let mut gap = 0..text.len();
        for word in cambium::word_ranges(text) {
            if word.contains(&at) {
                gap = word;
                break;
            }
            if word.start > at {
                gap.end = word.start;
                break;
            }
            gap.start = word.end;
        }
        paragraph.start + gap.start..paragraph.start + gap.end
    }

    /// The bytes between the line breaks around a byte.
    fn paragraph(&self, byte: usize) -> Range<usize> {
        let (before, after) = self.value.split_at(byte);
        let start = before.rfind(LINE_BREAKS).map_or(0, |at| at + 1);
        let end = after.find(LINE_BREAKS).unwrap_or(after.len());
        start..byte + end
    }

    fn after_break(&self, end: usize) -> Option<usize> {
        let rest = &self.value[end..];
        let length = if rest.starts_with("\r\n") { 2 } else { 1 };
        (!rest.is_empty()).then_some(end + length)
    }

    fn before_break(&self, start: usize) -> Option<usize> {
        let ends_in_two = self.value[..start].ends_with("\r\n");
        start.checked_sub(if ends_in_two { 2 } else { 1 })
    }

    fn lines(&self) -> impl Iterator<Item = Line> {
        let mut at = Some(0);
        std::iter::from_fn(move || {
            let paragraph = self.paragraph(at?);
            at = self.after_break(paragraph.end);
            Some(self.lines_of(paragraph))
        })
        .flatten()
    }

    fn lines_of(&self, paragraph: Range<usize>) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        for letter in self.letters_in(&paragraph) {
            match lines.last_mut() {
                Some(line) if on_one_line(line.rect, letter.rect) => {
                    line.rect = union(line.rect, letter.rect);
                },
                last => {
                    if let Some(line) = last {
                        line.wraps = true;
                        line.bytes.end = letter.bytes.start;
                    }
                    lines.push(Line {
                        bytes: letter.bytes.start..paragraph.end,
                        wraps: false,
                        rect: letter.rect,
                    });
                },
            }
        }
        match lines.first_mut() {
            Some(line) => line.bytes.start = paragraph.start,
            None => lines.extend(self.blank(paragraph)),
        }
        lines
    }

    fn blank(&self, paragraph: Range<usize>) -> Option<Line> {
        let breaks = self.text.breaks_around(paragraph.start);
        let above = self.letters_in(&(0..breaks.start)).last();
        let below = self.letters_in(&(breaks.end..self.value.len())).first();
        let rect = |letter: &Letter| letter.rect;
        let lines = self
            .plane
            .blank_lines(self.field, breaks, above.map(rect), below.map(rect))?;
        Some(Line {
            rect: lines.at(paragraph.start),
            bytes: paragraph,
            wraps: false,
        })
    }

    /// The painted line nearest to a height.
    fn line_at(&self, y: f32) -> Option<Line> {
        let away = |rect: TextRect| (rect.y - y).max(y - (rect.y + rect.height)).max(0.0);
        let off_center = |rect: TextRect| (rect.y + rect.height / 2.0 - y).abs();
        self.lines().min_by(|a, b| {
            let nearer = away(a.rect).total_cmp(&away(b.rect));
            nearer.then(off_center(a.rect).total_cmp(&off_center(b.rect)))
        })
    }

    fn line_of(&self, caret: VisualCaret) -> Option<Line> {
        let stays = caret.affinity == VisualAffinity::Upstream;
        let mut lines = self.lines_of(self.paragraph(caret.byte)).into_iter();
        lines.find(|line| {
            let ends = caret.byte == line.bytes.end;
            caret.byte < line.bytes.end || (ends && (stays || !line.wraps))
        })
    }

    fn beside(&self, line: &Line, below: bool) -> Option<Line> {
        let paragraph = self.paragraph(line.bytes.start);
        let lines = self.lines_of(paragraph.clone());
        let at = lines.iter().position(|other| other.bytes == line.bytes)?;
        if below {
            lines.get(at + 1).cloned().or_else(|| {
                let next = self.paragraph(self.after_break(paragraph.end)?);
                self.lines_of(next).into_iter().next()
            })
        } else if at > 0 {
            lines.get(at - 1).cloned()
        } else {
            let previous = self.paragraph(self.before_break(paragraph.start)?);
            self.lines_of(previous).pop()
        }
    }

    /// The farthest line within `distance`, or the next one if that is farther.
    fn beyond(&self, line: &Line, below: bool, distance: f32) -> Option<Line> {
        let mut found = self.beside(line, below)?;
        while let Some(next) = self.beside(&found, below)
            && (next.rect.y - line.rect.y).abs() <= distance
        {
            found = next;
        }
        Some(found)
    }

    /// What a caret passes in one step, each with its box. A step never ends inside of one.
    fn graphemes(&self, line: &Line) -> Vec<Letter> {
        let text = &self.value[line.bytes.clone()];
        segments(text, BoundaryKind::ExtendedGrapheme)
            .filter_map(|segment| {
                let start = line.bytes.start + segment.start.utf8_bytes;
                let bytes = start..start + segment.text.len();
                let (first, rest) = self.letters_in(&bytes).split_first()?;
                let rects = rest.iter().map(|letter| letter.rect);
                Some(Letter {
                    rect: rects.fold(first.rect, union),
                    rtl: first.rtl,
                    bytes,
                })
            })
            .collect()
    }

    fn letter_at(&self, line: &Line, x: f32) -> Option<Letter> {
        let away = |letter: &Letter| {
            let right = letter.rect.x + letter.rect.width;
            (letter.rect.x - x).max(x - right).max(0.0)
        };
        let letters = self.graphemes(line).into_iter();
        letters.min_by(|a, b| away(a).total_cmp(&away(b)))
    }

    fn nearest(&self, line: &Line, x: f32) -> VisualCaret {
        match self.letter_at(line, x) {
            Some(letter) => {
                let right = x > letter.rect.x + letter.rect.width / 2.0;
                self.at_side(line, &letter, right)
            },
            None => line.start(),
        }
    }

    /// The caret on one side of a letter. It says so when the letter that follows stands elsewhere.
    fn at_side(&self, line: &Line, letter: &Letter, right: bool) -> VisualCaret {
        if right == letter.rtl {
            return downstream(letter.bytes.start);
        }
        let byte = letter.bytes.end;
        let next = self.letters_in(&(byte..line.bytes.end)).first();
        let turns = next.is_some_and(|next| next.rtl != letter.rtl);
        let elsewhere = turns || (line.wraps && byte == line.bytes.end);
        VisualCaret {
            byte,
            affinity: if elsewhere {
                VisualAffinity::Upstream
            } else {
                VisualAffinity::Downstream
            },
        }
    }

    /// How far across a caret stands.
    pub(super) fn edge(&self, caret: VisualCaret) -> Option<f32> {
        let after = self
            .letters
            .partition_point(|letter| letter.bytes.start < caret.byte);
        let (before, after) = self.letters.split_at(after);
        let before = before
            .last()
            .filter(|letter| letter.bytes.end == caret.byte);
        let after = after
            .first()
            .filter(|letter| letter.bytes.start == caret.byte);
        let ends = before.map(|letter| letter.edges().1);
        let starts = after.map(|letter| letter.edges().0);
        match caret.affinity {
            VisualAffinity::Upstream => ends.or(starts),
            VisualAffinity::Downstream => starts.or(ends),
        }
        .or_else(|| Some(self.line_of(caret)?.rect.x))
    }

    /// One place to the right or left, and at the end of a line on to the next.
    fn stepped(&self, caret: VisualCaret, right: bool) -> VisualCaret {
        let (Some(line), Some(x)) = (self.line_of(caret), self.edge(caret)) else {
            return caret;
        };
        let far = |letter: &Letter| {
            if right {
                letter.rect.x + letter.rect.width - x
            } else {
                x - letter.rect.x
            }
        };
        let letters = self.graphemes(&line).into_iter();
        let next = letters
            .filter(|letter| letter.rect.width > SAME_PLACE && far(letter) > SAME_PLACE)
            .min_by(|a, b| far(a).total_cmp(&far(b)));
        if let Some(letter) = next {
            return self.at_side(&line, &letter, right);
        }
        let onward = right != self.reads_right_to_left();
        match self.beside(&line, onward) {
            Some(line) if onward => line.start(),
            Some(line) => line.end(),
            None => caret,
        }
    }
}
