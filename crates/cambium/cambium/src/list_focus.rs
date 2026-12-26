//! A list that Tab stops at once: the item with the focus, and the items that are selected.
use crate::runner::ItemFocus;
use crate::{
    Action, Key, KeyEvent, ListNavigation, Modifiers, NamedKey, Pick, SelectedItems, TypeAhead,
};

/// What someone can select in a list, and with what.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionMode {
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
pub enum ItemEvent<Id> {
    /// They pressed it.
    Pressed(Id),
    /// They pressed Enter on it.
    Entered(Id),
}

impl<Id> Action for ItemEvent<Id> {}

/// The items of a list, in their order.
pub(crate) trait Items {
    type Id: Clone + Ord;
    /// What the items say they are.
    const ROLE: &'static str;

    fn count(&self) -> usize;
    fn id(&self, at: usize) -> &Self::Id;
    /// `None` for an item that is out of use.
    fn name(&self, at: usize) -> Option<&str>;

    fn in_use(&self) -> impl Iterator<Item = Self::Id> {
        let all = (0..self.count()).filter(|at| self.name(*at).is_some());
        all.map(|at| self.id(at).clone())
    }

    fn place(&self, id: &Self::Id) -> Option<usize> {
        (0..self.count()).find(|at| self.id(*at) == id)
    }
}

/// Where a key leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Went {
    To(usize),
    /// Enter was pressed on the item, which selects it.
    Into(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ListFocus<Id> {
    pub mode: SelectionMode,
    /// How far Page Up and Page Down go. At 0 those keys are left alone.
    pub page: usize,
    /// The item that has the focus, or that Tab stops at.
    pub active: Option<Id>,
    pub selected: SelectedItems<Id>,
    pub type_ahead: TypeAhead,
}

impl<Id> ListFocus<Id> {
    pub fn new() -> Self {
        Self {
            mode: SelectionMode::default(),
            page: 0,
            active: None,
            selected: SelectedItems::default(),
            type_ahead: TypeAhead::default(),
        }
    }
}

impl<Id: Clone + Ord> ListFocus<Id> {
    pub fn select_only(&mut self, id: Id) {
        self.active = Some(id.clone());
        self.selected.select(Pick::Only, id, []);
    }

    /// Where Tab stops: at the item that had the focus, or else at the first selected one.
    pub fn stop<I>(&self, items: &I) -> Option<usize>
    where
        I: Items<Id = Id> + ?Sized,
    {
        let usable = |at: &usize| items.name(*at).is_some();
        let active = self.active.as_ref().and_then(|id| items.place(id));
        let mut all = (0..items.count()).filter(usable);
        let first = all.clone().next();
        active
            .filter(usable)
            .or_else(|| all.find(|at| self.selected.has(items.id(*at))))
            .or(first)
    }

    /// The focus has come to an item.
    pub fn has_focus(&mut self, id: &Id) {
        self.active = Some(id.clone());
        if self.mode == SelectionMode::FollowsFocus {
            self.selected.select(Pick::Only, id.clone(), []);
        }
    }

    pub fn press<I>(&mut self, items: &I, at: usize, mods: Modifiers) -> Pick
    where
        I: Items<Id = Id> + ?Sized,
    {
        self.active = Some(items.id(at).clone());
        let how = match self.mode {
            SelectionMode::Several => Pick::by_press(mods),
            SelectionMode::Explicit | SelectionMode::FollowsFocus => Pick::Only,
        };
        self.select(how, items, at);
        how
    }

    fn select<I>(&mut self, how: Pick, items: &I, at: usize)
    where
        I: Items<Id = Id> + ?Sized,
    {
        let id = items.id(at).clone();
        self.selected.select(how, id, items.in_use());
    }

    /// Answers the keys that every list has.
    pub fn answer<I>(&mut self, items: &I, event: &KeyEvent) -> Option<Went>
    where
        I: Items<Id = Id> + ?Sized,
    {
        let at = self.stop(items)?;
        let several = self.mode == SelectionMode::Several;
        let way = ListNavigation::new(items.count()).with_page(self.page);
        let usable = |at: usize| items.name(at).is_some();
        let went = match &event.key {
            _ if several && Pick::is_all(event) => {
                self.selected.select_all(items.in_use());
                Went::To(at)
            },
            _ if self.type_ahead.take(event) => {
                let found = self
                    .type_ahead
                    .find(Some(at), items.count(), |at| items.name(at));
                Went::To(found.unwrap_or(at))
            },
            Key::Named(NamedKey::Enter) if event.presses() => {
                self.select(Pick::Only, items, at);
                Went::Into(at)
            },
            Key::Named(NamedKey::Space) if !event.mods.alt && !event.mods.meta => {
                let how = if several {
                    Pick::by_space(event.mods)
                } else {
                    Pick::Only
                };
                self.select(how, items, at);
                Went::To(at)
            },
            // With Ctrl and Shift these select all the way to there.
            Key::Named(NamedKey::Home | NamedKey::End)
                if several && event.mods.ctrl && event.mods.shift =>
            {
                let plain = KeyEvent::new(event.key.clone());
                Went::To(way.go(&plain, Some(at), usable)?)
            },
            _ => Went::To(way.go(event, Some(at), usable)?),
        };
        let (Went::To(to) | Went::Into(to)) = went;
        self.go(items, at, to, event);
        Some(went)
    }

    /// Goes from one item to another, and selects what lies between them if Shift is held.
    pub fn go<I>(&mut self, items: &I, at: usize, to: usize, event: &KeyEvent)
    where
        I: Items<Id = Id> + ?Sized,
    {
        event.prevent_default();
        if to == at {
            return;
        }
        self.has_focus(items.id(to));
        if self.mode == SelectionMode::Several && event.mods.shift {
            self.select(Pick::Through, items, to);
        }
        event.prop.request_item_focus(ItemFocus::At(I::ROLE, to));
    }
}
