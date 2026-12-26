use std::collections::{HashMap, HashSet};

use accesskit::{Action, Role};
use cambium::{
    DISABLED_ATTRIBUTE, FOCUSABLE_ATTRIBUTE, MODAL_ATTRIBUTE, OperationKind, SECRET_ATTRIBUTE,
};
use document_session_api::{
    DocumentA11yAction, DocumentA11yBounds, DocumentA11yNode, DocumentA11yProjection,
    DocumentA11yRole,
};
use layout_dom_api::{LayoutDom, LocalName, Namespace, NodeKind};

use crate::{NodeId, OwnedLayout};

pub(crate) const ROLE_ATTRIBUTE: &str = "role";
pub(crate) const TEXT_VALUE_ATTRIBUTE: &str = "data-cambium-text-value";
pub(crate) const MULTILINE_ATTRIBUTE: &str = "aria-multiline";
pub(crate) const SET_VALUE_ATTRIBUTE: &str = "data-cambium-set-value";
pub(crate) const STEP_ATTRIBUTE: &str = "data-cambium-step";
pub(crate) const PAGE_STEP_ATTRIBUTE: &str = "data-cambium-page-step";
pub(crate) const ARIA_DISABLED_ATTRIBUTE: &str = "aria-disabled";
const ON_STEP: &str = OperationKind::Step.attribute();
const ON_EXPAND: &str = OperationKind::Expand.attribute();
const ON_CONTEXT_MENU: &str = OperationKind::ContextMenu.attribute();
const ON_LEAF: &str = OperationKind::Leaf.attribute();
pub(crate) const HOST_ATTRIBUTES: [&str; 12] = [
    ROLE_ATTRIBUTE,
    TEXT_VALUE_ATTRIBUTE,
    MULTILINE_ATTRIBUTE,
    SET_VALUE_ATTRIBUTE,
    STEP_ATTRIBUTE,
    PAGE_STEP_ATTRIBUTE,
    ON_STEP,
    ON_EXPAND,
    ON_CONTEXT_MENU,
    ON_LEAF,
    FOCUSABLE_ATTRIBUTE,
    SECRET_ATTRIBUTE,
];

pub(crate) struct WalkedNode {
    pub node: NodeId,
    pub opaque: u64,
    pub key: Option<u64>,
    pub content_origin: Option<(f64, f64)>,
}

/// A text field, as its view marks it.
pub(crate) struct FieldMarker {
    pub node: NodeId,
    pub value: String,
    pub multiline: bool,
    pub secret: bool,
    pub scroll: (f64, f64),
}

pub(crate) struct PaintedFacts<'a> {
    pub order: Vec<WalkedNode>,
    pub focused: Option<NodeId>,
    /// The open dialog that everything around it has to wait for, and its id.
    pub modal: Option<(NodeId, u64)>,
    /// The language of what an open dialog leaves in use, when it comes from what it leaves out.
    languages: HashMap<u64, String>,
    styled: HashMap<NodeId, (bool, (&'a str, &'a str))>,
    /// How far scrolling and transforms move what is laid out.
    moved_by: HashMap<u64, (f32, f32)>,
    pub markers: HashMap<u64, FieldMarker>,
    offers: HashMap<u64, Offers>,
    menus: HashSet<u64>,
    leaves: HashSet<u64>,
    disabled: HashSet<u64>,
    blocked: HashSet<NodeId>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Offers {
    focus: bool,
    set_value: bool,
    on_step: bool,
    on_expand: bool,
    step: Option<f64>,
    page_step: Option<f64>,
}

fn positive(value: &str) -> Option<f64> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|step| step.is_finite() && *step > 0.0)
}

