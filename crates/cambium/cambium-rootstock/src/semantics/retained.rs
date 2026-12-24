use super::relative::{origin, place, scroll, translation};
use super::text::{FieldSelection, Page, TextRuns, Tree};
use super::{SemanticProjection, compose_from};
use crate::document_projection::{
    ARIA_DISABLED_ATTRIBUTE, HOST_ATTRIBUTES, MULTILINE_ATTRIBUTE, PaintedFacts,
    TEXT_VALUE_ATTRIBUTE, host_projection, is_operable,
};
use crate::owned_layout::A11yJournal;
use crate::{LeafRegistry, NodeId, OwnedLayout, ProducerRegistry};
use accesskit::{NodeId as A11yNodeId, Rect, Role};
use cambium::DISABLED_ATTRIBUTE;
use document_session_api::{
    DocumentA11yNodeId, DocumentA11yProjection, DocumentA11yRole, DocumentA11ySupport,
};
use genet_render::{A11ySession, A11yStyleQueries, A11yUpdate};
use layout_dom_api::{DomMutation, LayoutDom, LocalName, Namespace, QualName};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SemanticChanges {
    pub added: Vec<A11yNodeId>,
    pub changed: Vec<A11yNodeId>,
    pub removed: Vec<A11yNodeId>,
    pub routes: Vec<A11yNodeId>,
}

#[derive(Clone, Copy)]
pub struct ComposedSemantics<'a> {
    pub projection: &'a SemanticProjection,
    pub changes: Option<&'a SemanticChanges>,
    pub base: u64,
    pub sequence: u64,
    pub leaves: &'a LeafRegistry<u64>,
    pub producers: &'a ProducerRegistry,
}

pub(crate) struct RetainedSemantics {
    session: A11ySession<NodeId>,
    support: DocumentA11ySupport,
    projection: SemanticProjection,
    index: HashMap<A11yNodeId, usize>,
    absolute: HashMap<A11yNodeId, Option<Rect>>,
    fields: HashSet<u64>,
    focus_in_field: bool,
    modal: Option<(NodeId, u64)>,
    text: TextRuns,
    changes: Option<SemanticChanges>,
    sequence: u64,
}

/// What a publication reads: a painted window, and what its app and custom controls add.
pub(crate) struct Source<'a, D> {
    pub dom: &'a D,
    pub layout: &'a OwnedLayout,
    pub focus: Option<u64>,
    pub selection: Option<FieldSelection>,
    pub leaves: &'a LeafRegistry<u64>,
    pub producers: &'a ProducerRegistry,
}

struct Inputs<'a, D> {
    source: &'a Source<'a, D>,
    facts: &'a PaintedFacts<'a>,
}

macro_rules! style_queries {
    ($style:ident, $inputs:expr) => {
        let inputs = $inputs;
        let Source { dom, layout, .. } = inputs.source;
        let generated = |node| inputs.facts.generated(*dom, layout, node);
        let rendered = |node| inputs.facts.rendered(*dom, layout, node);
        let $style = A11yStyleQueries {
            generated: &generated,
            rendered: &rendered,
        };
    };
}

impl RetainedSemantics {
    pub(crate) fn new<D: LayoutDom<NodeId = NodeId>>(source: &Source<'_, D>) -> Self {
        let facts = PaintedFacts::collect(source.dom, source.layout, source.focus);
        let inputs = Inputs {
            source,
            facts: &facts,
        };
        style_queries!(style, &inputs);
        let fragments = source.layout.fragments();
        let session = A11ySession::new(source.dom, fragments, facts.focused, 0, None, &style);
        let (support, projection) = compose(&session, &inputs);
        let mut retained = Self {
            session,
            support,
            index: HashMap::new(),
            projection,
            absolute: HashMap::new(),
            fields: HashSet::new(),
            focus_in_field: false,
            modal: None,
            text: TextRuns::default(),
            changes: None,
            sequence: 0,
        };
        retained.composed_whole(&facts);
        retained.finish(&inputs);
        retained
    }

    pub(crate) fn published(&self) -> (&SemanticProjection, &HashMap<A11yNodeId, usize>) {
        (&self.projection, &self.index)
    }

