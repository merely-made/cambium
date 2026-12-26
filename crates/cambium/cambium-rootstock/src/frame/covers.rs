//! What has opened over a box that scrolls, and so over its scroll bars.
use genet_scripted_dom::ScriptedDom;

use super::*;
use crate::OwnedLayout;
use crate::owned_layout::scrollbars::ScrollAxis;

type Rect = (f32, f32, f32, f32);

/// Where something lies over `container`. None while a dialog keeps that out of use.
pub(super) fn covers<State, T: crate::HostTree<State>>(
    runner: &T,
    (dom, view): (&ScriptedDom, &crate::WindowDom<'_>),
    layout: &OwnedLayout,
    container: NodeId,
) -> Option<Vec<Rect>> {
    let holds = |around: NodeId, node: NodeId| {
        std::iter::successors(Some(node), |at| dom.parent(*at)).any(|at| at == around)
    };
    if let Some(scope) = runner.modal_scope()
        && !holds(scope, container)
    {
        return None;
    }
    let open = runner.open_layers();
    let own = open.iter().rposition(|layer| holds(layer.node, container));
    let above = open.iter().skip(own.map_or(0, |own| own + 1));
    let over = above.filter(|layer| !holds(container, layer.node));
    Some(
        over.filter_map(|layer| layout.visible_rect(view, layer.node))
            .collect(),
    )
}

/// The stretches of a bar that nothing lies over.
pub(crate) fn uncovered(bar: Rect, axis: ScrollAxis, covers: &[Rect]) -> Vec<Rect> {
    let turned = |(x, y, width, height): Rect| match axis {
        ScrollAxis::Horizontal => (x, y, width, height),
        ScrollAxis::Vertical => (y, x, height, width),
    };
    let (start, side, length, thickness) = turned(bar);
    let mut left = vec![(start, start + length)];
    for (from, near, long, thick) in covers.iter().copied().map(turned) {
        if near >= side + thickness || near + thick <= side {
            continue;
        }
        left = left
            .into_iter()
            .flat_map(|(start, end)| [(start, end.min(from)), (start.max(from + long), end)])
            .filter(|(start, end)| end > start)
            .collect();
    }
    left.into_iter()
        .map(|(start, end)| turned((start, side, end - start, thickness)))
        .collect()
}

#[cfg(test)]
#[path = "covers/tests.rs"]
mod tests;
