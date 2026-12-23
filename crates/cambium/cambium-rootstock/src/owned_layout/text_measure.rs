use super::*;
use cambium::TRANSIENT_ATTRIBUTE;
use genet_livery::TextRect;
use std::ops::Range;

/// The text under an element and the text nodes that paint it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LaidText<'a> {
    parts: Vec<(NodeId, usize, &'a str)>,
    len: usize,
}

impl<'a> LaidText<'a> {
    pub fn of<D: LayoutDom<NodeId = NodeId>>(dom: &'a D, node: NodeId) -> Self {
        let mut text = Self::default();
        walk(dom, node, &mut |node| text.push(dom, node));
        text
    }

    /// The part of `value` that `field` shows, addressed by bytes of `value`. Text being composed
    /// stands in for whatever it replaces, so that stretch is left out.
    pub fn committed<D: LayoutDom<NodeId = NodeId>>(
        dom: &'a D,
        field: NodeId,
        value: &str,
    ) -> Option<Self> {
        let (mut front, mut back) = (Self::default(), Self::default());
        let mut passed = false;
        let mut pending = vec![field];
        while let Some(node) = pending.pop() {
            if is_transient(dom, node) {
                passed = true;
                continue;
            }
            if passed { &mut back } else { &mut front }.push(dom, node);
            let start = pending.len();
            pending.extend(dom.dom_children(node));
            pending[start..].reverse();
        }
        let gap = value.len().checked_sub(front.len + back.len)?;
        for (_, start, _) in &mut back.parts {
            *start += front.len + gap;
        }
        front.parts.append(&mut back.parts);
        front.len = value.len();
        let reads = |start: usize, text: &str| value.get(start..start + text.len()) == Some(text);
        front
            .parts
            .iter()
            .all(|(_, start, text)| reads(*start, text))
            .then_some(front)
    }

    /// Whether the screen shows this text, and not another as after `text-transform` or where white
    /// space collapses.
    pub fn is_shown(&self, layout: &OwnedLayout) -> bool {
        self.parts.iter().all(|(node, _, text)| {
            let shown = layout.fragments.shown_text(*node);
            shown.is_some_and(|shown| reads_the_same(shown, text))
        })
    }

    fn push<D: LayoutDom<NodeId = NodeId>>(&mut self, dom: &'a D, node: NodeId) {
        if let Some(text) = dom.text(node).filter(|text| !text.is_empty()) {
            self.parts.push((node, self.len, text));
            self.len += text.len();
        }
    }

    /// Every text node with the byte it starts at.
    pub fn parts(&self) -> impl Iterator<Item = (NodeId, usize, &'a str)> {
        self.parts.iter().copied()
    }

    /// The line breaks that follow each other before and after a byte.
    pub fn breaks_around(&self, byte: usize) -> Range<usize> {
        let (mut start, mut end) = (byte, byte);
        while self.previous(start).is_some_and(breaks_line) {
            start -= 1;
        }
        while self.next(end).is_some_and(breaks_line) {
            end += 1;
        }
        start..end
    }

    /// The text node that holds the byte at `byte`, with where it starts.
    pub fn part(&self, byte: usize) -> Option<(NodeId, usize, &'a str)> {
        let after = self.parts.partition_point(|(_, start, _)| *start <= byte);
        let part = self.parts[after.checked_sub(1)?];
        (byte < part.1 + part.2.len()).then_some(part)
    }

    fn next(&self, byte: usize) -> Option<char> {
        let (_, start, text) = self.part(byte)?;
        text.get(byte - start..)?.chars().next()
    }

    fn previous(&self, byte: usize) -> Option<char> {
        let (_, start, text) = self.part(byte.checked_sub(1)?)?;
        text.get(..byte - start)?.chars().next_back()
    }
}

fn is_transient<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> bool {
    dom.kind(node) == NodeKind::Element
        && dom
            .attributes(node)
            .any(|attribute| &*attribute.name.local == TRANSIENT_ATTRIBUTE)
}

pub(crate) const LINE_BREAKS: [char; 2] = ['\n', '\r'];

fn breaks_line(character: char) -> bool {
    LINE_BREAKS.contains(&character)
}

/// Whether two texts differ in their kinds of white space at most.
fn reads_the_same(a: &str, b: &str) -> bool {
    let same = |a: u8, b: u8| a == b || (a.is_ascii_whitespace() && b.is_ascii_whitespace());
    a.len() == b.len() && a.bytes().zip(b.bytes()).all(|(a, b)| same(a, b))
}

/// Whether a character can only be read from right to left: Unicode's default for these blocks.
fn reads_right_to_left(character: char) -> bool {
    matches!(character as u32,
        0x0590..=0x08FF
        | 0xFB1D..=0xFDFF
        | 0xFE70..=0xFEFF
        | 0x1_0800..=0x1_0FFF
        | 0x1_E800..=0x1_EFFF)
}

/// Whether two boxes share at least half their height.
pub(crate) fn on_one_line(a: TextRect, b: TextRect) -> bool {
    let shared = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    shared * 2.0 >= a.height.min(b.height)
}

