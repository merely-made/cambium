//! What someone gets to with the Tab key, the pointer or a request.
use std::collections::{HashMap, HashSet};

use accesskit::{Action, Node, Role};
use cambium::OperationKind;
use layout_dom_api::LayoutDom as _;
use uxtree::conformance::Target;
use uxtree::envelope::TreeAddress;

use super::Painted;
use super::window::{ROUNDING, Window, is_plain};
use crate::owned_layout::custom_leaf_key;
use crate::{HostTree, LeafRegistry, NodeId, cover};

/// How wide a window is that has to do without scrolling sideways, in px, by WCAG 1.4.10.
const NARROWEST: f32 = 320.0;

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

pub(super) fn is_field(said: &Node) -> bool {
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

/// What can be used and no scrolling shows as a whole, with how much of its width and height stays
/// out of view.
pub(super) fn cut_off<State>(
    window: &Window<'_>,
    tree: &impl HostTree<State>,
) -> HashMap<NodeId, [f64; 2]> {
    let is_used = |said: &Node| is_target(said) || said.supports_action(Action::Focus);
    let used = window
        .published()
        .filter(|(_, said)| is_used(said) && !said.is_disabled())
        .filter(|(node, _)| !window.is_whole(*node));
    let is_moved = |around| tree.wheel_target(around).is_some();
    let lost = used.filter_map(|(node, _)| {
        let lost = window.layout.out_of_reach(window.dom, node, is_moved)?;
        let lost = lost.map(|side| if side > ROUNDING { side.into() } else { 0.0 });
        (lost != [0.0; 2]).then_some((node, lost))
    });
    lost.collect()
}

/// The outermost of them. What lies in one is out of view for the same reason.
pub(super) fn outermost<T: Copy>(
    window: &Window<'_>,
    lost: &HashMap<NodeId, T>,
) -> Vec<(TreeAddress, T)> {
    let outermost = window.published().filter_map(|(node, _)| {
        let mut around = window.chain(node).skip(1);
        let by = lost.get(&node)?;
        (!around.any(|node| lost.contains_key(&node))).then(|| (window.address(node), *by))
    });
    outermost.collect()
}

/// What makes a window that scrolls down scroll sideways too, each with how far it reaches past
/// the window's edge. A narrow window may.
pub(super) fn too_wide(window: &Window<'_>) -> Vec<(TreeAddress, f64)> {
    let layout = window.layout;
    let (width, (sideways, down)) = (layout.viewport().0, layout.window_range());
    if width < NARROWEST || sideways <= ROUNDING || down <= ROUNDING {
        return Vec::new();
    }
    let edge = width - layout.viewport_scroll().0;
    let past = window.published().filter_map(|(node, said)| {
        let (x, _, width, _) = layout.uncut_rect(window.dom, node)?;
        let by = x + width - edge;
        (by > ROUNDING && !is_plain(said)).then_some((node, by.into()))
    });
    let found = outermost(window, &past.collect());
    match found.is_empty() {
        true => vec![(window.root, sideways.into())],
        false => found,
    }
}

/// What takes every press on a stop of the Tab key instead of it, if something does.
pub(super) fn over(window: &Window<'_>, stop: NodeId) -> Option<String> {
    let rect = window.layout.visible_rect(window.dom, stop)?;
    let covers = points(rect).map(|(x, y)| {
        let hit = window.layout.hit_test(window.dom, x, y)?;
        let is_around = window.chain(stop).any(|node| node == hit);
        let cover = cover::covered_by(window.dom, stop, Some(hit));
        cover.filter(|_| !is_around)
    });
    let covers = covers.collect::<Option<Vec<String>>>()?;
    covers.into_iter().nth(4)
}

/// Whether nothing of a stop can be seen for what is painted over it.
pub(super) fn is_hidden(window: &Window<'_>, painted: &Painted, stop: NodeId) -> bool {
    let rect = window.layout.visible_rect(window.dom, stop);
    let stretch = painted.stretches.get(&window.dom.opaque_id(stop));
    rect.zip(stretch).is_some_and(|(rect, stretch)| {
        let (x, y, width, height) = rect;
        let part = painted.canvas.part([x, y, x + width, y + height]);
        let is_over = |(x, y)| painted.canvas.is_hidden(&part, stretch.to, [x, y]);
        points(rect).all(is_over)
    })
}

/// Nine points spread over a rectangle, the fifth in its middle.
fn points((x, y, width, height): (f32, f32, f32, f32)) -> impl Iterator<Item = (f32, f32)> {
    let parts = [1.0 / 6.0, 0.5, 5.0 / 6.0];
    let across = move |down: f32| parts.map(|part| (x + width * part, y + height * down));
    parts.into_iter().flat_map(across)
}

/// Where the pointer can use something, in as many views as it takes to see it whole.
pub(super) struct Targets {
    labels: HashMap<NodeId, Vec<NodeId>>,
    found: Vec<(NodeId, Target)>,
    most: HashMap<NodeId, Most>,
}

/// The view that shows the most of a target.
struct Most {
    /// In `Targets::found`.
    at: usize,
    is_whole: bool,
    side: f64,
    is_exempt: bool,
}

impl Most {
    fn tells_more(&self, other: &Self) -> bool {
        let shown = |most: &Self| (most.is_whole, !most.is_exempt, most.side);
        shown(self) > shown(other)
    }
}

impl Targets {
    pub(super) fn of<State>(window: &Window<'_>, tree: &impl HostTree<State>) -> Self {
        Self {
            labels: labels(window, tree),
            found: Vec::new(),
            most: HashMap::new(),
        }
    }

    pub(super) fn look(&mut self, window: &Window<'_>, view: usize) {
        let mut order = Vec::new();
        let mut targets: HashMap<NodeId, Target> = HashMap::new();
        for (node, said) in window.published().filter(|(_, said)| is_target(said)) {
            let around = std::iter::once(&node).chain(self.labels.get(&node).into_iter().flatten());
            let places = around.filter_map(|node| place(window, *node, view));
            let both = |one: (Target, bool), other: (Target, bool)| {
                (union(one.0, other.0), one.1 && other.1)
            };
            let Some((mut target, is_whole)) = places.reduce(both) else {
                continue;
            };
            target.is_exempt = is_in_a_line(window, node, said);
            target.is_cut = !is_whole;
            order.push((node, is_whole));
            targets.insert(node, target);
        }
        // What holds other targets, as a branch of a tree does, has only what they leave.
        let mut held: HashMap<NodeId, Vec<Target>> = HashMap::new();
        for (node, _) in &order {
            let around = window.chain(*node).skip(1);
            for outer in around.filter(|outer| targets.contains_key(outer)) {
                held.entry(outer).or_default().push(targets[node]);
            }
        }
        for (outer, held) in held {
            let is_place = window.said(outer).is_some_and(is_only_a_place);
            let target = targets.get_mut(&outer).expect("it holds some");
            *target = left_by(&held, *target);
            target.is_exempt |= is_place;
        }
        for (node, is_whole) in order {
            let target = targets[&node];
            let here = Most {
                at: self.found.len(),
                is_whole,
                side: least_side(&target),
                is_exempt: target.is_exempt,
            };
            if self
                .most
                .get(&node)
                .is_none_or(|most| here.tells_more(most))
            {
                self.most.insert(node, here);
            }
            self.found.push((node, target));
        }
    }

    /// Whether this is one that wasn't in view as a whole yet.
    pub(super) fn lacks(&self, window: &Window<'_>, node: NodeId) -> bool {
        let is_whole = self.most.get(&node).is_some_and(|most| most.is_whole);
        window.said(node).is_some_and(is_target) && !is_whole
    }

    /// All of them. Each counts where it shows the most, and is only beside others elsewhere. What
    /// never shows as a whole has no size of its own.
    pub(super) fn found(
        self,
        window: &Window<'_>,
        cut_off: &HashMap<NodeId, [f64; 2]>,
    ) -> Vec<(TreeAddress, Target)> {
        let found = self.found.into_iter().enumerate();
        let judged = found.map(|(at, (node, mut target))| {
            target.is_exempt |= self.most[&node].at != at || cut_off.contains_key(&node);
            (window.address(node), target)
        });
        judged.collect()
    }
}

/// Whether a press only takes the focus there, as in a cell that can't be chosen by itself. A
/// target in it does the same.
fn is_only_a_place(said: &Node) -> bool {
    let is_cell = matches!(
        said.role(),
        Role::Cell | Role::GridCell | Role::RowHeader | Role::ColumnHeader
    );
    is_cell && said.is_selected().is_none()
}

fn least_side(target: &Target) -> f64 {
    target.width.min(target.height)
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
    !said.is_disabled() && pressed.iter().any(|action| said.supports_action(*action))
}

/// The labels whose press goes to a control.
fn labels<State>(window: &Window<'_>, tree: &impl HostTree<State>) -> HashMap<NodeId, Vec<NodeId>> {
    let mut labels: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for label in window.order.iter() {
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

/// What is in view of an element, and whether that is all of it.
fn place(window: &Window<'_>, node: NodeId, view: usize) -> Option<(Target, bool)> {
    let (x, y, width, height) = window.layout.visible_rect(window.dom, node)?;
    let target = Target {
        view,
        x: x.into(),
        y: y.into(),
        width: width.into(),
        height: height.into(),
        is_exempt: false,
        is_cut: false,
    };
    Some((target, window.is_whole(node)))
}

fn union(one: Target, other: Target) -> Target {
    let (x, y) = (one.x.min(other.x), one.y.min(other.y));
    Target {
        view: one.view,
        x,
        y,
        width: (one.x + one.width).max(other.x + other.width) - x,
        height: (one.y + one.height).max(other.y + other.height) - y,
        is_exempt: one.is_exempt || other.is_exempt,
        is_cut: one.is_cut || other.is_cut,
    }
}

/// The largest part of a target that the ones in it leave.
fn left_by(held: &[Target], outer: Target) -> Target {
    let mut left = vec![outer];
    for inner in held {
        let mut parts: Vec<Target> = Vec::new();
        for part in left.iter().flat_map(|part| beside(*inner, *part)) {
            if !parts.iter().any(|other| is_in(part, *other)) {
                parts.retain(|other| !is_in(*other, part));
                parts.push(part);
            }
        }
        left = parts;
    }
    let larger = |one: Target, other: Target| match least_side(&other) > least_side(&one) {
        true => other,
        false => one,
    };
    // When nothing is left, every press goes to the inner ones.
    let none = Target {
        is_exempt: true,
        ..outer
    };
    left.into_iter().reduce(larger).unwrap_or(none)
}

fn ends(target: Target) -> (f64, f64) {
    (target.x + target.width, target.y + target.height)
}

fn is_in(inner: Target, outer: Target) -> bool {
    let ((right, bottom), (outer_right, outer_bottom)) = (ends(inner), ends(outer));
    inner.x >= outer.x && inner.y >= outer.y && right <= outer_right && bottom <= outer_bottom
}

/// What one rectangle leaves of another over, under and beside it.
fn beside(inner: Target, outer: Target) -> impl Iterator<Item = Target> {
    let ((right, bottom), (inner_right, inner_bottom)) = (ends(outer), ends(inner));
    let part = |x: f64, y: f64, right: f64, bottom: f64| Target {
        x,
        y,
        width: right - x,
        height: bottom - y,
        ..outer
    };
    let parts = [
        part(outer.x, outer.y, right, bottom.min(inner.y)),
        part(outer.x, outer.y.max(inner_bottom), right, bottom),
        part(outer.x, outer.y, right.min(inner.x), bottom),
        part(outer.x.max(inner_right), outer.y, right, bottom),
    ];
    parts.into_iter().filter(|part| least_side(part) > 0.0)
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
