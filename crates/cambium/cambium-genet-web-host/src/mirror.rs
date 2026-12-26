use accesskit::{Action, Node, NodeId, Role};
use cambium_rootstock::{A11yAction, FieldUse, SemanticProjection, TextPurpose, WindowDom};
use layout_dom_api::LayoutDom as _;
use std::collections::{HashMap, HashSet};

mod names;
mod states;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MirrorNode {
    pub id: u64,
    pub attrs: Vec<(&'static str, String)>,
    /// The nodes that this one names, by the attribute that names them.
    pub related: Vec<(&'static str, Vec<u64>)>,
    pub text: Option<String>,
    pub rect: Option<[f32; 4]>,
    pub focusable: bool,
    pub press: Option<A11yAction>,
    pub action: Option<cambium_rootstock::ProducedAction>,
    pub field: Option<FieldKind>,
    pub children: Vec<MirrorNode>,
}

impl MirrorNode {
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        let attr = self.attrs.iter().find(|(key, _)| *key == name);
        attr.map(|(_, value)| value.as_str())
    }

    pub(crate) fn role(&self) -> Option<&str> {
        self.attr("role")
    }
}

/// The browser's own field that stands for a text field. A text box with parts of its own has
/// none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Line,
    Lines,
    Password,
}

pub fn plan(projection: &SemanticProjection, scale: f32) -> Vec<MirrorNode> {
    let nodes: HashMap<_, _> = projection
        .tree
        .nodes
        .iter()
        .map(|(id, node)| (*id, node))
        .collect();
    let Some(root) = projection
        .tree
        .tree
        .as_ref()
        .and_then(|tree| nodes.get(&tree.root).copied())
    else {
        return Vec::new();
    };
    let source = Source {
        nodes,
        actions: &projection.produced_targets,
        focus: projection.tree.focus,
        scale,
    };
    let place = Place {
        space: translation(root),
        origin: [0.0, 0.0],
        set: root.size_of_set(),
    };
    source.lower_children(root, place)
}

struct Source<'a> {
    nodes: HashMap<NodeId, &'a Node>,
    actions: &'a HashMap<NodeId, cambium_rootstock::ProducedAction>,
    focus: NodeId,
    scale: f32,
}

#[derive(Clone, Copy)]
struct Place {
    space: [f64; 2],
    origin: [f64; 2],
    /// How many there are in the set around it.
    set: Option<usize>,
}

fn translation(node: &Node) -> [f64; 2] {
    node.transform().map_or([0.0, 0.0], |transform| {
        let [_, _, _, _, x, y] = transform.as_coeffs();
        [x, y]
    })
}

impl Source<'_> {
    fn lower_children(&self, parent: &Node, place: Place) -> Vec<MirrorNode> {
        let children = parent.children().iter();
        children
            .filter_map(|id| self.nodes.get(id).map(|node| (*id, *node)))
            .filter(|(_, node)| !node.is_hidden())
            .map(|(id, node)| self.lower(id, node, place))
            .collect()
    }

    fn lower(&self, id: NodeId, node: &Node, place: Place) -> MirrorNode {
        let scale = self.scale;
        let offset = translation(node);
        let space = [place.space[0] + offset[0], place.space[1] + offset[1]];
        let origin = place.origin;
        let (rect, child_origin) = node.bounds().map_or((None, origin), |bounds| {
            let (x0, y0) = (bounds.x0 + space[0], bounds.y0 + space[1]);
            (
                Some([
                    ((x0 - origin[0]) * f64::from(scale)) as f32,
                    ((y0 - origin[1]) * f64::from(scale)) as f32,
                    ((bounds.x1 - bounds.x0) * f64::from(scale)) as f32,
                    ((bounds.y1 - bounds.y0) * f64::from(scale)) as f32,
                ]),
                [x0, y0],
            )
        });
        let within = Place {
            space,
            origin: child_origin,
            set: node.size_of_set().or(place.set),
        };
        let children = self.lower_children(node, within);
        let role = aria_role(node.role());
        let mut attrs = Vec::new();
        if let Some(role) = role {
            attrs.push(("role", role.to_owned()));
        }
        let (label, mut text) = names::called(node, role, &children);
        attrs.extend(label.map(|label| ("aria-label", label)));
        if let Some(description) = node.description().filter(|s| !s.trim().is_empty()) {
            attrs.push(("aria-description", description.to_owned()));
        }
        if holds_a_value(node) {
            text = node.value().filter(|s| !s.is_empty()).map(str::to_owned);
        }
        attrs.extend(states::states(node, role, place.set));
        let field = field_kind(node).filter(|_| children.is_empty());
        if let Some(field) = field {
            leave_to_browser(field, &mut attrs);
        }
        MirrorNode {
            id: id.0,
            attrs,
            related: states::related(node),
            text,
            rect,
            // A dialog with nothing to stop at has the focus itself.
            focusable: node.supports_action(Action::Focus) || id == self.focus,
            press: press_of(node),
            action: self.actions.get(&id).cloned(),
            field,
            children,
        }
    }
}

