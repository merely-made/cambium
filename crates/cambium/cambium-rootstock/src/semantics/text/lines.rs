use super::shapes::Shape;
use accesskit::NodeId as A11yNodeId;
use genet_text::{BoundaryKind, segments};

/// AccessKit counts the characters of a run, and the bytes of a character, in one byte.
const LIMIT: usize = u8::MAX as usize;

/// Up to 255 characters of one line.
#[derive(Debug, Default)]
pub(super) struct Part {
    pub lengths: Vec<u8>,
    pub words: Vec<u8>,
    pub bytes: usize,
    /// Where it is painted, if that is on the screen or near it.
    pub shapes: Vec<Shape>,
    pub ids: Vec<A11yNodeId>,
    pub links: Vec<Links>,
    pub stale: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Links {
    pub previous: Option<A11yNodeId>,
    pub next: Option<A11yNodeId>,
}

/// The text up to and including a line break. The last line has none.
#[derive(Debug)]
pub(super) struct Line {
    pub serial: u64,
    pub bytes: usize,
    pub parts: Vec<Part>,
}

impl Part {
    fn new() -> Self {
        Self {
            stale: true,
            ..Self::default()
        }
    }

    pub fn shape(&mut self, shapes: Vec<Shape>) {
        if self.shapes != shapes {
            (self.shapes, self.stale) = (shapes, true);
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Lines {
    value: String,
    lines: Vec<Line>,
}

impl Lines {
    pub fn iter(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Line> {
        self.lines.iter_mut()
    }

    /// Every part with the byte it starts at.
    pub fn parts_mut(&mut self) -> impl Iterator<Item = (usize, &mut Part)> {
        let mut end = 0;
        self.lines
            .iter_mut()
            .flat_map(|line| &mut line.parts)
            .map(move |part| {
                let start = end;
                end += part.bytes;
                (start, part)
            })
    }

    /// Takes the new text and keeps the lines an edit did not reach. Returns whether it changed.
    pub fn set(&mut self, value: &str, mut serial: impl FnMut() -> u64) -> bool {
        if self.value == value && !self.lines.is_empty() {
            return false;
        }
        let (old, new) = (self.value.as_bytes(), value.as_bytes());
        let head = common(old.iter(), new.iter());
        let tail = common(old[head..].iter().rev(), new[head..].iter().rev());
        let (mut front, mut front_bytes) = (0, 0);
        for line in &self.lines {
            let end = front_bytes + line.bytes;
            if end > head || front + 1 == self.lines.len() {
                break;
            }
            (front, front_bytes) = (front + 1, end);
        }
        let (mut back, mut back_bytes) = (0, 0);
        for line in self.lines[front..].iter().rev() {
            if back_bytes + line.bytes >= tail {
                break;
            }
            (back, back_bytes) = (back + 1, back_bytes + line.bytes);
        }
        let middle = &value[front_bytes..value.len() - back_bytes];
        let mut texts: Vec<_> = middle.split_inclusive('\n').collect();
        if back == 0 && !texts.last().is_some_and(|last| !last.ends_with('\n')) {
            texts.push("");
        }
        let end = self.lines.len() - back;
        let mut serials = self.lines[front..end].iter().map(|line| line.serial);
        let fresh: Vec<_> = texts
            .into_iter()
            .map(|text| Line {
                serial: serials.next().unwrap_or_else(&mut serial),
                bytes: text.len(),
                parts: split(text),
            })
            .collect();
        self.lines.splice(front..end, fresh);
        self.value.clear();
        self.value.push_str(value);
        true
    }
}

fn common<'a>(a: impl Iterator<Item = &'a u8>, b: impl Iterator<Item = &'a u8>) -> usize {
    a.zip(b).take_while(|(a, b)| a == b).count()
}

fn split(line: &str) -> Vec<Part> {
    let mut words = cambium::word_ranges(line).map(|word| word.start).peekable();
    let mut parts = Vec::new();
    let mut part = Part::new();
    let mut at = 0;
    for grapheme in segments(line, BoundaryKind::ExtendedGrapheme) {
        for bytes in pieces(grapheme.text) {
            if part.lengths.len() == LIMIT {
                parts.push(std::mem::replace(&mut part, Part::new()));
            }
            while words.next_if(|word| *word < at).is_some() {}
            if words.next_if_eq(&at).is_some() {
                part.words.push(part.lengths.len() as u8);
            }
            part.lengths.push(bytes as u8);
            part.bytes += bytes;
            at += bytes;
        }
    }
    parts.push(part);
    parts
}

fn pieces(grapheme: &str) -> Vec<usize> {
    if grapheme.len() <= LIMIT {
        return vec![grapheme.len()];
    }
    let mut pieces = vec![0];
    for character in grapheme.chars() {
        let last = pieces.last_mut().expect("starts with one");
        if *last + character.len_utf8() > LIMIT {
            pieces.push(character.len_utf8());
        } else {
            *last += character.len_utf8();
        }
    }
    pieces
}

#[cfg(test)]
mod tests;