impl OwnedLayout {
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// Where `field` starts in the document, and the part of its content on screen relative to that.
    pub(crate) fn content_on_screen<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        field: NodeId,
    ) -> Option<((f32, f32), [f32; 4])> {
        let fragment = self.fragments.get(field)?;
        let mut screen = self.visible_rect(dom, field)?;
        if let Some(clip) = self.content_clip(dom, field) {
            screen = intersect(screen, clip)?;
        }
        let (scroll_x, scroll_y) = self.content_scroll(dom, field);
        let (left, top) = (
            screen.0 + scroll_x - fragment.x,
            screen.1 + scroll_y - fragment.y,
        );
        Some((
            (fragment.x, fragment.y),
            [left, top, left + screen.2, top + screen.3],
        ))
    }

    /// The boxes that paint `bytes`, in document coordinates, one for each stretch without a gap.
    /// None when the screen shows other text there, as after `text-transform` or collapsed space.
    pub(crate) fn text_boxes(
        &self,
        text: &LaidText<'_>,
        bytes: Range<usize>,
    ) -> Option<Vec<TextRect>> {
        let mut boxes = Vec::new();
        for (node, start, part) in &text.parts {
            let from = bytes.start.max(*start) - start;
            let to = bytes.end.min(start + part.len()).saturating_sub(*start);
            if from >= to {
                continue;
            }
            let Some(shown) = self.fragments.text_selection(TextRange {
                anchor_node: *node,
                anchor_offset: from,
                focus_node: *node,
                focus_offset: to,
            }) else {
                continue;
            };
            if !reads_the_same(&shown.text, part.get(from..to)?) {
                return None;
            }
            boxes.extend(shown.rects);
        }
        Some(boxes)
    }

    /// Where a caret stands in document coordinates. Between two painted lines it belongs to the
    /// second, unless `upstream` asks for the first.
    pub(crate) fn caret_box(
        &self,
        field: NodeId,
        text: &LaidText<'_>,
        byte: usize,
        upstream: bool,
    ) -> Option<TextRect> {
        let shown = |character: Option<char>| character.filter(|c| !breaks_line(*c));
        let ending = || {
            let (node, start, _) = text.part(byte.checked_sub(1)?)?;
            self.fragments.caret_rect(node, byte - start)
        };
        let starting = || {
            let (node, start, _) = text.part(byte)?;
            self.fragments.caret_rect(node, byte - start)
        };
        match (shown(text.previous(byte)), shown(text.next(byte))) {
            (None, None) => None,
            (Some(_), None) => ending(),
            (Some(_), Some(_)) if upstream => ending(),
            // The engine may answer with the end of the letter before, on the line above.
            (_, Some(next)) => starting().map(|here| {
                match self
                    .text_boxes(text, byte..byte + next.len_utf8())
                    .and_then(|boxes| boxes.first().copied())
                {
                    Some(letter) if !on_one_line(here, letter) => TextRect {
                        x: if reads_right_to_left(next)
                            || (self.right_to_left(field) && !next.is_alphanumeric())
                        {
                            letter.x + letter.width - here.width
                        } else {
                            letter.x
                        },
                        width: here.width,
                        ..letter
                    },
                    _ => here,
                }
            }),
        }
        .or_else(|| {
            let breaks = text.breaks_around(byte);
            let letter = |bytes| self.text_boxes(text, bytes)?.first().copied();
            let (start, end) = (breaks.start, breaks.end);
            let above = text
                .previous(start)
                .and_then(|character| letter(start - character.len_utf8()..start));
            let below = text
                .next(end)
                .and_then(|character| letter(end..end + character.len_utf8()));
            Some(self.blank_lines(field, breaks, above, below)?.at(byte))
        })
    }

    fn right_to_left(&self, node: NodeId) -> bool {
        self.styles
            .computed_style(node, "direction")
            .is_some_and(|direction| direction == "rtl")
    }

    fn line_height(&self, node: NodeId) -> Option<f32> {
        let value = self.styles.computed_style(node, "line-height")?;
        match value.strip_suffix("px") {
            Some(pixels) => pixels.trim().parse().ok(),
            None => Some(value.parse::<f32>().ok()? * computed_px(&self.styles, node, "font-size")),
        }
    }

    /// Empty lines paint nothing, so their places follow from the letters around a stretch of line
    /// breaks.
    pub(crate) fn blank_lines(
        &self,
        field: NodeId,
        breaks: Range<usize>,
        above: Option<TextRect>,
        below: Option<TextRect>,
    ) -> Option<BlankLines> {
        let fragment = self.fragments.get(field)?;
        let px = |property| computed_px(&self.styles, field, property);
        let left = fragment.x + px("border-left-width") + px("padding-left");
        let right = fragment.x + fragment.width - px("border-right-width") - px("padding-right");
        let top = fragment.y + px("border-top-width") + px("padding-top");

        // The first break ends the line above, and the last starts the line below.
        let start = breaks.start + usize::from(above.is_some());
        let end = breaks.end + usize::from(below.is_none());
        let y = above.map_or(top, |above| above.y + above.height);
        let height = match below {
            Some(below) if start < end && below.y > y => (below.y - y) / (end - start) as f32,
            _ => self
                .line_height(field)
                .or(above.map(|above| above.height))
                .unwrap_or(px("font-size") * 1.2),
        };
        let align = self.styles.computed_style(field, "text-align");
        let rtl = self.right_to_left(field);
        let x = match (align.as_deref(), rtl) {
            (Some("center"), _) => (left + right) / 2.0,
            (Some("right"), _) | (Some("end"), false) | (None | Some("start"), true) => {
                (right - 1.0).max(left)
            },
            _ => left,
        };
        Some(BlankLines {
            bytes: start..end,
            first: TextRect {
                x,
                y,
                width: 1.0,
                height,
            },
            rtl,
        })
    }
}

/// Lines without a letter on them that follow each other.
#[derive(Clone, Debug)]
pub(crate) struct BlankLines {
    /// Where they start in the text, one byte each.
    pub bytes: Range<usize>,
    first: TextRect,
    pub rtl: bool,
}

impl BlankLines {
    pub fn at(&self, byte: usize) -> TextRect {
        let nth = byte.saturating_sub(self.bytes.start);
        TextRect {
            y: self.first.y + nth as f32 * self.first.height,
            ..self.first
        }
    }
}
