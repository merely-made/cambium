//! What a tree remembers, and what keys and presses do with that.
use super::*;

impl<Id> Default for TreeState<Id> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Id> TreeState<Id> {
    pub fn new() -> Self {
        Self {
            id: "cambium-tree".into(),
            label: "Tree".into(),
            expanded: Vec::new(),
            list: ListFocus::new(),
        }
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_selection_mode(mut self, mode: SelectionMode) -> Self {
        self.list.mode = mode;
        self
    }

    /// The item that has the focus, or that Tab stops at.
    pub fn active(&self) -> Option<&Id> {
        self.list.active.as_ref()
    }
}

impl<Id: Clone + Ord> TreeState<Id> {
    pub fn with_expanded(mut self, expanded: impl IntoIterator<Item = Id>) -> Self {
        self.expanded.clear();
        for id in expanded {
            self.set_expanded(&id, true);
        }
        self
    }

    pub fn with_selected(mut self, selected: Id) -> Self {
        self.list.select_only(selected);
        self
    }

    /// The selected item. If there are several, the first by name.
    pub fn selected(&self) -> Option<&Id> {
        self.all_selected().next()
    }

    pub fn all_selected(&self) -> impl ExactSizeIterator<Item = &Id> {
        self.list.selected.ids()
    }

    pub fn is_expanded(&self, id: &Id) -> bool {
        self.expanded.contains(id)
    }

    pub fn set_expanded(&mut self, id: &Id, expanded: bool) {
        if !expanded {
            self.expanded.retain(|open| open != id);
        } else if !self.is_expanded(id) {
            self.expanded.push(id.clone());
        }
    }

    pub fn toggle(&mut self, id: Id) {
        let expanded = !self.is_expanded(&id);
        self.set_expanded(&id, expanded);
    }

    /// Lets go of items that are gone, and says which are in sight now.
    pub(super) fn reconcile(&mut self, items: &[TreeItem<Id>]) -> Vec<Shown<Id>> {
        let mut all = BTreeSet::new();
        gather(items, &mut all);
        self.expanded.retain(|id| all.contains(id));
        self.list.selected.retain(|id| all.contains(id));
        let open: BTreeSet<&Id> = self.expanded.iter().collect();
        let in_sight = |id: Option<&Id>| shown_with(items, &open, id?);
        // An item that is out of sight leaves the focus to the closed one that holds it.
        let active = in_sight(self.active())
            .or_else(|| in_sight(self.selected()))
            .or_else(|| items.first().map(|item| &item.id));
        let active = active.cloned();
        let mut shown = Vec::new();
        show(items, &open, None, &mut shown);
        self.list.active = active;
        shown
    }

    pub(super) fn press(
        &mut self,
        shown: &[Shown<Id>],
        at: usize,
        mods: Modifiers,
    ) -> Option<ItemEvent<Id>> {
        let id = shown[at].id.clone();
        let how = self.list.press(shown, at, mods);
        if shown[at].open.is_some() && how == Pick::Only {
            self.toggle(id.clone());
        }
        Some(ItemEvent::Pressed(id))
    }

    pub(super) fn answer(
        &mut self,
        shown: &[Shown<Id>],
        event: &KeyEvent,
    ) -> Option<ItemEvent<Id>> {
        if event.prop.default_prevented() {
            return None;
        }
        let at = shown.place(self.active()?)?;
        let on = match event.reading_key() {
            Some(NamedKey::ArrowRight) => Some(true),
            Some(NamedKey::ArrowLeft) => Some(false),
            _ => None,
        };
        let to = match &event.key {
            _ if let Some(on) = on
                && !event.is_shortcut() =>
            {
                self.across(shown, at, on)
            },
            Key::Character(star) if star == "*" && !event.is_shortcut() => {
                let beside = shown.iter().filter(|item| item.parent == shown[at].parent);
                for item in beside.filter(|item| item.open.is_some()) {
                    self.set_expanded(&item.id, true);
                }
                at
            },
            _ => {
                let Went::Into(at) = self.list.answer(shown, event)? else {
                    return None;
                };
                let id = shown[at].id.clone();
                if shown[at].open.is_some() {
                    self.toggle(id.clone());
                }
                return Some(ItemEvent::Entered(id));
            },
        };
        self.list.go(shown, at, to, event);
        None
    }

    /// On opens an item and then goes into it. Back closes it, or goes to the one that holds it.
    fn across(&mut self, shown: &[Shown<Id>], at: usize, on: bool) -> usize {
        let item = &shown[at];
        match (item.open, on) {
            (Some(true), true) => return at + 1,
            (Some(open), _) if open != on => self.set_expanded(&item.id, on),
            (_, false) => return item.parent.unwrap_or(at),
            _ => {},
        }
        at
    }
}

impl<Id: Clone + Ord> Items for [Shown<Id>] {
    type Id = Id;
    const ROLE: &'static str = "treeitem";

    fn count(&self) -> usize {
        self.len()
    }

    fn id(&self, at: usize) -> &Id {
        &self[at].id
    }

    fn name(&self, at: usize) -> Option<&str> {
        Some(&self[at].label)
    }
}

impl<Id> TreeItem<Id> {
    pub fn new(id: Id, label: impl Into<String>) -> Self
    where
        Id: ToString,
    {
        let dom_id = id.to_string();
        Self {
            id,
            dom_id,
            label: label.into(),
            children: Vec::new(),
        }
    }

    pub fn with_dom_id(mut self, dom_id: impl Into<String>) -> Self {
        self.dom_id = dom_id.into();
        self
    }

    pub fn with_children(mut self, children: impl IntoIterator<Item = TreeItem<Id>>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

fn gather<'a, Id: Ord>(items: &'a [TreeItem<Id>], all: &mut BTreeSet<&'a Id>) {
    for item in items {
        assert!(
            all.insert(&item.id),
            "duplicate identity in TreeItem hierarchy"
        );
        gather(&item.children, all);
    }
}

fn show<Id: Clone + Ord>(
    items: &[TreeItem<Id>],
    open: &BTreeSet<&Id>,
    parent: Option<usize>,
    shown: &mut Vec<Shown<Id>>,
) {
    for item in items {
        let at = shown.len();
        let is_open = open.contains(&item.id);
        shown.push(Shown {
            id: item.id.clone(),
            label: item.label.clone(),
            parent,
            open: (!item.children.is_empty()).then_some(is_open),
        });
        if is_open {
            show(&item.children, open, Some(at), shown);
        }
    }
}

/// The item itself if it is in sight, or else the outermost closed one that holds it.
fn shown_with<'a, Id: Ord>(
    items: &'a [TreeItem<Id>],
    open: &BTreeSet<&Id>,
    id: &Id,
) -> Option<&'a Id> {
    items.iter().find_map(|item| {
        if item.id == *id {
            return Some(&item.id);
        }
        let inside = shown_with(&item.children, open, id)?;
        Some(if open.contains(&item.id) {
            inside
        } else {
            &item.id
        })
    })
}
