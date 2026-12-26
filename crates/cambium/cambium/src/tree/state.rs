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
            selection_mode: TreeSelectionMode::default(),
            active: None,
            selected: SelectedItems::default(),
            type_ahead: TypeAhead::default(),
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

    pub fn with_selection_mode(mut self, selection_mode: TreeSelectionMode) -> Self {
        self.selection_mode = selection_mode;
        self
    }

    /// The item that has the focus, or that Tab stops at.
    pub fn active(&self) -> Option<&Id> {
        self.active.as_ref()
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
        self.active = Some(selected.clone());
        self.selected.select(Pick::Only, selected, []);
        self
    }

    /// The selected item. If there are several, the first by name.
    pub fn selected(&self) -> Option<&Id> {
        self.selected.ids().next()
    }

    pub fn all_selected(&self) -> impl ExactSizeIterator<Item = &Id> {
        self.selected.ids()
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
        self.selected.retain(|id| all.contains(id));
        let open: BTreeSet<&Id> = self.expanded.iter().collect();
        let in_sight = |id: Option<&Id>| shown_with(items, &open, id?);
        // An item that is out of sight leaves the focus to the closed one that holds it.
        let active = in_sight(self.active.as_ref())
            .or_else(|| in_sight(self.selected.ids().next()))
            .or_else(|| items.first().map(|item| &item.id));
        let active = active.cloned();
        let mut shown = Vec::new();
        show(items, &open, None, &mut shown);
        self.active = active;
        shown
    }

    /// The focus has come to an item.
    pub(super) fn has_focus(&mut self, id: &Id) {
        self.active = Some(id.clone());
        if self.selection_mode == TreeSelectionMode::FollowsFocus {
            self.selected.select(Pick::Only, id.clone(), []);
        }
    }

    pub(super) fn press(
        &mut self,
        shown: &[Shown<Id>],
        at: usize,
        mods: Modifiers,
    ) -> Option<TreeEvent<Id>> {
        let item = &shown[at];
        self.active = Some(item.id.clone());
        let how = if self.selection_mode == TreeSelectionMode::Several {
            Pick::by_press(mods)
        } else {
            Pick::Only
        };
        self.select(how, shown, at);
        if item.open.is_some() && how == Pick::Only {
            self.toggle(item.id.clone());
        }
        Some(TreeEvent::Pressed(item.id.clone()))
    }

    fn select(&mut self, how: Pick, shown: &[Shown<Id>], at: usize) {
        let all = shown.iter().map(|item| item.id.clone());
        self.selected.select(how, shown[at].id.clone(), all);
    }

    pub(super) fn answer(
        &mut self,
        shown: &[Shown<Id>],
        event: &KeyEvent,
    ) -> Option<TreeEvent<Id>> {
        if event.prop.default_prevented() {
            return None;
        }
        let at = shown
            .iter()
            .position(|item| Some(&item.id) == self.active.as_ref())?;
        let several = self.selection_mode == TreeSelectionMode::Several;
        let mut told = None;
        let to = match &event.key {
            Key::Named(way @ (NamedKey::ArrowLeft | NamedKey::ArrowRight))
                if !event.is_shortcut() =>
            {
                self.across(shown, at, *way == NamedKey::ArrowRight)
            },
            Key::Character(star) if star == "*" && !event.is_shortcut() => {
                let beside = shown.iter().filter(|item| item.parent == shown[at].parent);
                for item in beside.filter(|item| item.open.is_some()) {
                    self.set_expanded(&item.id, true);
                }
                at
            },
            _ if several && Pick::is_all(event) => {
                self.selected
                    .select_all(shown.iter().map(|item| item.id.clone()));
                at
            },
            _ if self.type_ahead.take(event) => {
                let label = |index: usize| Some(shown[index].label.as_str());
                self.type_ahead
                    .find(Some(at), shown.len(), label)
                    .unwrap_or(at)
            },
            Key::Named(NamedKey::Enter) if event.presses() => {
                self.select(Pick::Only, shown, at);
                if shown[at].open.is_some() {
                    self.toggle(shown[at].id.clone());
                }
                told = Some(TreeEvent::Entered(shown[at].id.clone()));
                at
            },
            Key::Named(NamedKey::Space) if !event.mods.alt && !event.mods.meta => {
                let how = if several {
                    Pick::by_space(event.mods)
                } else {
                    Pick::Only
                };
                self.select(how, shown, at);
                at
            },
            _ => ListNavigation::new(shown.len()).go(event, Some(at), |_| true)?,
        };
        event.prevent_default();
        if to != at {
            self.has_focus(&shown[to].id);
            if several && event.mods.shift {
                self.select(Pick::Through, shown, to);
            }
            event.prop.request_item_focus(ItemFocus::At("treeitem", to));
        }
        told
    }

    /// Right opens an item and then goes into it. Left closes it, or goes to the one that holds
    /// it.
    fn across(&mut self, shown: &[Shown<Id>], at: usize, right: bool) -> usize {
        let item = &shown[at];
        match (item.open, right) {
            (Some(true), true) => return at + 1,
            (Some(open), _) if open != right => self.set_expanded(&item.id, right),
            (_, false) => return item.parent.unwrap_or(at),
            _ => {},
        }
        at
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
