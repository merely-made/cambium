use accesskit::{Action, HasPopup, Live, Node, NodeId, Orientation, Role, Toggled};
use cambium_rootstock::{A11yAction, SemanticProjection, WindowDom};
use layout_dom_api::LayoutDom as _;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MirrorNode {
    pub id: u64,
    pub attrs: Vec<(&'static str, String)>,
    pub text: Option<String>,
    pub rect: Option<[f32; 4]>,
    pub focusable: bool,
    pub press: Option<A11yAction>,
    pub action: Option<cambium_rootstock::ProducedAction>,
    pub field: Option<FieldKind>,
    pub children: Vec<MirrorNode>,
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
        let place = Place {
            space,
            origin: child_origin,
        };
        let children = self.lower_children(node, place);
        let role = aria_role(node.role());
        let mut attrs = Vec::new();
        if let Some(role) = role {
            attrs.push(("role", role.to_owned()));
        }
        let mut text = None;
        if let Some(name) = node.label().filter(|name| !name.trim().is_empty()) {
            // What such a control holds says the name already.
            if label_role(node.role()) || (named_by_content(node.role()) && !children.is_empty()) {
                attrs.push(("aria-label", name.to_owned()));
            } else {
                text = Some(name.to_owned());
            }
        }
        if let Some(description) = node.description().filter(|s| !s.trim().is_empty()) {
            attrs.push(("aria-description", description.to_owned()));
        }
        if is_text_field(node.role()) || node.role() == Role::ComboBox {
            text = node.value().filter(|s| !s.is_empty()).map(str::to_owned);
        }
        attrs.extend(states(node));
        let field = field_kind(node.role()).filter(|_| children.is_empty());
        if let Some(field) = field {
            leave_to_browser(field, &mut attrs);
        }
        MirrorNode {
            id: id.0,
            attrs,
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
    attrs.retain(|(name, _)| match *name {
        "aria-readonly" | "aria-multiline" => false,
        "role" => field != FieldKind::Password,
        _ => true,
    });
    if fixed {
        attrs.push(("readonly", String::new()));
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
pub fn passed_over(window: &WindowDom<'_>) -> HashSet<u64> {
    let mut over = HashSet::new();
    let mut stack = vec![window.document()];
    while let Some(node) = stack.pop() {
        if cambium::tab_passes_over(window.dom(), node) {
            over.insert(window.opaque_id(node));
        }
        stack.extend(window.dom_children(node));
    }
    over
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

fn field_kind(role: Role) -> Option<FieldKind> {
    match role {
        Role::TextInput => Some(FieldKind::Line),
        Role::MultilineTextInput => Some(FieldKind::Lines),
        Role::PasswordInput => Some(FieldKind::Password),
        _ => None,
    }
}

fn is_text_field(role: Role) -> bool {
    field_kind(role).is_some()
}

fn named_by_content(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::Link
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Tab
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::TreeItem
            | Role::ListItem
            | Role::Heading
            | Role::Cell
            | Role::GridCell
            | Role::ColumnHeader
            | Role::RowHeader
    )
}

fn label_role(role: Role) -> bool {
    matches!(
        role,
        Role::TextInput
            | Role::MultilineTextInput
            | Role::PasswordInput
            | Role::ComboBox
            | Role::Slider
            | Role::SpinButton
            | Role::Splitter
            | Role::Document
            | Role::Article
            | Role::Region
            | Role::Group
            | Role::Navigation
            | Role::Main
            | Role::Form
            | Role::Dialog
            | Role::AlertDialog
            | Role::List
            | Role::ListBox
            | Role::ListBoxOption
            | Role::Table
            | Role::Row
            | Role::TabList
            | Role::TabPanel
            | Role::Tree
            | Role::Menu
            | Role::MenuBar
            | Role::Toolbar
            | Role::RadioGroup
            | Role::ProgressIndicator
            | Role::Meter
            | Role::Image
            | Role::Canvas
            | Role::ColorWell
            | Role::GraphicsDocument
            | Role::GraphicsObject
            | Role::GraphicsSymbol
    )
}

/// ARIA has no role for a password, which is a text box that shows masked letters.
pub fn aria_role(role: Role) -> Option<&'static str> {
    match role {
        Role::PasswordInput => Some("textbox"),
        _ => document_session_api::a11y::accesskit_aria_role(role),
    }
}

fn states(node: &Node) -> Vec<(&'static str, String)> {
    let mut attrs = Vec::new();
    let mut push = |name, value: Option<String>| {
        if let Some(value) = value {
            attrs.push((name, value));
        }
    };
    let flag = |value: bool| value.then(|| "true".to_owned());
    if node.role() == Role::Heading {
        push("aria-level", node.level().map(|v| (v + 1).to_string()));
    }
    push("aria-modal", flag(node.is_modal()));
    push("aria-disabled", flag(node.is_disabled()));
    push("aria-selected", node.is_selected().map(|v| v.to_string()));
    push("aria-expanded", node.is_expanded().map(|v| v.to_string()));
    let toggled = node.toggled().map(|v| {
        match v {
            Toggled::True => "true",
            Toggled::False => "false",
            Toggled::Mixed => "mixed",
        }
        .to_owned()
    });
    push(
        if node.role() == Role::Button {
            "aria-pressed"
        } else {
            "aria-checked"
        },
        toggled,
    );
    if is_text_field(node.role()) {
        push(
            "aria-multiline",
            flag(node.role() == Role::MultilineTextInput),
        );
    }
    push("aria-readonly", flag(node.is_read_only()));
    push("aria-required", flag(node.is_required()));
    push(
        "aria-live",
        node.live().map(|v| {
            match v {
                Live::Off => "off",
                Live::Polite => "polite",
                Live::Assertive => "assertive",
            }
            .to_owned()
        }),
    );
    push(
        "aria-orientation",
        node.orientation().map(|v| {
            match v {
                Orientation::Horizontal => "horizontal",
                Orientation::Vertical => "vertical",
            }
            .to_owned()
        }),
    );
    push(
        "aria-haspopup",
        node.has_popup().map(|v| {
            match v {
                HasPopup::Menu => "menu",
                HasPopup::Listbox => "listbox",
                HasPopup::Tree => "tree",
                HasPopup::Grid => "grid",
                HasPopup::Dialog => "dialog",
            }
            .to_owned()
        }),
    );
    push(
        "aria-valuenow",
        node.numeric_value()
            .filter(|v| v.is_finite())
            .map(|v| v.to_string()),
    );
    push(
        "aria-valuemin",
        node.min_numeric_value()
            .filter(|v| v.is_finite())
            .map(|v| v.to_string()),
    );
    push(
        "aria-valuemax",
        node.max_numeric_value()
            .filter(|v| v.is_finite())
            .map(|v| v.to_string()),
    );
    attrs
}
#[cfg(test)]
mod tests;
