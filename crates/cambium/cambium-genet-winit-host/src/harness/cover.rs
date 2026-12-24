use genet_scripted_dom::NodeId;
use layout_dom_api::{LayoutDom, LocalName, Namespace};

const TEXT_LIMIT: usize = 40;

pub(super) fn covered<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    target: NodeId,
    hit: Option<NodeId>,
) -> Option<String> {
    let covering = match hit {
        Some(hit) if within(dom, target, hit) => return None,
        Some(hit) => describe(dom, hit),
        None => "nothing (no node is hit there)".to_string(),
    };
    Some(format!(
        "{} is covered by {covering}",
        describe(dom, target)
    ))
}

pub(super) fn behind<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    target: NodeId,
    dialog: NodeId,
) -> String {
    let (target, dialog) = (describe(dom, target), describe(dom, dialog));
    format!("{target} is behind {dialog}")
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

fn describe<D: LayoutDom<NodeId = NodeId>>(dom: &D, node: NodeId) -> String {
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