impl<'a> PaintedFacts<'a> {
    pub(crate) fn collect<D: LayoutDom<NodeId = NodeId>>(
        dom: &D,
        layout: &'a OwnedLayout,
        focus: Option<u64>,
    ) -> Self {
        let mut facts = Self {
            order: Vec::new(),
            focused: None,
            modal: None,
            languages: HashMap::new(),
            styled: HashMap::new(),
            moved_by: HashMap::new(),
            markers: HashMap::new(),
            offers: HashMap::new(),
            menus: HashSet::new(),
            leaves: HashSet::new(),
            disabled: HashSet::new(),
            blocked: HashSet::new(),
        };
        layout.walk_painted_geometry(dom, |node, geometry| {
            let opaque = dom.opaque_id(node);
            if focus == Some(opaque) {
                facts.focused = Some(node);
            }
            facts.read_attributes(dom, node, opaque);
            if let Some(marker) = facts.markers.get_mut(&opaque)
                && let Some((x, y)) = layout.element_scroll().get(&node)
            {
                marker.scroll = (f64::from(*x), f64::from(*y));
            }
            let rendered = geometry.rendered && !facts.blocked.contains(&node);
            facts
                .styled
                .insert(node, (rendered, geometry.generated_text));
            let (moved, scrolled) = (geometry.translation, geometry.ancestor_scroll);
            let by = (moved.0 - scrolled.0, moved.1 - scrolled.1);
            facts.moved_by.insert(opaque, by);
            let content_origin = geometry
                .content_rect
                .filter(|_| geometry.placement_visible)
                .map(|(x, y, _, _)| (f64::from(x), f64::from(y)))
                .filter(|(x, y)| x.is_finite() && y.is_finite());
            facts.order.push(WalkedNode {
                node,
                opaque,
                key: crate::owned_layout::custom_leaf_key(dom, node),
                content_origin,
            });
        });
        facts.leave_out_what_waits(dom);
        facts
    }

    /// Leaves out all that lies around an open dialog, and is not kept in use beside it.
    fn leave_out_what_waits<D: LayoutDom<NodeId = NodeId>>(&mut self, dom: &D) {
        let Some((modal, _)) = self.modal else {
            return;
        };
        let mut in_use = HashSet::new();
        for WalkedNode { node, opaque, .. } in self.order.iter().skip(1) {
            let inside = dom
                .parent(*node)
                .is_some_and(|parent| in_use.contains(&parent));
            if inside || *node == modal || cambium::stays_beside(dom, *node, modal) {
                in_use.insert(*node);
                if !inside && let Some(language) = language_around(dom, *node) {
                    self.languages.insert(*opaque, language);
                }
            } else if let Some((rendered, _)) = self.styled.get_mut(node) {
                *rendered = false;
            }
        }
    }

    fn read_attributes<D: LayoutDom<NodeId = NodeId>>(
        &mut self,
        dom: &D,
        node: NodeId,
        opaque: u64,
    ) {
        if let Some(parent) = dom.parent(node) {
            let above = dom.opaque_id(parent);
            if self.menus.contains(&above) {
                self.menus.insert(opaque);
            }
            if self.leaves.contains(&above) {
                self.leaves.insert(opaque);
            }
            if self.disabled.contains(&above) {
                self.disabled.insert(opaque);
            }
            if self.blocked.contains(&parent) {
                self.blocked.insert(node);
            }
        }
        if dom.kind(node) != NodeKind::Element {
            return;
        }
        let (mut field, mut multiline, mut secret, mut text) = (false, false, false, None);
        let mut offers = Offers::default();
        for attribute in dom.attributes(node) {
            let value = attribute.value;
            match &*attribute.name.local {
                ROLE_ATTRIBUTE => field = cambium::holds_text(value),
                MULTILINE_ATTRIBUTE => multiline = value == "true",
                SECRET_ATTRIBUTE => secret = true,
                TEXT_VALUE_ATTRIBUTE => text = Some(value),
                FOCUSABLE_ATTRIBUTE => offers.focus = true,
                "tabindex" => offers.focus |= value.trim().parse::<i64>().is_ok(),
                MODAL_ATTRIBUTE if value == "true" => self.modal = Some((node, opaque)),
                SET_VALUE_ATTRIBUTE => offers.set_value = value == "true",
                STEP_ATTRIBUTE => offers.step = positive(value),
                PAGE_STEP_ATTRIBUTE => offers.page_step = positive(value),
                ON_STEP => offers.on_step = true,
                ON_EXPAND => offers.on_expand = true,
                ON_CONTEXT_MENU => {
                    self.menus.insert(opaque);
                },
                ON_LEAF => {
                    self.leaves.insert(opaque);
                },
                DISABLED_ATTRIBUTE => {
                    self.disabled.insert(opaque);
                },
                ARIA_DISABLED_ATTRIBUTE if value == "true" => {
                    self.disabled.insert(opaque);
                },
                name if cambium::blocks(name, value) => {
                    self.blocked.insert(node);
                },
                _ => {},
            }
        }
        if let Some(value) = text.filter(|_| field) {
            let marker = FieldMarker {
                node,
                value: value.to_owned(),
                multiline,
                secret,
                scroll: (0.0, 0.0),
            };
            self.markers.insert(opaque, marker);
        }
        if offers != Offers::default() {
            self.offers.insert(opaque, offers);
        }
    }

