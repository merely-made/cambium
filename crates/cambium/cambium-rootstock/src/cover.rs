//! What a pointer meets instead of an element, in words.
use crate::NodeId;
use layout_dom_api::{LayoutDom, LocalName, Namespace};

const TEXT_LIMIT: usize = 40;

/// What was hit in place of the target. None when the target or something in it was.
pub fn covered_by<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    target: NodeId,
    hit: Option<NodeId>,
) -> Option<String> {
    match hit {
        Some(hit) if within(dom, target, hit) => None,
        Some(hit) => Some(describe(dom, hit)),
        None => Some("nothing (no node is hit there)".to_string()),
    }
}

fn within<D: LayoutDom<NodeId = NodeId>>(dom: &D, target: NodeId, node: NodeId) -> bool {
    let mut current = Some(node);
    while let Some(id) = current {
        if id == target {
            return true;
        }
        current = dom.parent(id).or_else(|| dom.shadow_host(id));
    }
    false
}

/// An element as it is written, with the beginning of its text.
pub fn describe<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> String {
    let Some(name) = dom.element_name(node) else {
        return match dom.parent(node) {
            Some(parent) => format!("text in {}", describe(dom, parent)),
            None => format!("node {node:?}"),
        };
    };
    let mut out = format!("<{}", name.local);
    for attr in ["id", "class", "role"] {
        if let Some(value) = dom.attribute(node, &Namespace::from(""), &LocalName::from(attr)) {
            out.push_str(&format!(" {attr}=\"{value}\""));
        }
    }
    out.push('>');
    let mut text = String::new();
    collect_text(dom, node, &mut text);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !text.is_empty() {
        let quoted: String = text.chars().take(TEXT_LIMIT).collect();
        let more = if text.chars().count() > TEXT_LIMIT {
            "…"
        } else {
            ""
        };
        out.push_str(&format!(" \"{quoted}{more}\""));
    }
    out
}

fn collect_text<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId, out: &mut String) {
    if out.len() > TEXT_LIMIT * 4 {
        return;
    }
    if let Some(text) = dom.text(node) {
        out.push_str(text);
        out.push(' ');
    }
    for child in dom.dom_children(node) {
        collect_text(dom, child, out);
    }
}
