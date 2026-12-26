//! A tree of items that open and close, as a list of folders does.
//!
//! Tab stops at it once. The arrow keys go through it, open and close, and letters find an item
//! by its name.
use std::collections::BTreeSet;
use std::hash::Hash;
use std::rc::Rc;

use crate::runner::ItemFocus;
use crate::{
    Action, AnyView, ExpandEvent, FocusEvent, FocusPhase, GenetCtx, GenetElement, Key, KeyEvent,
    Keyed, ListNavigation, Modifiers, NamedKey, Pick, PointerClick, SelectedItems, TypeAhead, View,
    el, focusable, on_click, on_expand, on_focus, on_key,
};

#[path = "tree/state.rs"]
mod state;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeItem<Id> {
    pub id: Id,
    pub dom_id: String,
    pub label: String,
    pub children: Vec<TreeItem<Id>>,
}

/// What someone can select in a tree, and with what.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TreeSelectionMode {
    /// One item, by a press, Space or Enter.
    Explicit,
    /// The item that has the focus.
    #[default]
    FollowsFocus,
    /// Any number of items: Ctrl and Shift add to them, and so does Space.
    Several,
}

/// What someone did with an item, besides going to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeEvent<Id> {
    /// They pressed it.
    Pressed(Id),
    /// They pressed Enter on it.
    Entered(Id),
}

impl<Id> Action for TreeEvent<Id> {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeState<Id> {
    pub id: String,
    pub label: String,
    pub expanded: Vec<Id>,
    pub selection_mode: TreeSelectionMode,
    /// The item that has the focus, or where Tab stops.
    active: Option<Id>,
    selected: SelectedItems<Id>,
    type_ahead: TypeAhead,
}

/// An item that is in sight, since everything around it is open.
struct Shown<Id> {
    id: Id,
    label: String,
    /// Where the item that holds it is among those in sight.
    parent: Option<usize>,
    /// Whether it is open, if there is anything in it.
    open: Option<bool>,
}

type TreeView<Id> = Box<dyn AnyView<TreeState<Id>, TreeEvent<Id>, GenetCtx, GenetElement>>;

pub fn tree_view<Id>(
    state: &mut TreeState<Id>,
    items: &[TreeItem<Id>],
) -> impl View<TreeState<Id>, TreeEvent<Id>, GenetCtx, Element = GenetElement> + use<Id>
where
    Id: Clone + Hash + Ord + 'static,
{
    let shown: Rc<[Shown<Id>]> = state.reconcile(items).into();
    let mut nodes = Nodes {
        state,
        shown: &shown,
        next: 0,
    };
    let nodes = nodes.of(items, 1);
    let mut root = el("ul", nodes)
        .attr("id", state.id.clone())
        .attr("class", "tree-view")
        .attr("role", "tree")
        .attr("aria-label", state.label.clone());
    if state.selection_mode == TreeSelectionMode::Several {
        root = root.attr("aria-multiselectable", "true");
    }
    on_key(root, move |state: &mut TreeState<Id>, event: KeyEvent| {
        state.answer(&shown, &event)
    })
    .focusable(false)
}

/// Builds the items in sight, one after another.
struct Nodes<'a, Id> {
    state: &'a TreeState<Id>,
    shown: &'a Rc<[Shown<Id>]>,
    next: usize,
}

impl<Id> Nodes<'_, Id>
where
    Id: Clone + Hash + Ord + 'static,
{
    fn of(&mut self, items: &[TreeItem<Id>], level: usize) -> Keyed<Id, TreeView<Id>> {
        let beside = items.len();
        let nodes = items.iter().enumerate();
        Keyed::new(
            nodes
                .map(|(place, item)| (item.id.clone(), self.node(item, level, (place + 1, beside))))
                .collect(),
        )
    }

    fn node(
        &mut self,
        item: &TreeItem<Id>,
        level: usize,
        (place, beside): (usize, usize),
    ) -> TreeView<Id> {
        let at = self.next;
        self.next += 1;
        let open = self.shown[at].open;
        let is_active = self.state.active.as_ref() == Some(&item.id);
        let id = format!("{}-item-{}", self.state.id, sanitize(&item.dom_id));
        let label_id = format!("{id}-label");
        let label = el("span", item.label.clone())
            .attr("id", label_id.clone())
            .attr("class", "tree-label");
        let group = (open == Some(true)).then(|| {
            el("ul", self.of(&item.children, level + 1))
                .attr("class", "tree-group")
                .attr("role", "group")
        });
        let is_selected = self.state.selected.has(&item.id);
        let mut node = el("li", (label, group))
            .attr("id", id)
            .attr(
                "class",
                if is_active {
                    "tree-item active"
                } else {
                    "tree-item"
                },
            )
            .attr("role", "treeitem")
            .attr("tabindex", if is_active { "0" } else { "-1" })
            // Without this its name would take in everything that lies in it.
            .attr("aria-labelledby", label_id)
            .attr("aria-level", level.to_string())
            .attr("aria-posinset", place.to_string())
            .attr("aria-setsize", beside.to_string())
            .attr("aria-selected", if is_selected { "true" } else { "false" });
        if let Some(open) = open {
            node = node
                .attr("data-disclosure-control", "true")
                .attr("aria-expanded", if open { "true" } else { "false" });
        }
        let shown = Rc::clone(self.shown);
        let node = on_click(
            node,
            move |state: &mut TreeState<Id>, click: PointerClick| {
                // An item lies in the one above it, which must not hear of this.
                click.stop_propagation();
                state.press(&shown, at, click.modifiers)
            },
        );
        let id = item.id.clone();
        let node = on_expand(
            node,
            move |state: &mut TreeState<Id>, wants: ExpandEvent| {
                state.set_expanded(&id, wants.expanded);
            },
        )
        .enabled(open.is_some());
        let id = item.id.clone();
        let node = on_focus(node, move |state: &mut TreeState<Id>, focus: FocusEvent| {
            if focus.phase == FocusPhase::Gained {
                state.has_focus(&id);
            }
        });
        Box::new(focusable(node))
    }
}

pub(crate) fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "tree/tests.rs"]
mod tests;