    pub(crate) fn composed<'a>(
        &'a self,
        leaves: &'a LeafRegistry<u64>,
        producers: &'a ProducerRegistry,
    ) -> ComposedSemantics<'a> {
        ComposedSemantics {
            projection: &self.projection,
            changes: self.changes.as_ref(),
            base: self.sequence.saturating_sub(1),
            sequence: self.sequence,
            leaves,
            producers,
        }
    }

    pub(crate) fn update<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        source: &Source<'_, D>,
        journal: Option<A11yJournal>,
    ) {
        self.sequence = self.sequence.saturating_add(1);
        let dom = source.dom;
        let facts = PaintedFacts::collect(dom, source.layout, source.focus);
        let inputs = Inputs {
            source,
            facts: &facts,
        };
        let batch = journal.filter(|journal| {
            !journal.full
                && facts.modal == self.modal
                && !journal.mutations.iter().any(blocks_a_subtree)
        });
        let mutations = batch
            .as_ref()
            .map_or_else(Vec::new, |journal| on_elements(dom, &journal.mutations));
        style_queries!(style, &inputs);
        let update = self.session.update(
            dom,
            source.layout.fragments(),
            facts.focused,
            0,
            None,
            &style,
            batch.as_ref().and_then(|journal| journal.restyled.as_ref()),
            &mutations,
        );
        let contributed = !source.leaves.is_empty() || !source.producers.is_empty();
        self.changes = match update {
            A11yUpdate::Patched {
                added,
                changed,
                removed,
                ..
            } if !contributed => self.admit(&inputs, &mutations).and_then(|fields| {
                let shown = |id: &DocumentA11yNodeId| !self.in_a_field(&facts, *id);
                let added: Vec<_> = added.into_iter().filter(shown).collect();
                let changed: HashSet<_> = changed.into_iter().filter(shown).chain(fields).collect();
                self.patch(&inputs, &added, &changed, &removed)
            }),
            _ => None,
        };
        if self.changes.is_none() {
            let (support, projection) = compose(&self.session, &inputs);
            (self.support, self.projection) = (support, projection);
            self.composed_whole(&facts);
        }
        self.finish(&inputs);
    }

    fn composed_whole(&mut self, facts: &PaintedFacts<'_>) {
        self.index = index(&self.projection);
        self.place_all(facts);
        for (id, marker) in &facts.markers {
            if let Some(at) = self.index.get(&A11yNodeId(*id)) {
                scroll(&mut self.projection.tree.nodes[*at].1, marker.scroll);
            }
        }
    }

    fn finish<D: LayoutDom<NodeId = NodeId>>(&mut self, inputs: &Inputs<'_, D>) {
        let Source { dom, layout, .. } = *inputs.source;
        self.fields = inputs.facts.markers.keys().copied().collect();
        self.focus_in_field = inputs.focus_in_field();
        self.modal = inputs.facts.modal;
        self.text.sync(
            &Page {
                dom,
                layout,
                facts: inputs.facts,
                selection: inputs.source.selection,
            },
            &mut Tree {
                projection: &mut self.projection,
                index: &mut self.index,
                changes: self.changes.as_mut(),
            },
        );
    }

    fn in_a_field(&self, facts: &PaintedFacts<'_>, id: DocumentA11yNodeId) -> bool {
        let above = |id| self.session.node(id).and_then(|node| node.parent);
        !facts.markers.is_empty()
            && std::iter::successors(above(id), |id| above(*id))
                .any(|id| facts.markers.contains_key(&id.get()))
    }

    /// Whether the batch can be patched in, and the fields whose text it changed.
    fn admit<D: LayoutDom<NodeId = NodeId>>(
        &self,
        inputs: &Inputs<'_, D>,
        mutations: &[DomMutation<NodeId>],
    ) -> Option<Vec<DocumentA11yNodeId>> {
        let dom = inputs.source.dom;
        if self.focus_in_field || inputs.focus_in_field() {
            return None;
        }
        let inserted: HashSet<_> = mutations
            .iter()
            .filter_map(|mutation| match mutation {
                DomMutation::Inserted { node, .. } => Some(*node),
                _ => None,
            })
            .collect();
        let entering = |node: NodeId| {
            let mut at = Some(node);
            while let Some(node) = at {
                if inserted.contains(&node) {
                    return true;
                }
                at = dom.parent(node);
            }
            false
        };
        let host_read = |name: &str| {
            HOST_ATTRIBUTES.contains(&name)
                || super::publication::AUTHORED_KEY_ATTRIBUTES.contains(&name)
        };
        let mut fields = Vec::new();
        for mutation in mutations {
            let DomMutation::AttributeChanged { node, name, .. } = mutation else {
                continue;
            };
            if !dom.is_live(*node) || entering(*node) {
                continue;
            }
            let id = dom.opaque_id(*node);
            let is_field = self.fields.contains(&id) && inputs.facts.markers.contains_key(&id);
            match &*name.local {
                TEXT_VALUE_ATTRIBUTE | MULTILINE_ATTRIBUTE if is_field => {
                    fields.push(DocumentA11yNodeId::new(id));
                },
                DISABLED_ATTRIBUTE | ARIA_DISABLED_ATTRIBUTE if self.holds_controls(id) => {
                    return None;
                },
                name if host_read(name) => return None,
                _ => {},
            }
        }
        Some(fields)
    }

    fn holds_controls(&self, id: u64) -> bool {
        let published = |id| {
            let at = self.index.get(&id)?;
            Some(&self.projection.tree.nodes[*at].1)
        };
        let mut pending: Vec<_> = published(A11yNodeId(id)).into_iter().collect();
        while let Some(node) = pending.pop() {
            for child in node.children().iter().filter_map(|id| published(*id)) {
                if child.is_disabled() || is_operable(child) {
                    return true;
                }
                pending.push(child);
            }
        }
        false
    }

    fn patch<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        inputs: &Inputs<'_, D>,
        added: &[DocumentA11yNodeId],
        changed: &HashSet<DocumentA11yNodeId>,
        removed: &[DocumentA11yNodeId],
    ) -> Option<SemanticChanges> {
        let mut changes = SemanticChanges::default();
        for id in removed.iter().map(|id| A11yNodeId(id.get())) {
            let Some(i) = self.index.remove(&id) else {
                continue;
            };
            let nodes = &mut self.projection.tree.nodes;
            nodes.swap_remove(i);
            if let Some((moved, _)) = nodes.get(i) {
                self.index.insert(*moved, i);
            }
            self.absolute.remove(&id);
            changes.removed.push(id);
        }
        let touched = self.lower(inputs.facts, added.iter().chain(changed));
        self.place_all(inputs.facts);
        let added: HashSet<_> = added.iter().map(|id| A11yNodeId(id.get())).collect();
        let mut pending = vec![(A11yNodeId(self.session.root().get()), (0.0, 0.0))];
        while let Some((id, parent)) = pending.pop() {
            let Some(&i) = self.index.get(&id) else {
                continue;
            };
            let absolute = self.absolute.get(&id).copied().flatten();
            let node = &mut self.projection.tree.nodes[i].1;
            let field = inputs.facts.markers.get(&id.0);
            let scrolled = field.map_or((0.0, 0.0), |field| field.scroll);
            if touched.contains(&id) || placement_differs(node, absolute, parent, scrolled) {
                place(node, absolute, parent);
                scroll(node, scrolled);
                if added.contains(&id) {
                    changes.added.push(id);
                } else {
                    changes.changed.push(id);
                }
            }
            if field.is_none() {
                let here = origin(absolute, parent);
                pending.extend(node.children().iter().map(|child| (*child, here)));
            }
        }
        if changes.added.len() != added.len() {
            return None;
        }
        self.refresh_targets(inputs, &mut changes);
        Some(changes)
    }

    fn lower<'i>(
        &mut self,
        facts: &PaintedFacts<'_>,
        ids: impl Iterator<Item = &'i DocumentA11yNodeId>,
    ) -> HashSet<A11yNodeId> {
        let fresh: Vec<_> = ids
            .filter_map(|id| self.session.node(*id).cloned())
            .map(|mut node| {
                facts.host_node(&mut node);
                facts.mark_field(&mut node);
                node
            })
            .collect();
        let multiline: HashSet<_> = fresh
            .iter()
            .filter(|node| node.role == DocumentA11yRole::TextField && node.state.multiline)
            .map(|node| A11yNodeId(node.id.get()))
            .collect();
        let lowered = genet_render::accesskit_tree_from_projection(DocumentA11yProjection::new(
            0,
            self.support.clone(),
            self.session.root(),
            fresh,
        ));
        let mut touched = HashSet::new();
        for (id, mut node) in lowered.nodes {
            if multiline.contains(&id) {
                node.set_role(Role::MultilineTextInput);
            }
            facts.finish(id.0, &mut node);
            touched.insert(id);
            let nodes = &mut self.projection.tree.nodes;
            match self.index.get(&id) {
                Some(&i) => nodes[i].1 = node,
                None => {
                    self.index.insert(id, nodes.len());
                    nodes.push((id, node));
                },
            }
        }
        touched
    }

    fn place_all(&mut self, facts: &PaintedFacts<'_>) {
        self.absolute.clear();
        for (id, _) in &self.projection.tree.nodes {
            let session = self.session.node(DocumentA11yNodeId::new(id.0));
            let absolute = session
                .and_then(|node| node.bounds)
                .map(|bounds| rect(facts.painted.get(&id.0).copied().unwrap_or(bounds)));
            self.absolute.insert(*id, absolute);
        }
    }

    fn refresh_targets<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        inputs: &Inputs<'_, D>,
        changes: &mut SemanticChanges,
    ) {
        let projection = &mut self.projection;
        let root = A11yNodeId(self.session.root().get());
        let mut visible = HashSet::new();
        let mut pending = vec![root];
        while let Some(id) = pending.pop() {
            if let Some(&i) = self.index.get(&id) {
                let node = &projection.tree.nodes[i].1;
                if !node.is_hidden()
                    && visible.insert(id)
                    && !inputs.facts.markers.contains_key(&id.0)
                {
                    pending.extend(node.children());
                }
            }
        }
        let mut targets = HashMap::new();
        for walked in &inputs.facts.order {
            let id = A11yNodeId(walked.opaque);
            if visible.contains(&id) {
                targets.insert(id, walked.node);
            }
        }
        let gone = projection
            .dom_targets
            .keys()
            .filter(|id| !targets.contains_key(id));
        let new = targets
            .keys()
            .filter(|id| !projection.dom_targets.contains_key(id));
        changes.routes.extend(gone.chain(new).copied());
        projection.dom_targets = targets;
        let focused = inputs
            .facts
            .focused
            .map(|node| DocumentA11yNodeId::new(inputs.source.dom.opaque_id(node)))
            .filter(|id| {
                self.session
                    .node(*id)
                    .is_some_and(|node| node.state.focused)
            })
            .map_or(root, |id| A11yNodeId(id.get()));
        projection.tree.focus = if visible.contains(&focused) {
            focused
        } else {
            root
        };
    }
}

