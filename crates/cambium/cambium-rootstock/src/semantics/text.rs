//! Publishes the text of fields as AccessKit text runs, so it can be read, located and selected.
use super::{SemanticChanges, SemanticProjection, derived_id};
use crate::document_projection::{FieldMarker, PaintedFacts};
use crate::owned_layout::on_one_line;
use crate::{NodeId, OwnedLayout};
use accesskit::{
    Node, NodeId as A11yNodeId, Rect, Role, TextAlign, TextDirection, TextPosition, TextSelection,
};
use cambium::{CaretAffinity, CaretPosition, CaretSelection};
use layout_dom_api::LayoutDom;
use lines::{Line, Lines, Links, Part};
use measure::{Painted, Seen};
use shapes::Shape;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
pub(crate) use style::TextStyle;

mod lines;
mod measure;
mod shapes;
mod style;

/// What the focused field has selected, in bytes of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FieldSelection {
    pub field: NodeId,
    pub selection: CaretSelection,
}

/// The text runs of every field in a window, kept between publications.
#[derive(Debug, Default)]
pub(crate) struct TextRuns {
    fields: HashMap<A11yNodeId, Field>,
    serial: u64,
}

pub(crate) struct Page<'a, D> {
    pub dom: &'a D,
    pub layout: &'a OwnedLayout,
    pub facts: &'a PaintedFacts<'a>,
    pub selection: Option<FieldSelection>,
}

/// The tree the runs go into. Without `changes` every node in it is new.
pub(crate) struct Tree<'a> {
    pub projection: &'a mut SemanticProjection,
    pub index: &'a mut HashMap<A11yNodeId, usize>,
    pub changes: Option<&'a mut SemanticChanges>,
}

impl Tree<'_> {
    fn node(&mut self, id: A11yNodeId) -> Option<&mut Node> {
        let at = *self.index.get(&id)?;
        Some(&mut self.projection.tree.nodes[at].1)
    }

    fn put(&mut self, field: NodeId, id: A11yNodeId, node: Node) {
        match self.index.get(&id) {
            Some(&at) => {
                self.projection.tree.nodes[at].1 = node;
                if let Some(changes) = &mut self.changes {
                    changes.changed.push(id);
                }
            },
            None => {
                self.index.insert(id, self.projection.tree.nodes.len());
                self.projection.tree.nodes.push((id, node));
                self.projection.text_runs.insert(id, field);
                if let Some(changes) = &mut self.changes {
                    changes.added.push(id);
                }
            },
        }
    }

    fn remove(&mut self, id: A11yNodeId) {
        let Some(at) = self.index.remove(&id) else {
            return;
        };
        let nodes = &mut self.projection.tree.nodes;
        nodes.swap_remove(at);
        if let Some((moved, _)) = nodes.get(at) {
            self.index.insert(*moved, at);
        }
        self.projection.text_runs.remove(&id);
        if let Some(changes) = &mut self.changes {
            changes.removed.push(id);
        }
    }
}

/// What a field's runs take from its style.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    style: Rc<TextStyle>,
    align: TextAlign,
    wraps: bool,
}

#[derive(Debug, Default)]
struct Field {
    lines: Lines,
    /// Where its text was last looked for.
    seen: Option<Seen>,
    look: Option<Look>,
    runs: Vec<A11yNodeId>,
}

impl TextRuns {
    pub fn sync<D: LayoutDom<NodeId = NodeId>>(&mut self, page: &Page<'_, D>, tree: &mut Tree<'_>) {
        let markers = &page.facts.markers;
        let mut ids: Vec<_> = markers.keys().map(|id| A11yNodeId(*id)).collect();
        ids.retain(|id| tree.node(*id).is_some_and(|node| !node.is_hidden()));
        for (_, field) in self.fields.extract_if(|id, _| !ids.contains(id)) {
            if tree.changes.is_some() {
                field.runs.into_iter().for_each(|run| tree.remove(run));
            }
        }
        let rebuilt = tree.changes.as_ref().map(|changes| {
            let rebuilt = changes.added.iter().chain(&changes.changed).copied();
            rebuilt.collect::<HashSet<_>>()
        });
        ids.sort_unstable();
        let mut read: Vec<_> = ids
            .iter()
            .map(|id| {
                let field = self.fields.entry(*id).or_default();
                field.read(page, &markers[&id.0], &mut self.serial)
            })
            .collect();
        let painted = read.iter_mut().filter_map(|(_, painted)| painted.as_mut());
        Painted::find_letters(page.layout, painted.collect());
        for (id, (edited, painted)) in ids.into_iter().zip(read) {
            let rebuilt = rebuilt.as_ref().is_none_or(|rebuilt| rebuilt.contains(&id));
            let field = self.fields.get_mut(&id).expect("every field was read");
            if let Some(painted) = painted {
                painted.measure(&mut field.lines);
            }
            field.sync(page, id, rebuilt, edited, tree);
        }
    }
}

