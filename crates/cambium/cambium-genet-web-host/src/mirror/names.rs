//! Where a reader of ARIA looks for what a node is called: in its label, or in the words that
//! stand in it.
use accesskit::{Node, Role};
use document_session_api::a11y::accesskit_name;

use super::MirrorNode;

/// The label and the words that an element with `role` gets, `children` being what is in it.
pub(super) fn called(
    node: &Node,
    role: Option<&str>,
    children: &[MirrorNode],
) -> (Option<String>, Option<String>) {
    let name = accesskit_name(node).filter(|name| !name.trim().is_empty());
    let Some(name) = name.map(str::to_owned) else {
        return (None, None);
    };
    let as_words = match role {
        // Nobody can name what has no role. The words in it are there by themselves.
        None if node.role() == Role::Label => true,
        None => return (None, None),
        // Nor these: what one is called is what it says.
        Some(
            "caption" | "code" | "definition" | "deletion" | "emphasis" | "insertion" | "mark"
            | "paragraph" | "strong" | "suggestion" | "term" | "time" | "tooltip",
        ) => {
            if holds_words(children) {
                return (None, None);
            }
            true
        },
        Some("alert" | "log" | "marquee" | "note" | "status" | "timer") => !holds_words(children),
        // What such a control holds says the name already.
        Some(
            "button" | "cell" | "checkbox" | "columnheader" | "gridcell" | "heading" | "link"
            | "listitem" | "menuitem" | "menuitemcheckbox" | "menuitemradio" | "radio"
            | "rowheader" | "switch" | "tab" | "treeitem",
        ) => !speaks(children),
        Some(_) => false,
    };
    match as_words {
        true => (None, Some(name)),
        false => (Some(name), None),
    }
}

/// Whether there are words in a node that stand there by themselves.
fn holds_words(children: &[MirrorNode]) -> bool {
    children.iter().any(|child| {
        child.role().is_none()
            && child.field.is_none()
            && (child.text.is_some() || holds_words(&child.children))
    })
}

/// Whether anything in a node has something to say.
fn speaks(children: &[MirrorNode]) -> bool {
    children.iter().any(|child| {
        child.text.is_some() || child.attr("aria-label").is_some() || speaks(&child.children)
    })
}
