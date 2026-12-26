//! The cells of a grid. Each stands for what it holds until someone goes in.
use super::*;

const CELLS: [&str; 3] = ["gridcell", "columnheader", "rowheader"];

/// Where a key finds the focus in the cell of a grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InCell {
    /// On the cell, and it holds no control.
    Plain,
    /// On the cell, and there are controls in it.
    Above,
    /// On the one control that the cell consists of. `uses_key` says that the key presses it.
    Sole { uses_key: bool },
    /// On something in the cell that has its own keys.
    Within,
}

/// Whether this is a cell that can have the focus.
fn is_cell(dom: &ScriptedDom, node: NodeId) -> bool {
    attr(dom, node, "role").is_some_and(|role| CELLS.contains(&role))
        && attr(dom, node, crate::FOCUSABLE_ATTRIBUTE).is_some()
}

fn cell_around(dom: &ScriptedDom, node: NodeId) -> Option<NodeId> {
    layers::chain(dom, node).find(|node| is_cell(dom, *node))
}

/// Whether an element is hidden or turned off, and with it everything in it.
pub(super) fn is_out_of_use(dom: &ScriptedDom, node: NodeId) -> bool {
    hides(dom, node) || is_aria_hidden(dom, node) || attr(dom, node, DISABLED_ATTRIBUTE).is_some()
}

/// What can have the focus inside a cell.
pub(super) fn controls_in(dom: &ScriptedDom, cell: NodeId) -> Vec<NodeId> {
    let mut controls = Vec::new();
    for child in dom.dom_children(cell) {
        if is_out_of_use(dom, child) {
            continue;
        }
        if attr(dom, child, crate::FOCUSABLE_ATTRIBUTE).is_some() {
            controls.push(child);
        }
        controls.extend(controls_in(dom, child));
    }
    controls
}

/// Whether Enter or Space is all that a control has a use for.
pub(super) fn is_only_pressed(dom: &ScriptedDom, control: NodeId) -> bool {
    let name = dom.element_name(control);
    match attr(dom, control, "role") {
        Some(role) => matches!(role, "button" | "checkbox" | "link" | "radio" | "switch"),
        None => name.is_some_and(|name| matches!(name.local.as_ref(), "a" | "button")),
    }
}

/// Whether there is anything to read in an element besides a control and its label.
fn says_more(dom: &ScriptedDom, node: NodeId, control: NodeId) -> bool {
    let labels = attr(dom, control, "aria-labelledby").unwrap_or_default();
    dom.dom_children(node).any(|child| {
        let id = attr(dom, child, "id");
        let is_label = id.is_some_and(|id| labels.split_whitespace().any(|label| label == id));
        let is_passed = child == control || is_label;
        !is_passed
            && !hides(dom, child)
            && !is_aria_hidden(dom, child)
            && (dom.text(child).is_some_and(|text| !text.trim().is_empty())
                || attr(dom, child, "aria-label").is_some()
                || says_more(dom, child, control))
    })
}

/// What has the focus for a cell: the control that it consists of, if keys only ever press that,
/// and otherwise the cell. Assistive technology says what a control is only when that has the
/// focus.
pub(super) fn stand_in(dom: &ScriptedDom, cell: NodeId) -> NodeId {
    match controls_in(dom, cell)[..] {
        [control] if is_only_pressed(dom, control) && !says_more(dom, cell, control) => control,
        _ => cell,
    }
}

/// The cell that someone has gone into from its grid.
pub(super) fn opened(dom: &ScriptedDom, focus: NodeId) -> Option<NodeId> {
    // It can be gone, right after a rebuild.
    let cell = dom.is_live(focus).then(|| cell_around(dom, focus))??;
    (cell != focus && stand_in(dom, cell) != focus).then_some(cell)
}

/// If a node is a cell that nobody has gone into, the one thing in it that Tab can stop at.
pub(super) fn closed(dom: &ScriptedDom, node: NodeId, opened: Option<NodeId>) -> Option<NodeId> {
    (opened != Some(node) && is_cell(dom, node)).then(|| stand_in(dom, node))
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    /// What takes the focus when it is meant for a node. A control in a cell that was turned off
    /// gives it back to the cell.
    pub(super) fn focus_goes_to(&self, node: NodeId) -> NodeId {
        let dom = self.dom.borrow();
        let is_off = disabled::disabled_at(&dom, node).is_some();
        let cell = cell_around(&dom, node).filter(|cell| is_off || *cell == node);
        cell.map_or(node, |cell| stand_in(&dom, cell))
    }

    /// The cell around the focus, and where in it a key finds the focus.
    pub(super) fn in_cell(&self, focus: NodeId, key: &Key) -> Option<(NodeId, InCell)> {
        let dom = self.dom.borrow();
        let cell = cell_around(&dom, focus)?;
        let place = if cell == focus {
            match controls_in(&dom, cell)[..] {
                [] => InCell::Plain,
                _ => InCell::Above,
            }
        } else if stand_in(&dom, cell) == focus {
            let uses_key = semantic_activation_matches(&dom, focus, key);
            InCell::Sole { uses_key }
        } else {
            InCell::Within
        };
        Some((cell, place))
    }
}

#[cfg(test)]
#[path = "cells_tests.rs"]
mod tests;
