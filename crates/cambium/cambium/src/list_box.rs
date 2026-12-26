//! A list of items to select from, one or several.
//!
//! Tab stops at it once. The arrow keys go through it, and letters find an item by its name. It
//! builds all its items, so a list of thousands is better as a [`DataGrid`](crate::DataGrid) of
//! one column.
use std::hash::Hash;
use std::rc::Rc;

use crate::list_focus::{Items, ListFocus, Went};
use crate::{
    AnyView, FieldSpec, FocusEvent, FocusPhase, GenetCtx, GenetElement, ItemEvent, KeyEvent, Keyed,
    PointerClick, SelectedItems, SelectionMode, View, el, focusable_if, on_click, on_focus, on_key,
    part,
};

/// An item of a list box or of a combo box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem<Id> {
    pub id: Id,
    pub label: String,
    /// More about it, behind its name.
    pub detail: Option<String>,
    /// Items next to each other that have the same group stand together under its name.
    pub group: Option<String>,
    pub disabled: bool,
}

impl<Id> ListItem<Id> {
    pub fn new(id: Id, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            detail: None,
            group: None,
            disabled: false,
        }
    }

    #[must_use]
    pub fn with_detail(self, detail: impl Into<String>) -> Self {
        Self {
            detail: Some(detail.into()),
            ..self
        }
    }

    #[must_use]
    pub fn in_group(self, group: impl Into<String>) -> Self {
        Self {
            group: Some(group.into()),
            ..self
        }
    }

    #[must_use]
    pub fn disabled(self, disabled: bool) -> Self {
        Self { disabled, ..self }
    }
}

impl<Id: Clone + Ord> Items for [ListItem<Id>] {
    type Id = Id;
    const ROLE: &'static str = "option";

    fn count(&self) -> usize {
        self.len()
    }

    fn id(&self, at: usize) -> &Id {
        &self[at].id
    }

    fn name(&self, at: usize) -> Option<&str> {
        let item = &self[at];
        (!item.disabled).then_some(&*item.label)
    }
}

/// What is selected in a list box, and where its focus is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListBox<Id> {
    /// Stands in the list while it has no items.
    pub empty: String,
    list: ListFocus<Id>,
}

impl<Id> Default for ListBox<Id> {
    fn default() -> Self {
        Self {
            empty: "No items".into(),
            list: ListFocus {
                page: 10,
                ..ListFocus::new()
            },
        }
    }
}

impl<Id: Clone + Ord> ListBox<Id> {
    pub fn new(mode: SelectionMode) -> Self {
        let mut list_box = Self::default();
        list_box.list.mode = mode;
        list_box
    }

    /// How far Page Up and Page Down go.
    #[must_use]
    pub fn with_page(mut self, page: usize) -> Self {
        self.list.page = page;
        self
    }

    #[must_use]
    pub fn with_selected(mut self, id: Id) -> Self {
        self.list.select_only(id);
        self
    }

    /// The item that has the focus, or had it last.
    pub fn active(&self) -> Option<&Id> {
        self.list.active.as_ref()
    }

    /// The selected item. If there are several, the first by id.
    pub fn selected(&self) -> Option<&Id> {
        self.list.selected.ids().next()
    }

    /// Also those that the list does not hold now, as when it only shows what a search found.
    pub fn all_selected(&self) -> impl ExactSizeIterator<Item = &Id> {
        self.list.selected.ids()
    }

    pub fn selection_mut(&mut self) -> &mut SelectedItems<Id> {
        &mut self.list.selected
    }

    fn press(&mut self, items: &[ListItem<Id>], at: usize, click: PointerClick) -> ItemEvent<Id> {
        self.list.press(items, at, click.modifiers);
        ItemEvent::Pressed(items[at].id.clone())
    }

    fn answer(&mut self, items: &[ListItem<Id>], event: &KeyEvent) -> Option<ItemEvent<Id>> {
        if event.prop.default_prevented() {
            return None;
        }
        match self.list.answer(items, event)? {
            Went::Into(at) => Some(ItemEvent::Entered(items[at].id.clone())),
            Went::To(_) => None,
        }
    }
}

/// Which part of a list an element is, for as long as it is there.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Part<Id> {
    Item(Id),
    /// The n-th group of this name.
    Group(String, usize),
}

