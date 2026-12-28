use super::*;
use cambium::TRANSIENT_ATTRIBUTE;
use genet_livery::TextRect;
use std::ops::Range;

/// The styles and boxes that text is painted by: the latest ones, or those still on the screen.
#[derive(Clone, Copy)]
pub(crate) struct TextPlane<'a> {
    pub styles: &'a StylePlane<NodeId>,
    pub fragments: &'a LiveryLayout<NodeId>,
}

/// How wide a caret is before a host gives it its width.
const CARET: f32 = 1.0;

/// A character, or a part of one, and its box in the document.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Letter {
    pub bytes: Range<usize>,
    pub rect: TextRect,
    pub rtl: bool,
}

impl Letter {
    /// How far across it starts and ends, in the direction it is read.
    pub fn edges(&self) -> (f32, f32) {
        let (left, right) = (self.rect.x, self.rect.x + self.rect.width);
        if self.rtl {
            (right, left)
        } else {
            (left, right)
        }
    }
}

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
    pub fn is_shown(&self, plane: TextPlane<'_>) -> bool {
        self.parts.iter().all(|(node, _, text)| {
            let shown = plane.fragments.shown_text(*node);
            shown.is_some_and(|shown| reads_the_same(shown, text))
        })
    }

    fn push<D: LayoutDom<NodeId = NodeId>>(&mut self, dom: &'a D, node: NodeId) {
        if let Some(text) = dom.text(node).filter(|text| !text.is_empty()) {
            self.parts.push((node, self.len, text));
            self.len += text.len();
        }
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

/// Whether two boxes share at least half their height.
pub(crate) fn on_one_line(a: TextRect, b: TextRect) -> bool {
    let shared = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    shared * 2.0 >= a.height.min(b.height)
}

pub(crate) fn union(a: TextRect, b: TextRect) -> TextRect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    TextRect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

impl OwnedLayout {
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn text_plane(&self) -> TextPlane<'_> {
        TextPlane {
            styles: &self.styles,
            fragments: &self.fragments,
        }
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
}

impl TextPlane<'_> {
    /// The letters of several texts in byte order, without the line breaks. Carets and
    /// accessibility follow selection lines even when the font extends outside a line.
    pub fn letters(self, texts: &[&LaidText<'_>]) -> Vec<Vec<Letter>> {
        let mut letters = vec![Vec::new(); texts.len()];
        let mut owners = HashMap::new();
        for (nth, text) in texts.iter().enumerate() {
            for (node, start, part) in &text.parts {
                owners.insert(*node, (nth, *start, *part));
            }
        }
        if owners.is_empty() {
            return letters;
        }
        let mut last = None;
        for cluster in self.fragments.selection_clusters() {
            let owner = match last {
                Some((node, owner)) if node == cluster.node => owner,
                _ => owners.get(&cluster.node).copied(),
            };
            last = Some((cluster.node, owner));
            let Some((nth, start, text)) = owner else {
                continue;
            };
            if !text[cluster.range.clone()].starts_with(LINE_BREAKS) {
                letters[nth].push(Letter {
                    bytes: start + cluster.range.start..start + cluster.range.end,
                    rect: cluster.rect,
                    rtl: cluster.rtl,
                });
            }
        }
        for letters in &mut letters {
            letters.sort_by_key(|letter| letter.bytes.start);
        }
        letters
    }

    /// The boxes that paint `bytes`, in document coordinates, one for each stretch without a gap.
    /// None when the screen shows other text there, as after `text-transform` or collapsed space.
    #[cfg(test)]
    pub fn text_boxes(self, text: &LaidText<'_>, bytes: Range<usize>) -> Option<Vec<TextRect>> {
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

    /// The letters that meet at a byte, without line breaks. None for one that is not shown as it
    /// is written.
    fn letters_at(self, text: &LaidText<'_>, byte: usize) -> [Option<Letter>; 2] {
        let holder = |at: Option<usize>, character: Option<char>| {
            character.filter(|character| !breaks_line(*character))?;
            let (node, start, part) = text.part(at?)?;
            let shown = self.fragments.shown_text(node)?;
            reads_the_same(shown, part).then_some((node, start))
        };
        let before = holder(byte.checked_sub(1), text.previous(byte));
        let after = holder(Some(byte), text.next(byte));
        let mut found = [None, None];
        for cluster in self.fragments.selection_clusters() {
            let bytes = |start: usize| start + cluster.range.start..start + cluster.range.end;
            let letter = |start| Letter {
                bytes: bytes(start),
                rect: cluster.rect,
                rtl: cluster.rtl,
            };
            if let Some((_, start)) = before.filter(|(node, _)| *node == cluster.node)
                && bytes(start).end == byte
            {
                found[0] = Some(letter(start));
            }
            if let Some((_, start)) = after.filter(|(node, _)| *node == cluster.node)
                && bytes(start).start == byte
            {
                found[1] = Some(letter(start));
            }
            if found[0].is_some() == before.is_some() && found[1].is_some() == after.is_some() {
                break;
            }
        }
        found
    }

    /// Where a caret stands in document coordinates. Between two letters that stand apart it
    /// belongs to the second, unless `upstream` asks for the first.
    pub fn caret_box(
        self,
        field: NodeId,
        text: &LaidText<'_>,
        byte: usize,
        upstream: bool,
    ) -> Option<TextRect> {
        let shown = |character: Option<char>| character.filter(|c| !breaks_line(*c));
        let (previous, next) = (shown(text.previous(byte)), shown(text.next(byte)));
        if previous.is_none() && next.is_none() {
            let breaks = text.breaks_around(byte);
            let [above, _] = self.letters_at(text, breaks.start);
            let [_, below] = self.letters_at(text, breaks.end);
            let rect = |letter: Letter| letter.rect;
            let lines = self.blank_lines(field, breaks, above.map(rect), below.map(rect))?;
            return Some(lines.at(byte));
        }
        let ending = previous.is_some() && (upstream || next.is_none());
        let letter = {
            let [before, after] = self.letters_at(text, byte);
            if ending { before } else { after }
        };
        let Some(letter) = letter else {
            let (node, start, _) = text.part(if ending { byte - 1 } else { byte })?;
            return self.fragments.caret_rect(node, byte - start);
        };
        let (starts, ends) = letter.edges();
        let mut x = if ending { ends } else { starts };
        if letter.rtl && !ending {
            x -= CARET;
        }
        if ending && previous.is_some_and(char::is_whitespace) && self.wraps(field) {
            // White space at the end of a wrapped line hangs over the edge.
            let (left, right) = self.content_sides(field)?;
            x = x.min(right - CARET).max(left);
        }
        Some(TextRect {
            x,
            width: CARET,
            ..letter.rect
        })
    }

    fn wraps(self, field: NodeId) -> bool {
        self.styles
            .computed_style(field, "text-wrap-mode")
            .is_none_or(|mode| mode != "nowrap")
    }

    fn content_sides(self, field: NodeId) -> Option<(f32, f32)> {
        let fragment = self.fragments.get(field)?;
        let px = |property| computed_px(self.styles, field, property);
        let left = px("border-left-width") + px("padding-left");
        let right = px("border-right-width") + px("padding-right");
        Some((fragment.x + left, fragment.x + fragment.width - right))
    }

    pub fn right_to_left(self, node: NodeId) -> bool {
        self.styles
            .computed_style(node, "direction")
            .is_some_and(|direction| direction == "rtl")
    }

    fn line_height(self, node: NodeId) -> Option<f32> {
        let value = self.styles.computed_style(node, "line-height")?;
        match value.strip_suffix("px") {
            Some(pixels) => pixels.trim().parse().ok(),
            None => Some(value.parse::<f32>().ok()? * computed_px(self.styles, node, "font-size")),
        }
    }

    /// Empty lines paint nothing, so their places follow from the letters around a stretch of line
    /// breaks.
    pub fn blank_lines(
        self,
        field: NodeId,
        breaks: Range<usize>,
        above: Option<TextRect>,
        below: Option<TextRect>,
    ) -> Option<BlankLines> {
        let fragment = self.fragments.get(field)?;
        let (left, right) = self.content_sides(field)?;
        let px = |property| computed_px(self.styles, field, property);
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
                (right - CARET).max(left)
            },
            _ => left,
        };
        Some(BlankLines {
            bytes: start..end,
            first: TextRect {
                x,
                y,
                width: CARET,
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
