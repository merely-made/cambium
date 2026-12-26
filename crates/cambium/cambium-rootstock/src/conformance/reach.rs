//! What someone gets to with the Tab key, the pointer or a request.
use std::collections::{HashMap, HashSet};

use accesskit::{Action, Node, Role};
use cambium::OperationKind;
use layout_dom_api::LayoutDom as _;
use uxtree::conformance::Target;
use uxtree::envelope::TreeAddress;

use super::canvas::Canvas;
use super::seen::Stretches;
use super::window::Window;
use crate::owned_layout::custom_leaf_key;
use crate::{HostTree, LeafRegistry, NodeId, cover};

const ACTIONS: [Action; 10] = [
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

fn is_field(said: &Node) -> bool {
    said.supports_action(Action::SetTextSelection)
}

/// What is offered and nothing takes. A request goes the same ways in `frame/accessibility`.
pub(super) fn unrouted<State>(
    window: &Window<'_>,
    tree: &impl HostTree<State>,
    leaves: &LeafRegistry<u64>,
) -> Vec<(TreeAddress, Action)> {
    let focusable: HashSet<NodeId> = tree.focusables().into_iter().collect();
    let mut unrouted = Vec::new();
    for (node, said) in window.published() {
        // What paints itself answers for itself.
        let is_leaf = custom_leaf_key(window.dom, node).is_some_and(|key| leaves.contains(&key));
        if said.is_disabled() || is_leaf {
            continue;
        }
        let takes = |kind| tree.takes_operation(node, kind);
        let is_taken = |action| match action {
            Action::Click => {
                tree.takes_click(node)
                    || is_field(said)
                    || crate::frame::is_in_table(said.role()) && focusable.contains(&node)
                    || said.is_expanded().is_some() && takes(OperationKind::Expand)
            },
            Action::Focus => focusable.contains(&node),
            Action::Increment | Action::Decrement => {
                takes(OperationKind::Step) || tree.takes_value(node)
            },
            Action::Expand | Action::Collapse => {
                takes(OperationKind::Expand) || tree.takes_click(node)
            },
            Action::SetValue if !is_field(said) => tree.takes_value(node),
            Action::ShowContextMenu => {
                let menu = tree.operation_target(node, OperationKind::ContextMenu);
                menu.is_some()
            },
            _ => tree.takes_edit(node),
        };
        let offered = ACTIONS
            .iter()
            .filter(|action| said.supports_action(**action));
        for action in offered.filter(|action| !is_taken(**action)) {
            unrouted.push((window.address(node), *action));
        }
    }
    unrouted
}

/// Which stops of the Tab key lie altogether under something else, and under what. What can be seen
/// through covers nothing.
pub(super) fn covered(
    window: &Window<'_>,
    canvas: &Canvas,
    stretches: &Stretches,
    stops: &[NodeId],
) -> Vec<(TreeAddress, String)> {
    let mut covered = Vec::new();
    for stop in stops {
        // What is out of view gets scrolled into it with the focus.
        let Some(rect) = window.layout.visible_rect(window.dom, *stop) else {
            continue;
        };
        let Some(stretch) = stretches.get(&window.dom.opaque_id(*stop)) else {
            continue;
        };
        let (x, y, width, height) = rect;
        let part = canvas.part([x, y, x + width, y + height]);
        let covers = points(rect).map(|(x, y)| {
            if !canvas.is_hidden(&part, stretch.to, [x, y]) {
                return None;
            }
            let hit = window.layout.hit_test(window.dom, x, y)?;
            let is_around = window.chain(*stop).any(|node| node == hit);
            let cover = cover::covered_by(window.dom, *stop, Some(hit));
            cover.filter(|_| !is_around)
        });
        if let Some(covers) = covers.collect::<Option<Vec<String>>>() {
            let middle = covers.into_iter().nth(4).expect("nine points");
            covered.push((window.address(*stop), middle));
        }
    }
    covered
}

/// Nine points spread over a rectangle, the fifth in its middle.
fn points((x, y, width, height): (f32, f32, f32, f32)) -> impl Iterator<Item = (f32, f32)> {
    let parts = [1.0 / 6.0, 0.5, 5.0 / 6.0];
    let across = move |down: f32| parts.map(|part| (x + width * part, y + height * down));
    parts.into_iter().flat_map(across)
}

/// Where the pointer can use something.
pub(super) fn targets<State>(
    window: &Window<'_>,
    tree: &impl HostTree<State>,
) -> Vec<(TreeAddress, Target)> {
    let labels = labels(window, tree);
    let mut order = Vec::new();
    let mut targets: HashMap<NodeId, Target> = HashMap::new();
    for (node, said) in window.published() {
        if !is_target(said) || said.is_disabled() {
            continue;
        }
        let around = std::iter::once(&node).chain(labels.get(&node).into_iter().flatten());
        let places = around.filter_map(|node| place(window, *node));
        if let Some(mut target) = places.reduce(union) {
            target.is_exempt |= is_in_a_line(window, node, said);
            order.push(node);
            targets.insert(node, target);
        }
    }
    // What holds other targets below its own part, as a branch of a tree does, ends where they
    // begin.
    for node in &order {
        let inner = targets[node];
        for around in window.chain(*node).skip(1) {
            if let Some(outer) = targets.get_mut(&around)
                && inner.y > outer.y
            {
                outer.height = outer.height.min(inner.y - outer.y);
            }
        }
    }
    let placed = order
        .iter()
        .map(|node| (window.address(*node), targets[node]));
    placed.collect()
}

fn is_target(said: &Node) -> bool {
    let pressed = [
        Action::Click,
        Action::Expand,
        Action::Collapse,
        Action::Increment,
        Action::SetValue,
        Action::SetTextSelection,
    ];
    pressed.iter().any(|action| said.supports_action(*action))
}

/// The labels whose press goes to a control.
fn labels<State>(window: &Window<'_>, tree: &impl HostTree<State>) -> HashMap<NodeId, Vec<NodeId>> {
    let mut labels: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for label in &window.order {
        let name = window.dom.element_name(*label);
        if !name.is_some_and(|name| &*name.local == "label") {
            continue;
        }
        let Some(control) = tree.focus_target(*label) else {
            continue;
        };
        let is_named = window
            .attr(*label, "for")
            .is_some_and(|id| window.attr(control, "id") == Some(id));
        if is_named || window.chain(control).any(|node| node == *label) {
            labels.entry(control).or_default().push(*label);
        }
    }
    labels
}

fn place(window: &Window<'_>, node: NodeId) -> Option<Target> {
    let (x, y, width, height) = window.layout.painted_rect(window.dom, node)?;
    let (_, _, seen_width, seen_height) = window.layout.visible_rect(window.dom, node)?;
    Some(Target {
        x: x.into(),
        y: y.into(),
        width: width.into(),
        height: height.into(),
        is_exempt: seen_width < width - 0.5 || seen_height < height - 0.5,
    })
}

fn union(one: Target, other: Target) -> Target {
    let (x, y) = (one.x.min(other.x), one.y.min(other.y));
    Target {
        x,
        y,
        width: (one.x + one.width).max(other.x + other.width) - x,
        height: (one.y + one.height).max(other.y + other.height) - y,
        is_exempt: one.is_exempt || other.is_exempt,
    }
}

/// Whether a link stands among other words.
fn is_in_a_line(window: &Window<'_>, node: NodeId, said: &Node) -> bool {
    let display = window.layout.computed_value(node, "display");
    said.role() == Role::Link
        && display.as_deref() == Some("inline")
        && window.dom.parent(node).is_some_and(|around| {
            let mut beside = window.dom.dom_children(around);
            beside.any(|text| {
                window
                    .dom
                    .text(text)
                    .is_some_and(|text| !text.trim().is_empty())
            })
        })
}
