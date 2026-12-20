use std::cmp::Reverse;
use std::ops::Range;

use crate::{FieldChild, Keyed, StyleRange, el};

pub const FOLD_MARKER_CLASS: &str = "fold-marker";

pub const FOLD_ROW_CLASS: &str = "fold-row";

pub const FOLD_GUTTER_CLASS: &str = "fold-gutter";

pub const FOLD_LINE_CLASS: &str = "fold-line";

pub const FOLD_ROWS_CSS: &str = "\
    .fold-row { display: flex; align-items: flex-start; } \
    .fold-gutter { flex: none; width: 1.5em; } \
    .fold-line { flex: 1 1 0px; min-width: 0; white-space: pre-wrap; overflow-wrap: anywhere; }";

pub const FOLD_MARKER_ACCESSIBLE_LABEL: &str = "Folded content";

pub type FoldRange = Range<usize>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FoldProjectionSegment {
    Source(Range<usize>),
    FoldMarker(Range<usize>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FoldProjectionError {
    SourceLengthMismatch { expected: usize, actual: usize },
    InvalidFoldRange(FoldRange),
    CrossingFoldRanges { first: FoldRange, second: FoldRange },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldProjectionLine {
    pub start: usize,
    pub number: usize,
    pub segments: Vec<FoldProjectionSegment>,
    pub line_break: Option<Range<usize>>,
}

impl FoldProjectionLine {
    fn starting(start: usize, number: usize) -> Self {
        Self {
            start,
            number,
            segments: Vec::new(),
            line_break: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FoldProjection<'source> {
    source: &'source str,
    segments: Vec<FoldProjectionSegment>,
    styles: Vec<StyleRange>,
}

pub fn fold_projection<'source>(
    source: &'source str,
    expected_source_len: usize,
    folds: &[FoldRange],
    styles: &[StyleRange],
) -> Result<FoldProjection<'source>, FoldProjectionError> {
    if expected_source_len != source.len() {
        return Err(FoldProjectionError::SourceLengthMismatch {
            expected: expected_source_len,
            actual: source.len(),
        });
    }

    let folds = normalize_folds(source, folds)?;
    let mut segments = Vec::with_capacity(folds.len() * 2 + 1);
    let mut cursor = 0;
    for fold in folds {
        if cursor < fold.start {
            segments.push(FoldProjectionSegment::Source(cursor..fold.start));
        }
        segments.push(FoldProjectionSegment::FoldMarker(fold.clone()));
        cursor = fold.end;
    }
    if cursor < source.len() {
        segments.push(FoldProjectionSegment::Source(cursor..source.len()));
    }

    Ok(FoldProjection {
        source,
        segments,
        styles: styles.to_vec(),
    })
}

impl<'source> FoldProjection<'source> {
    pub fn source(&self) -> &'source str {
        self.source
    }

    pub fn segments(&self) -> &[FoldProjectionSegment] {
        &self.segments
    }

    pub fn visible_text(&self) -> String {
        self.segments
            .iter()
            .map(|segment| match segment {
                FoldProjectionSegment::Source(range) => &self.source[range.clone()],
                FoldProjectionSegment::FoldMarker(_) => "…",
            })
            .collect()
    }

    pub fn field_children<State: 'static, Action: 'static>(
        &self,
    ) -> Vec<FieldChild<State, Action>> {
        let mut children = Vec::new();
        for segment in &self.segments {
            self.emit_segment(&mut children, segment);
        }
        children
    }

    pub fn lines(&self) -> Vec<FoldProjectionLine> {
        let mut lines = Vec::new();
        let mut open: Option<FoldProjectionLine> = None;
        let mut breaks = 0;
        for segment in &self.segments {
            match segment {
                FoldProjectionSegment::FoldMarker(range) => {
                    open.get_or_insert_with(|| {
                        FoldProjectionLine::starting(range.start, breaks + 1)
                    })
                    .segments
                    .push(segment.clone());
                    breaks += self.source[range.clone()].matches('\n').count();
                },
                FoldProjectionSegment::Source(range) => {
                    let mut cursor = range.start;
                    for (offset, _) in self.source[range.clone()].match_indices('\n') {
                        let at = range.start + offset;
                        let line = open.get_or_insert_with(|| {
                            FoldProjectionLine::starting(cursor, breaks + 1)
                        });
                        let text_end = if at > cursor && self.source.as_bytes()[at - 1] == b'\r' {
                            at - 1
                        } else {
                            at
                        };
                        if cursor < text_end {
                            line.segments
                                .push(FoldProjectionSegment::Source(cursor..text_end));
                        }
                        line.line_break = Some(text_end..at + 1);
                        lines.extend(open.take());
                        breaks += 1;
                        cursor = at + 1;
                    }
                    if cursor < range.end {
                        open.get_or_insert_with(|| {
                            FoldProjectionLine::starting(cursor, breaks + 1)
                        })
                        .segments
                        .push(FoldProjectionSegment::Source(cursor..range.end));
                    }
                },
            }
        }
        lines.extend(open);
        lines
    }

    pub fn rows<State: 'static, Action: 'static>(
        &self,
        mut gutter: impl FnMut(&FoldProjectionLine) -> Vec<FieldChild<State, Action>>,
    ) -> Keyed<usize, FieldChild<State, Action>> {
        self.lines()
            .into_iter()
            .map(|line| {
                let mut text = Vec::new();
                for segment in &line.segments {
                    self.emit_segment(&mut text, segment);
                }
                if line.line_break.is_some() {
                    text.push(Box::new("\n".to_owned()) as FieldChild<State, Action>);
                }
                let row: FieldChild<State, Action> = Box::new(
                    el::<_, State, Action>(
                        "div",
                        (
                            el::<_, State, Action>("span", gutter(&line))
                                .attr("class", FOLD_GUTTER_CLASS),
                            el::<_, State, Action>("span", text).attr("class", FOLD_LINE_CLASS),
                        ),
                    )
                    .attr("class", FOLD_ROW_CLASS)
                    .attr("data-line", line.number.to_string()),
                );
                (line.start, row)
            })
            .collect()
    }

    fn emit_segment<State: 'static, Action: 'static>(
        &self,
        children: &mut Vec<FieldChild<State, Action>>,
        segment: &FoldProjectionSegment,
    ) {
        match segment {
            FoldProjectionSegment::Source(range) => {
                emit_source(children, self.source, range.clone(), &self.styles);
            },
            FoldProjectionSegment::FoldMarker(_) => children.push(Box::new(
                el::<_, State, Action>("span", "…")
                    .attr("class", FOLD_MARKER_CLASS)
                    .attr("role", "note")
                    .attr("aria-label", FOLD_MARKER_ACCESSIBLE_LABEL),
            )),
        }
    }
}

fn normalize_folds(
    source: &str,
    folds: &[FoldRange],
) -> Result<Vec<FoldRange>, FoldProjectionError> {
    let mut ordered = folds.to_vec();
    for fold in &ordered {
        if fold.start >= fold.end
            || fold.end > source.len()
            || !source.is_char_boundary(fold.start)
            || !source.is_char_boundary(fold.end)
        {
            return Err(FoldProjectionError::InvalidFoldRange(fold.clone()));
        }
    }
    ordered.sort_by_key(|range| (range.start, Reverse(range.end)));

    let mut normalized: Vec<FoldRange> = Vec::with_capacity(ordered.len());
    for fold in ordered {
        if let Some(outer) = normalized.last() {
            if fold.start < outer.end {
                if fold.end <= outer.end {
                    continue;
                }
                return Err(FoldProjectionError::CrossingFoldRanges {
                    first: outer.clone(),
                    second: fold,
                });
            }
        }
        normalized.push(fold);
    }
    Ok(normalized)
}

fn valid_style(source: &str, style: &StyleRange) -> bool {
    style.range.start < style.range.end
        && style.range.end <= source.len()
        && source.is_char_boundary(style.range.start)
        && source.is_char_boundary(style.range.end)
}

fn emit_source<State: 'static, Action: 'static>(
    children: &mut Vec<FieldChild<State, Action>>,
    source: &str,
    visible: Range<usize>,
    styles: &[StyleRange],
) {
    let mut boundaries = vec![visible.start, visible.end];
    for style in styles.iter().filter(|style| valid_style(source, style)) {
        let start = style.range.start.max(visible.start);
        let end = style.range.end.min(visible.end);
        if start < end {
            boundaries.push(start);
            boundaries.push(end);
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();

    let mut previous: Option<(Range<usize>, Option<&str>)> = None;
    for pair in boundaries.windows(2) {
        let range = pair[0]..pair[1];
        let class = styles
            .iter()
            .filter(|style| {
                valid_style(source, style)
                    && style.range.start <= range.start
                    && range.end <= style.range.end
            })
            .min_by_key(|style| style.range.end - style.range.start)
            .map(|style| style.class.as_str());
        match &mut previous {
            Some((previous_range, previous_class)) if *previous_class == class => {
                previous_range.end = range.end;
            },
            Some(_) => {
                emit_piece(
                    children,
                    source,
                    previous.take().expect("previous run exists"),
                );
                previous = Some((range, class));
            },
            None => previous = Some((range, class)),
        }
    }
    if let Some(run) = previous {
        emit_piece(children, source, run);
    }
}

fn emit_piece<State: 'static, Action: 'static>(
    children: &mut Vec<FieldChild<State, Action>>,
    source: &str,
    (range, class): (Range<usize>, Option<&str>),
) {
    let text = source[range].to_owned();
    match class {
        Some(class) => children.push(Box::new(
            el::<_, State, Action>("span", text).attr("class", class.to_owned()),
        )),
        None => children.push(Box::new(text)),
    }
}

#[cfg(test)]
#[path = "fold_projection/tests.rs"]
mod tests;
