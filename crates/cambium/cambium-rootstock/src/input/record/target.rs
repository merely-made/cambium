//! Which part of a window something was done to, in words that have nothing private in them.
use cambium::MADE_ID_PREFIX;
use cambium::history::{PRIVATE_ATTRIBUTE, PartRef, Place, TargetRef};
use genet_render::a11y::document_role;
use genet_scripted_dom::NodeId;
use layout_dom_api::{LayoutDom as _, LocalName, Namespace};

use crate::WindowDom;
use crate::semantics::AUTHORED_KEY_ATTRIBUTES;

const CELLS: &[&str] = &["cell", "gridcell", "columnheader", "rowheader"];

/// Parts of a list, a menu or a table. They go by their place.
const ITEMS: &[&str] = &[
    "option",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "radio",
    "tab",
    "treeitem",
    "listitem",
    "row",
    "cell",
    "gridcell",
    "columnheader",
    "rowheader",
];

/// What such parts belong to.
const HOLDERS: &[&str] = &[
    "listbox",
    "menu",
    "menubar",
    "radiogroup",
    "tablist",
    "tree",
    "list",
    "table",
    "grid",
    "treegrid",
];

/// What else a person operates.
const CONTROLS: &[&str] = &[
    "button",
    "checkbox",
    "combobox",
    "link",
    "scrollbar",
    "searchbox",
    "separator",
    "slider",
    "spinbutton",
    "switch",
    "textbox",
];

/// The nearest control around `hit`, or the nearest part that says anything of itself.
pub(super) fn describe(view: &WindowDom<'_>, hit: NodeId, key_letters: usize) -> TargetRef {
    let path: Vec<_> = std::iter::successors(Some(hit), |&node| {
        view.parent(node).or_else(|| view.shadow_host(node))
    })
    .filter(|node| view.element_name(*node).is_some())
    .map(|node| (node, role(view, node)))
    .collect();
    let first = |from: usize, roles: &[&str]| {
        (from..path.len()).find(|at| path[*at].1.is_some_and(|role| roles.contains(&role)))
    };
    let is_private = |node| attribute(view, node, PRIVATE_ATTRIBUTE).is_some();
    let item = first(0, ITEMS);
    // The keys in there can be names or addresses.
    let closed = item.max(path.iter().rposition(|(node, _)| is_private(*node)));
    let part = |at: usize| PartRef {
        role: path[at].1,
        key: key(view, path[at].0, key_letters).filter(|_| closed.is_none_or(|end| at > end)),
    };
    let says_something = |at: &usize| part(*at) != PartRef::default();
    let control = first(0, CONTROLS).into_iter().chain(item).min();
    let Some(at) = control.or_else(|| (0..path.len()).find(says_something)) else {
        return TargetRef::default();
    };
    let own = part(at);
    let within = match item {
        Some(item) => first(item + 1, HOLDERS),
        None if own.key.is_some() => None,
        None => (at + 1..path.len()).find(|at| part(*at).key.is_some()),
    };
    TargetRef {
        part: own,
        at: item.map(|item| place(view, &path[item..])),
        within: within.map(part),
    }
}

fn attribute<'a>(view: &'a WindowDom<'_>, node: NodeId, name: &str) -> Option<&'a str> {
    view.attribute(node, &Namespace::default(), &LocalName::from(name))
}

fn role(view: &WindowDom<'_>, node: NodeId) -> Option<&'static str> {
    let role = document_role(view, node).aria_token();
    role.filter(|role| *role != "generic")
}

/// The key that the app gave this element, if it reads like one: a word in Latin letters, and no
/// sentence, path or address.
fn key(view: &WindowDom<'_>, node: NodeId, letters: usize) -> Option<String> {
    let mut names = AUTHORED_KEY_ATTRIBUTES.iter();
    let key = names.find_map(|name| attribute(view, node, name))?;
    let is_plain = |letter: u8| letter.is_ascii_alphanumeric() || b"-_.:".contains(&letter);
    let is_key = key.bytes().all(is_plain)
        && key.bytes().any(|letter| letter.is_ascii_alphabetic())
        && !key.starts_with(MADE_ID_PREFIX);
    (is_key && letters > 0).then(|| key.chars().take(letters).collect())
}

/// Where an item stands, by what it says of that or else by what comes before it.
fn place(view: &WindowDom<'_>, from_item: &[(NodeId, Option<&'static str>)]) -> Place {
    let said = |node, name| {
        let number = attribute(view, node, name)?.trim().parse::<u32>().ok();
        number.filter(|number| *number > 0)
    };
    let before = |node| {
        std::iter::successors(view.prev_sibling(node), |&node| view.prev_sibling(node))
            .filter(|node| view.element_name(*node).is_some())
    };
    let nth = |among: usize| u32::try_from(among).map_or(u32::MAX, |among| among.saturating_add(1));
    let (item, role) = from_item[0];
    let is_a = |role: Option<&str>, roles: &[&str]| role.is_some_and(|role| roles.contains(&role));
    if is_a(role, CELLS) {
        let row = from_item.iter().find(|(_, role)| is_a(*role, &["row"]));
        let row = row.map_or(0, |(row, _)| {
            said(*row, "aria-rowindex").unwrap_or_else(|| nth(before(*row).count()))
        });
        return Place {
            item: row,
            column: Some(said(item, "aria-colindex").unwrap_or_else(|| nth(before(item).count()))),
        };
    }
    let kind = |node| (view.element_name(node), attribute(view, node, "role"));
    let like_it = || {
        before(item)
            .filter(|node| kind(*node) == kind(item))
            .count()
    };
    Place {
        item: said(item, "aria-posinset")
            .or_else(|| said(item, "aria-rowindex"))
            .unwrap_or_else(|| nth(like_it())),
        column: None,
    }
}