impl Field {
    /// Takes the field's text. Returns whether it changed, and the text to measure if that or its
    /// place did.
    fn read<'a, D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        page: &Page<'a, D>,
        marker: &FieldMarker,
        serial: &mut u64,
    ) -> (bool, Option<Painted<'a, D>>) {
        let (dom, layout, node) = (page.dom, page.layout, marker.node);
        let edited = self.lines.set(&marker.value, || {
            *serial += 1;
            *serial
        });
        let seen = Seen::of(dom, layout, node);
        if !edited && seen == self.seen {
            return (false, None);
        }
        self.seen = seen;
        let painted = seen.and_then(|seen| Painted::new(dom, layout, node, &marker.value, seen));
        if painted.is_none() {
            let parts = self.lines.parts_mut();
            parts.for_each(|(_, part)| part.shape(Vec::new()));
        }
        (edited, painted)
    }

    fn sync<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        page: &Page<'_, D>,
        id: A11yNodeId,
        rebuilt: bool,
        edited: bool,
        tree: &mut Tree<'_>,
    ) {
        let marker = &page.facts.markers[&id.0];
        let (layout, node) = (page.layout, marker.node);
        let look = Look {
            style: Rc::new(TextStyle::of(layout, node)),
            align: style::alignment(layout, node),
            wraps: layout.computed_value(node, "text-wrap-mode").as_deref() != Some("nowrap"),
        };
        let restyled = self.look.as_ref() != Some(&look);
        let every = restyled || tree.changes.is_none();
        let mut moved = edited || tree.changes.is_none();
        let mut start = 0;
        for line in self.lines.iter_mut() {
            if every || line.parts.iter().any(|part| part.stale) {
                moved |= line.link(id, look.wraps);
                let mut at = start;
                for part in &mut line.parts {
                    let end = at + part.bytes;
                    if std::mem::take(&mut part.stale) || every {
                        let text = &marker.value[at..end];
                        for (run, access) in part.nodes(text, &look) {
                            tree.put(node, run, access);
                        }
                    }
                    at = end;
                }
            }
            start += line.bytes;
        }
        if moved {
            let runs: Vec<_> = self.lines.runs().collect();
            if tree.changes.is_some() {
                let kept: HashSet<_> = runs.iter().collect();
                for run in self.runs.iter().filter(|run| !kept.contains(run)) {
                    tree.remove(*run);
                }
            }
            moved = rebuilt || self.runs != runs;
            self.runs = runs;
        }
        let selection = page
            .selection
            .filter(|selection| selection.field == node)
            .map(|selection| TextSelection {
                anchor: self.position(selection.selection.anchor),
                focus: self.position(selection.selection.focus),
            });
        let access = tree.node(id).expect("the field is in the tree");
        let selected = access.text_selection() != selection.as_ref();
        if !(rebuilt || moved || restyled || selected) {
            return;
        }
        access.set_children(self.runs.clone());
        match selection {
            Some(selection) => access.set_text_selection(selection),
            None => access.clear_text_selection(),
        }
        if rebuilt || restyled {
            TextStyle::clear(access);
            look.style.write(&TextStyle::default(), access);
            access.set_text_align(look.align);
        }
        self.look = Some(look);
        if !rebuilt && let Some(changes) = &mut tree.changes {
            changes.changed.push(id);
        }
    }

    /// The run and character a caret stands at. Between two painted lines it belongs to the second,
    /// unless it is held to the first.
    fn position(&self, caret: CaretPosition) -> TextPosition {
        let mut line_start = 0;
        let mut last = None;
        for line in self.lines.iter() {
            let mut start = line_start;
            let mut before = None;
            for (id, lengths, shape) in line.parts.iter().flat_map(Part::runs) {
                let end = start
                    + lengths
                        .iter()
                        .map(|length| usize::from(*length))
                        .sum::<usize>();
                if caret.byte < end {
                    if caret.byte == start
                        && caret.affinity == CaretAffinity::Upstream
                        && let Some((position, above)) = before
                        && !joined(above, shape, true)
                    {
                        return position;
                    }
                    let mut at = start;
                    let index = lengths.iter().take_while(|length| {
                        at += usize::from(**length);
                        at <= caret.byte
                    });
                    return TextPosition {
                        node: id,
                        character_index: index.count(),
                    };
                }
                let position = TextPosition {
                    node: id,
                    character_index: lengths.len(),
                };
                (before, last) = (Some((position, shape)), Some(position));
                start = end;
            }
            line_start += line.bytes;
        }
        last.expect("a field has a run")
    }
}