    pub(crate) fn generated<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        layout: &OwnedLayout,
        node: NodeId,
    ) -> (String, String) {
        self.styled.get(&node).map_or_else(
            || layout.generated_text(dom, node),
            |fact| (fact.1.0.to_owned(), fact.1.1.to_owned()),
        )
    }

    pub(crate) fn rendered<D: LayoutDom<NodeId = NodeId>>(
        &self,
        dom: &D,
        layout: &OwnedLayout,
        node: NodeId,
    ) -> bool {
        self.styled
            .get(&node)
            .map_or_else(|| layout.rendered_visible(dom, node), |fact| fact.0)
    }

    fn operable(&self, id: u64) -> bool {
        let offers = self.offers.get(&id).copied().unwrap_or_default();
        self.markers.contains_key(&id)
            || offers.focus
            || offers.set_value
            || offers.on_step
            || offers.on_expand
    }

    /// Reads a field as its marker says, in place of the elements that draw its text.
    pub(crate) fn mark_field(&self, node: &mut DocumentA11yNode) -> bool {
        let Some(marker) = self.markers.get(&node.id.get()) else {
            return false;
        };
        node.value = Some(marker.value.clone());
        node.state.multiline = marker.multiline;
        node.state.secret = marker.secret;
        node.state.editable = !node.state.disabled && !node.state.read_only;
        node.children.clear();
        true
    }

    /// Where what was laid out at `bounds` is painted.
    pub(crate) fn place(&self, id: u64, bounds: DocumentA11yBounds) -> DocumentA11yBounds {
        let (x, y) = self.moved_by.get(&id).copied().unwrap_or_default();
        DocumentA11yBounds {
            x: bounds.x + x,
            y: bounds.y + y,
            ..bounds
        }
    }

    pub(crate) fn host_node(&self, node: &mut DocumentA11yNode) {
        let id = node.id.get();
        let is_dialog = matches!(
            node.role,
            DocumentA11yRole::Dialog | DocumentA11yRole::AlertDialog
        );
        node.state.modal |= is_dialog && self.modal.is_some_and(|(_, modal)| modal == id);
        if node.language.is_none() {
            node.language = self.languages.get(&id).cloned();
        }
        if let Some(offers) = self.offers.get(&id) {
            node.numeric_step = offers.step.or(node.numeric_step);
            node.numeric_jump = offers.page_step.or(node.numeric_jump);
        }
        if self.disabled.contains(&id) && (!node.actions.is_empty() || self.operable(id)) {
            node.state.disabled = true;
            node.actions.clear();
        }
        if let Some(offers) = self.offers.get(&id)
            && !node.state.disabled
            && !node.state.read_only
        {
            let scrolled = node.actions.contains(&DocumentA11yAction::ScrollIntoView);
            let sets = offers.set_value && !scrolled;
            let steps =
                offers.on_step || (sets && offers.step.is_some() && node.numeric_value.is_some());
            for (action, offered) in [
                (DocumentA11yAction::SetValue, sets),
                (DocumentA11yAction::Increment, steps),
                (DocumentA11yAction::Decrement, steps),
            ] {
                if offered && !node.actions.contains(&action) {
                    node.actions.push(action);
                }
            }
        }
        node.bounds = node.bounds.map(|bounds| self.place(id, bounds));
    }
}

impl PaintedFacts<'_> {
    pub(crate) fn finish(&self, id: u64, node: &mut accesskit::Node) {
        if node.is_hidden() {
            return;
        }
        let offers = self.offers.get(&id).copied().unwrap_or_default();
        if self.order.first().is_none_or(|root| root.opaque != id) {
            node.add_action(Action::ScrollIntoView);
        }
        if node.role() == Role::ComboBox && self.markers.contains_key(&id) {
            node.set_role(Role::EditableComboBox);
        }
        if node.is_disabled() {
            return;
        }
        // A native control that no view made focusable doesn't take the focus, unlike in HTML.
        if offers.focus {
            node.add_action(Action::Focus);
        } else {
            node.remove_action(Action::Focus);
        }
        if let Some(expanded) = node.is_expanded()
            && (offers.on_expand || node.supports_action(Action::Click))
        {
            node.add_action(if expanded {
                Action::Collapse
            } else {
                Action::Expand
            });
        }
        if self.menus.contains(&id) && !self.disabled.contains(&id) {
            node.add_action(Action::ShowContextMenu);
        }
        if self.markers.contains_key(&id) {
            node.add_action(Action::SetTextSelection);
            if !node.is_read_only() {
                node.add_action(Action::SetValue);
                node.add_action(Action::ReplaceSelectedText);
            }
        }
    }
}