/// Puts the rows of items into their groups. `row` builds one, by its place in the list.
pub(crate) fn grouped<Id, State, Action>(
    items: &[ListItem<Id>],
    mut row: impl FnMut(usize) -> RowView<State, Action>,
) -> Keyed<Part<Id>, RowView<State, Action>>
where
    Id: Clone + Eq + Hash + 'static,
    State: 'static,
    Action: 'static,
{
    let mut parts: Vec<(Part<Id>, RowView<State, Action>)> = Vec::new();
    let mut start = 0;
    for run in items.chunk_by(|a, b| a.group.is_some() && a.group == b.group) {
        let rows = (start..)
            .zip(run)
            .map(|(at, item)| (Part::Item(item.id.clone()), row(at)));
        start += run.len();
        let Some(group) = &run[0].group else {
            parts.extend(rows);
            continue;
        };
        let before = parts
            .iter()
            .filter(|(part, _)| matches!(part, Part::Group(name, _) if name == group))
            .count();
        // Its name is said by the group, so the heading is only for the eye.
        let heading = el::<_, State, Action>("div", group.clone())
            .attr("class", "list-group-name")
            .attr("aria-hidden", "true");
        let rows: Keyed<_, _> = rows.collect();
        let whole = el::<_, State, Action>("div", (heading, rows))
            .attr("class", "list-group")
            .attr("role", "group")
            .attr("aria-label", group.clone());
        parts.push((Part::Group(group.clone(), before), Box::new(whole)));
    }
    Keyed::new(parts)
}

pub(crate) type RowView<State, Action> = Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>;

/// What stands in an item: its name, and more about it behind that.
pub(crate) fn words<Id, State: 'static, Action: 'static>(
    item: &ListItem<Id>,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<Id, State, Action> {
    let part = |class: &'static str| {
        move |text: String| el::<_, State, Action>("span", text).attr("class", class)
    };
    let label = part("list-item-label")(item.label.clone());
    let detail = item.detail.clone().map(part("list-item-detail"));
    el("div", (label, detail)).attr("class", "list-item-words")
}

/// What a screen reader says of an item.
pub(crate) fn said<Id>(item: &ListItem<Id>) -> String {
    match &item.detail {
        Some(detail) => format!("{}, {detail}", item.label),
        None => item.label.clone(),
    }
}

pub type ListBoxView<Id> = Box<dyn AnyView<ListBox<Id>, ItemEvent<Id>, GenetCtx, GenetElement>>;

/// The list with the label and the notes of the form around it.
pub fn list_box<Id>(
    state: &ListBox<Id>,
    items: &[ListItem<Id>],
    spec: &FieldSpec,
) -> ListBoxView<Id>
where
    Id: Clone + Hash + Ord + 'static,
{
    list_box_with(state, items, spec, words)
}

/// Like [`list_box`], with something else than its name in each item. The name still is what a
/// screen reader says and what letters find.
pub fn list_box_with<Id, Content>(
    state: &ListBox<Id>,
    items: &[ListItem<Id>],
    spec: &FieldSpec,
    content: impl Fn(&ListItem<Id>) -> Content,
) -> ListBoxView<Id>
where
    Id: Clone + Hash + Ord + 'static,
    Content: View<ListBox<Id>, ItemEvent<Id>, GenetCtx, Element = GenetElement>,
{
    let stop = state.list.stop(items);
    let all: Rc<[ListItem<Id>]> = items.into();
    let rows = grouped(items, |at| {
        let item = &items[at];
        let is_selected = state.list.selected.has(&item.id);
        let mut row = el("div", content(item))
            .attr(
                "class",
                if is_selected {
                    "list-item selected"
                } else {
                    "list-item"
                },
            )
            .attr("role", "option")
            .attr("aria-label", said(item))
            .attr("aria-selected", if is_selected { "true" } else { "false" })
            .attr("tabindex", if stop == Some(at) { "0" } else { "-1" });
        let is_usable = !item.disabled && !spec.disabled;
        if item.disabled {
            row = row.attr("aria-disabled", "true");
        }
        let there = Rc::clone(&all);
        let row = on_click(row, move |state: &mut ListBox<Id>, click: PointerClick| {
            is_usable.then(|| state.press(&there, at, click))
        });
        let id = item.id.clone();
        let row = on_focus(row, move |state: &mut ListBox<Id>, focus: FocusEvent| {
            if focus.phase == FocusPhase::Gained {
                state.list.has_focus(&id);
            }
        });
        Box::new(focusable_if(row, is_usable))
    });
    // The list says this as its description.
    let empty = items.is_empty().then(|| {
        el::<_, ListBox<Id>, ItemEvent<Id>>("div", state.empty.clone())
            .attr("class", "list-empty")
            .attr("id", part("empty"))
            .attr("aria-hidden", "true")
    });
    let note = items.is_empty().then_some(("empty", &*state.empty));
    let mut list = el("div", (rows, empty))
        .attr("class", "list-box")
        .attr("role", "listbox");
    if state.list.mode == SelectionMode::Several {
        list = list.attr("aria-multiselectable", "true");
    }
    // With nothing in it that can have the focus, the list itself does.
    if stop.is_none() {
        list = list.attr("tabindex", "0");
    }
    let list = spec.tied(spec.marked(list), note);
    let list = on_key(list, move |state: &mut ListBox<Id>, event: KeyEvent| {
        state.answer(&all, &event)
    })
    .focusable(stop.is_none() && !spec.disabled);
    Box::new(spec.framed(list))
}

#[cfg(test)]
#[path = "list_box_tests.rs"]
mod tests;