impl<D: LayoutDom<NodeId = NodeId>> Inputs<'_, D> {
    fn focus_in_field(&self) -> bool {
        let dom = self.source.dom;
        let above = |node| dom.parent(node);
        self.facts.focused.is_some_and(|node| {
            std::iter::successors(above(node), |node| above(*node))
                .any(|node| self.facts.markers.contains_key(&dom.opaque_id(node)))
        })
    }
}

/// The session patches elements, so a change of text becomes one of the element that holds it.
fn on_elements<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    mutations: &[DomMutation<NodeId>],
) -> Vec<DomMutation<NodeId>> {
    let text = QualName::new(None, Namespace::default(), LocalName::from("#text"));
    mutations
        .iter()
        .filter_map(|mutation| match mutation {
            DomMutation::CharacterDataChanged { node } => {
                let holder = dom.is_live(*node).then(|| dom.parent(*node)).flatten();
                holder.map(|node| DomMutation::AttributeChanged {
                    node,
                    name: text.clone(),
                    old_value: None,
                })
            },
            mutation => Some(mutation.clone()),
        })
        .collect()
}

fn blocks_a_subtree(mutation: &DomMutation<NodeId>) -> bool {
    matches!(mutation, DomMutation::AttributeChanged { name, .. }
        if cambium::BLOCKING_ATTRIBUTES.contains(&&*name.local)
            || [cambium::BESIDE_MODAL_ATTRIBUTE, cambium::MODAL_ATTRIBUTE].contains(&&*name.local))
}