fn language_around<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> Option<String> {
    let (space, name) = (Namespace::default(), LocalName::from("lang"));
    let mut around = std::iter::successors(dom.parent(node), |node| dom.parent(*node));
    let language = around.find_map(|node| dom.attribute(node, &space, &name))?;
    Some(language.trim().to_owned()).filter(|language| !language.is_empty())
}

const OPERATIONS: [Action; 10] = [
    Action::Click,
    Action::Focus,
    Action::Increment,
    Action::Decrement,
    Action::Expand,
    Action::Collapse,
    Action::SetValue,
    Action::ReplaceSelectedText,
    Action::SetTextSelection,
    Action::ShowContextMenu,
];

pub(crate) fn is_operable(node: &accesskit::Node) -> bool {
    OPERATIONS
        .iter()
        .any(|action| node.supports_action(*action))
}

impl PaintedFacts<'_> {
    pub(crate) fn finish_leaf(&self, id: u64, node: &mut accesskit::Node) {
        if self.disabled.contains(&id) && is_operable(node) {
            node.set_disabled();
        }
        if self.leaves.contains(&id) {
            return;
        }
        let offers = self.offers.get(&id).copied().unwrap_or_default();
        let steps = offers.on_step
            || (node.supports_action(Action::SetValue)
                && node.numeric_value().is_some()
                && node.numeric_value_step().is_some());
        if !steps {
            node.remove_action(Action::Increment);
            node.remove_action(Action::Decrement);
        }
        if !offers.on_expand && !node.supports_action(Action::Click) {
            node.remove_action(Action::Expand);
            node.remove_action(Action::Collapse);
        }
    }
}

pub fn document_projection<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    layout: &OwnedLayout,
    focus: Option<u64>,
) -> DocumentA11yProjection {
    let facts = PaintedFacts::collect(dom, layout, focus);
    document_projection_with(dom, layout, focus, &facts)
}

pub(crate) fn document_projection_with<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    layout: &OwnedLayout,
    focus: Option<u64>,
    facts: &PaintedFacts<'_>,
) -> DocumentA11yProjection {
    let projection = genet_render::document_a11y_projection_with_style(
        dom,
        layout.fragments(),
        facts.focused,
        0,
        None,
        &genet_render::A11yStyleQueries {
            generated: &|node| facts.generated(dom, layout, node),
            rendered: &|node| facts.rendered(dom, layout, node),
        },
    );
    host_projection(&projection, facts, focus)
}

pub(crate) fn host_projection(
    projection: &DocumentA11yProjection,
    facts: &PaintedFacts<'_>,
    focus: Option<u64>,
) -> DocumentA11yProjection {
    let mut nodes = projection.nodes().to_vec();
    for node in &mut nodes {
        facts.host_node(node);
    }
    if !facts.markers.is_empty() {
        apply_markers(&mut nodes, projection.root(), facts, focus);
    }
    DocumentA11yProjection::new(
        projection.revision(),
        projection.support().clone(),
        projection.root(),
        nodes,
    )
}

fn apply_markers(
    nodes: &mut Vec<DocumentA11yNode>,
    root: document_session_api::DocumentA11yNodeId,
    facts: &PaintedFacts<'_>,
    focus: Option<u64>,
) {
    let markers = &facts.markers;
    let children: HashMap<_, _> = nodes
        .iter()
        .map(|node| (node.id, node.children.clone()))
        .collect();
    let mut hidden = HashSet::new();
    let mut focused_markers = HashSet::new();
    let mut pending = vec![(root, None)];
    while let Some((id, owner)) = pending.pop() {
        if let Some(owner) = owner {
            hidden.insert(id);
            if focus == Some(id.get()) {
                focused_markers.insert(owner);
            }
        }
        let owner = owner.or_else(|| markers.contains_key(&id.get()).then_some(id.get()));
        pending.extend(
            children
                .get(&id)
                .into_iter()
                .flat_map(|ids| ids.iter())
                .map(|child| (*child, owner)),
        );
    }
    nodes.retain(|node| !hidden.contains(&node.id));
    for node in nodes {
        if facts.mark_field(node) {
            node.state.focused |= focused_markers.contains(&node.id.get());
        }
    }
}