/// What a field of the browser's own says by itself. A disabled one stays within reach of a
/// reader.
fn leave_to_browser(field: FieldKind, attrs: &mut Vec<(&'static str, String)>) {
    let fixed = attrs
        .iter()
        .any(|(name, _)| matches!(*name, "aria-readonly" | "aria-disabled"));
    attrs.retain_mut(|(name, _)| {
        match *name {
            // The text in the field is its value, also where that is a number.
            "aria-readonly" | "aria-multiline" | "aria-valuetext" => return false,
            "role" => return field != FieldKind::Password,
            "aria-placeholder" => *name = "placeholder",
            _ => {},
        }
        true
    });
    if fixed {
        attrs.push(("readonly", String::new()));
    }
}

/// Tells the browser's fields what they are for. Its keyboard on the screen and what fills in
/// forms go by that.
pub fn say_uses(nodes: &mut [MirrorNode], use_of: &impl Fn(u64) -> FieldUse) {
    for node in nodes {
        if node.field.is_some() {
            let FieldUse { purpose, asks_for } = use_of(node.id);
            let below_zero = |least: &str| least.starts_with('-');
            let keys = match purpose {
                TextPurpose::Plain | TextPurpose::Password => None,
                TextPurpose::Search => Some("search"),
                // Some keyboards for numbers have no minus.
                TextPurpose::Number => {
                    let least = node.attr("aria-valuemin");
                    least
                        .is_some_and(|least| !below_zero(least))
                        .then_some("decimal")
                },
                TextPurpose::Digits => Some("numeric"),
                TextPurpose::Phone => Some("tel"),
                TextPurpose::Email => Some("email"),
                TextPurpose::Url => Some("url"),
            };
            let enter = (purpose == TextPurpose::Search).then_some("search");
            let filled_with = asks_for.map(cambium::FieldPurpose::token);
            for (name, value) in [
                ("inputmode", keys),
                ("enterkeyhint", enter),
                (cambium::PURPOSE_ATTRIBUTE, filled_with),
            ] {
                node.attrs
                    .extend(value.map(|value| (name, value.to_owned())));
            }
        }
        say_uses(&mut node.children, use_of);
    }
}

fn press_of(node: &Node) -> Option<A11yAction> {
    [
        (Action::Click, A11yAction::Click),
        (Action::Expand, A11yAction::Expand),
        (Action::Collapse, A11yAction::Collapse),
    ]
    .into_iter()
    .find_map(|(offered, asked)| node.supports_action(offered).then_some(asked))
}

/// The first and the last of what Tab stops at, in the order of the page.
pub fn ends(nodes: &[MirrorNode], passed_over: &HashSet<u64>) -> Option<[u64; 2]> {
    let ends = nodes.iter().flat_map(|node| {
        let stops = node.focusable && !passed_over.contains(&node.id);
        [
            stops.then_some([node.id; 2]),
            ends(&node.children, passed_over),
        ]
    });
    ends.flatten().reduce(|[first, _], [_, last]| [first, last])
}

/// What can have the focus and is no stop for Tab, such as a tab that isn't open.
pub fn passed_over(window: &WindowDom<'_>, focus: Option<u64>) -> HashSet<u64> {
    let focus = focus.map(genet_scripted_dom::NodeId::from_raw);
    let over = cambium::passed_over_by_tab(window.dom(), window.document(), focus);
    over.into_iter()
        .map(|node| window.opaque_id(node))
        .collect()
}

pub fn presses(nodes: &[MirrorNode]) -> HashMap<u64, A11yAction> {
    let mut out = HashMap::new();
    let mut stack: Vec<&MirrorNode> = nodes.iter().collect();
    while let Some(node) = stack.pop() {
        out.extend(node.press.clone().map(|press| (node.id, press)));
        stack.extend(node.children.iter());
    }
    out
}

pub fn produced_actions(nodes: &[MirrorNode]) -> Vec<(u64, cambium_rootstock::ProducedAction)> {
    let mut out = Vec::new();
    let mut stack: Vec<&MirrorNode> = nodes.iter().collect();
    while let Some(node) = stack.pop() {
        if let Some(action) = &node.action {
            out.push((node.id, action.clone()));
        }
        stack.extend(node.children.iter());
    }
    out
}

fn field_kind(node: &Node) -> Option<FieldKind> {
    match node.role() {
        Role::TextInput | Role::SearchInput | Role::EditableComboBox => Some(FieldKind::Line),
        Role::MultilineTextInput => Some(FieldKind::Lines),
        Role::PasswordInput => Some(FieldKind::Password),
        // The parts of a date are spin buttons too, and hold no text.
        Role::SpinButton if node.supports_action(Action::SetTextSelection) => Some(FieldKind::Line),
        _ => None,
    }
}

/// Whether what stands in the element is what it holds, and not what it is called.
fn holds_a_value(node: &Node) -> bool {
    field_kind(node).is_some() || node.role() == Role::ComboBox
}

/// ARIA has no role for a password, which is a text box that shows masked letters. It has one
/// for every combo box.
pub fn aria_role(role: Role) -> Option<&'static str> {
    match role {
        Role::PasswordInput => Some("textbox"),
        Role::EditableComboBox => Some("combobox"),
        _ => document_session_api::a11y::accesskit_aria_role(role),
    }
}

#[cfg(test)]
mod field_tests;
#[cfg(test)]
mod tests;