fn compose<D: LayoutDom<NodeId = NodeId>>(
    session: &A11ySession<NodeId>,
    inputs: &Inputs<'_, D>,
) -> (DocumentA11ySupport, SemanticProjection) {
    let projection = session.projection();
    let source = inputs.source;
    let document = host_projection(&projection, inputs.facts, source.focus);
    let (leaves, producers) = (source.leaves, source.producers);
    let composed = compose_from(document, inputs.facts, leaves, producers, None);
    (projection.support().clone(), composed)
}

fn rect(bounds: document_session_api::DocumentA11yBounds) -> Rect {
    Rect::new(
        f64::from(bounds.x),
        f64::from(bounds.y),
        f64::from(bounds.x + bounds.width),
        f64::from(bounds.y + bounds.height),
    )
}

fn placement_differs(
    node: &accesskit::Node,
    absolute: Option<Rect>,
    parent: (f64, f64),
    (x, y): (f64, f64),
) -> bool {
    let Some(want) = absolute else {
        return node.bounds().is_some() || node.transform().is_some();
    };
    let Some(bounds) = node.bounds() else {
        return true;
    };
    translation(node) != (want.x0 - parent.0 - x, want.y0 - parent.1 - y)
        || bounds != Rect::new(x, y, want.width() + x, want.height() + y)
}

pub(crate) fn index(projection: &SemanticProjection) -> HashMap<A11yNodeId, usize> {
    projection
        .tree
        .nodes
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i))
        .collect()
}

#[cfg(test)]
#[path = "retained_tests.rs"]
mod tests;