/// Whether two runs that follow each other are painted on one line. Without places for both, text
/// that never wraps is.
fn joined(before: Option<&Shape>, after: Option<&Shape>, wraps: bool) -> bool {
    match (before, after) {
        (Some(before), Some(after)) => on_one_line(before.rect, after.rect),
        (None, None) => true,
        _ => !wraps,
    }
}

impl Lines {
    fn runs(&self) -> impl Iterator<Item = A11yNodeId> {
        self.iter()
            .flat_map(|line| &line.parts)
            .flat_map(|part| part.ids.iter().copied())
    }
}

impl Line {
    /// Names the runs of this line and links those painted beside each other. Returns whether the
    /// names changed.
    fn link(&mut self, field: A11yNodeId, wraps: bool) -> bool {
        let mut renamed = false;
        let mut runs = Vec::new();
        for (nth, part) in self.parts.iter_mut().enumerate() {
            let ids: Vec<_> = (0..part.shapes.len().max(1))
                .map(|run| run_id(field, self.serial, nth, run))
                .collect();
            if part.ids != ids {
                (part.ids, part.stale, renamed) = (ids, true, true);
            }
        }
        for part in &self.parts {
            runs.extend(part.runs().map(|(id, _, shape)| (id, shape)));
        }
        let mut links = vec![Links::default(); runs.len()];
        for at in 1..runs.len() {
            let ((before, above), (after, below)) = (runs[at - 1], runs[at]);
            if joined(above, below, wraps) {
                links[at - 1].next = Some(after);
                links[at].previous = Some(before);
            }
        }
        let mut links = links.into_iter();
        for part in &mut self.parts {
            let links: Vec<_> = links.by_ref().take(part.ids.len()).collect();
            if part.links != links {
                (part.links, part.stale) = (links, true);
            }
        }
        renamed
    }
}

impl Part {
    fn runs(&self) -> impl Iterator<Item = (A11yNodeId, &[u8], Option<&Shape>)> {
        self.ids.iter().enumerate().map(|(run, id)| {
            let shape = self.shapes.get(run);
            let lengths = shape.map_or(&self.lengths[..], |shape| {
                &self.lengths[shape.chars.clone()]
            });
            (*id, lengths, shape)
        })
    }

    fn nodes(&self, text: &str, look: &Look) -> Vec<(A11yNodeId, Node)> {
        let mut at = 0;
        let mut first = 0;
        self.runs()
            .zip(&self.links)
            .map(|((id, lengths, shape), links)| {
                let end = at
                    + lengths
                        .iter()
                        .map(|length| usize::from(*length))
                        .sum::<usize>();
                let mut node = Node::new(Role::TextRun);
                node.set_value(&text[at..end]);
                node.set_character_lengths(lengths);
                let chars = first..first + lengths.len();
                let words = self.words.iter().map(|word| usize::from(*word));
                node.set_word_starts(
                    words
                        .filter(|word| chars.contains(word))
                        .map(|word| (word - first) as u8)
                        .collect::<Vec<_>>(),
                );
                if let Some(shape) = shape {
                    let [x, y, width, height] = [
                        shape.rect.x,
                        shape.rect.y,
                        shape.rect.width,
                        shape.rect.height,
                    ]
                    .map(f64::from);
                    node.set_bounds(Rect::from_origin_size((x, y), (width, height)));
                    node.set_text_direction(if shape.rtl {
                        TextDirection::RightToLeft
                    } else {
                        TextDirection::LeftToRight
                    });
                    node.set_character_positions(&shape.positions[..]);
                    node.set_character_widths(&shape.widths[..]);
                    shape.style.write(&look.style, &mut node);
                }
                if let Some(previous) = links.previous {
                    node.set_previous_on_line(previous);
                }
                if let Some(next) = links.next {
                    node.set_next_on_line(next);
                }
                (at, first) = (end, chars.end);
                (id, node)
            })
            .collect()
    }
}

fn run_id(field: A11yNodeId, line: u64, part: usize, run: usize) -> A11yNodeId {
    let place = [field.0, line, part as u64, run as u64].map(u64::to_le_bytes);
    derived_id(&[b"text run", place.as_flattened()])
}
