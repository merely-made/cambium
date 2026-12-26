//! What the author wrote, where the published tree has it mended or left out.
use std::collections::HashMap;

use accesskit::{Action, Node, Role};
use layout_dom_api::LayoutDom as _;
use uxtree::conformance::Written;
use uxtree::envelope::TreeAddress;

use super::window::{Window, is_plain};
use crate::NodeId;
use crate::semantics::AUTHORED_KEY_ATTRIBUTES;

pub(super) fn keys(window: &Window<'_>) -> HashMap<TreeAddress, String> {
    let key = |node| {
        let mut names = AUTHORED_KEY_ATTRIBUTES.iter();
        names.find_map(|name| window.attr(node, name))
    };
    let published = window.published();
    let keyed = published.filter_map(|(node, _)| Some((window.address(node), key(node)?.into())));
    keyed.collect()
}

/// The words painted in each control. Those of another control in it are its own.
pub(super) fn shown(window: &Window<'_>) -> HashMap<TreeAddress, String> {
    let mut shown: HashMap<TreeAddress, String> = HashMap::new();
    for node in window.order.iter().filter(|node| window.is_text(**node)) {
        let Some(words) = window
            .dom
            .text(*node)
            .filter(|text| !text.trim().is_empty())
        else {
            continue;
        };
        if !window.layout.rendered_visible(window.dom, *node) {
            continue;
        }
        if let Some(control) = control_of(window, *node) {
            let said = shown.entry(window.address(control)).or_default();
            said.push(' ');
            said.push_str(words);
        }
    }
    shown
}

/// The control that a text labels, unless it is only there to be looked at.
fn control_of(window: &Window<'_>, text: NodeId) -> Option<NodeId> {
    for node in window.chain(text).skip(1) {
        if window.attr(node, "aria-hidden") == Some("true") {
            return None;
        }
        if let Some(said) = window.said(node).filter(|said| !is_wording(said)) {
            return said.supports_action(Action::Click).then_some(node);
        }
    }
    None
}

/// Whether an element is only a part of the words around it.
fn is_wording(said: &Node) -> bool {
    use Role::*;
    let role = said.role();
    is_plain(said)
        || matches!(
            role,
            Code | Emphasis | Label | Mark | Paragraph | Strong | Time
        ) && !said.supports_action(Action::Click)
}

/// Attributes that name other elements.
const RELATIONS: [&str; 8] = [
    "aria-activedescendant",
    "aria-controls",
    "aria-describedby",
    "aria-details",
    "aria-errormessage",
    "aria-flowto",
    "aria-labelledby",
    "aria-owns",
];

/// The ids in the window, and whether what has them is published.
type Named<'a> = HashMap<&'a str, bool>;

pub(super) fn written(window: &Window<'_>) -> Vec<(TreeAddress, Written)> {
    let mut named = Named::new();
    for node in window.order.iter() {
        if let Some(id) = window.attr(*node, "id") {
            *named.entry(id).or_default() |= window.said(*node).is_some();
        }
    }
    let mut written = Vec::new();
    for node in window.order.iter() {
        let speaker = |node: &NodeId| window.said(*node).is_some();
        let Some(speaker) = window.chain(*node).find(speaker) else {
            continue;
        };
        let mut say = |what| written.push((window.address(speaker), what));
        for id in dangling(window, *node, &named) {
            say(id);
        }
        if speaker == *node {
            missing(window, *node).map(&mut say);
            unheard(window, *node).map(&mut say);
        }
    }
    written
}

fn dangling(window: &Window<'_>, node: NodeId, named: &Named<'_>) -> Vec<Written> {
    let is_closed = |name| window.attr(node, name) == Some("false");
    let may_be_gone = is_closed("aria-expanded")
        || is_closed("aria-selected")
        || window.attr(node, "aria-haspopup").is_some();
    let is_label = window
        .dom
        .element_name(node)
        .is_some_and(|name| &*name.local == "label");
    let own = is_label.then_some("for");
    let mut dangling = Vec::new();
    for attribute in RELATIONS.into_iter().chain(own) {
        if attribute == "aria-controls" && may_be_gone {
            continue;
        }
        // A list only says which option is highlighted if that can be heard.
        let is_there = |id: &str| {
            let is_published = named.get(id);
            is_published.is_some_and(|said| *said || attribute != "aria-activedescendant")
        };
        let ids = window.attr(node, attribute).unwrap_or_default();
        for id in ids.split_ascii_whitespace().filter(|id| !is_there(id)) {
            dangling.push(Written::Dangling {
                attribute,
                id: id.to_owned(),
            });
        }
    }
    dangling
}

/// A state that the author's own role can't do without. HTML's elements have theirs.
fn missing(window: &Window<'_>, node: NodeId) -> Option<Written> {
    let role = window.attr(node, "role")?.split_ascii_whitespace().next()?;
    let state = match role {
        "checkbox" | "switch" | "radio" | "menuitemcheckbox" | "menuitemradio" => "aria-checked",
        "combobox" => "aria-expanded",
        "heading" => "aria-level",
        "slider" | "scrollbar" | "meter" => "aria-valuenow",
        "separator" if window.said(node)?.supports_action(Action::Focus) => "aria-valuenow",
        _ => return None,
    };
    window
        .attr(node, state)
        .is_none()
        .then_some(Written::Missing(state))
}

/// A name on something that can't have one.
fn unheard(window: &Window<'_>, node: NodeId) -> Option<Written> {
    use Role::*;
    let said = window.said(node)?;
    let can_be_named = match said.role() {
        Caption | Code | ContentDeletion | ContentInsertion | Definition | Emphasis | Mark
        | Paragraph | Strong | Suggestion | Term | Time | Tooltip | Label => false,
        _ => !is_plain(said) || said.supports_action(Action::Focus),
    };
    let names = ["aria-label", "aria-labelledby"];
    let name = names
        .into_iter()
        .find(|name| window.attr(node, name).is_some());
    name.filter(|_| !can_be_named).map(Written::Unheard)
}
