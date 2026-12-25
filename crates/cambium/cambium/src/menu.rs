//! What the context menu and the menu bar have in common: the way through a menu and the menus
//! that open from it.
use crate::{CommandItem, Key, KeyEvent, ListNavigation, NamedKey, TypeAhead};

/// The items of a menu, or of the one that opens from an item in it. The path names the item to
/// go through in each menu.
pub(crate) fn menu_at<'a>(menu: &'a [CommandItem], path: &[usize]) -> Option<&'a [CommandItem]> {
    path.iter().try_fold(menu, |menu, index| {
        Some(menu.get(*index)?.children.as_slice())
    })
}

fn first_item(menu: &[CommandItem]) -> Option<usize> {
    menu.iter().position(|item| !item.is_separator())
}

fn last_item(menu: &[CommandItem]) -> Option<usize> {
    menu.iter().rposition(|item| !item.is_separator())
}

/// Where someone is in a menu.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MenuPlace {
    /// The highlighted item of each open menu, the outermost first.
    pub at: Vec<usize>,
    /// The last of these shows its own menu too, because the pointer rests on it.
    peeks: bool,
    pub type_ahead: TypeAhead,
}

/// What a key did in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuKey {
    /// It is none of the menu's.
    Other,
    /// The menu has used it up.
    Moved,
    /// It leads past the end of this menu, to the one beside it in a menu bar.
    Past {
        on: bool,
    },
    /// The highlighted item was chosen. The menu may stay open.
    Chosen {
        stays: bool,
    },
    Close,
    /// The focus goes on to what comes after the menu.
    Leave,
}

impl MenuPlace {
    pub fn at(at: Vec<usize>) -> Self {
        Self {
            at,
            ..Self::default()
        }
    }

    /// In a menu that has just opened, on its first item or its last.
    pub fn opened(menu: &[CommandItem], at_end: bool) -> Self {
        let index = if at_end {
            last_item(menu)
        } else {
            first_item(menu)
        };
        Self::at(index.into_iter().collect())
    }

    /// Whether the menu of an item is open.
    pub fn shows(&self, path: &[usize]) -> bool {
        self.at.starts_with(path) && (self.at.len() > path.len() || self.peeks)
    }

    fn go(&mut self, at: Vec<usize>, peeks: bool) {
        self.at = at;
        self.peeks = peeks;
    }

    /// Goes into the menu that opens from an item, to one of the items there.
    pub fn enter(&mut self, path: &[usize], index: usize) {
        self.go([path, &[index]].concat(), false);
        self.type_ahead.clear();
    }

    /// Goes back to the item that this menu opened from.
    pub fn back(&mut self) {
        self.at.pop();
        self.peeks = false;
        self.type_ahead.clear();
    }

    /// Keeps to the items there are, after the app has changed them.
    pub fn fit(&mut self, mut menu: &[CommandItem]) {
        for depth in 0..self.at.len() {
            let near = self.at[depth].min(menu.len());
            let mut near = (near..menu.len()).chain((0..near).rev());
            let Some(here) = near.find(|index| !menu[*index].is_separator()) else {
                self.at.truncate(depth);
                break;
            };
            let moved = std::mem::replace(&mut self.at[depth], here) != here;
            if moved || !menu[here].opens() {
                self.at.truncate(depth + 1);
                self.peeks = false;
                break;
            }
            menu = &menu[here].children;
        }
    }

    /// Answers a key in the innermost open menu.
    pub fn answer(&mut self, outermost: &[CommandItem], event: &KeyEvent) -> MenuKey {
        let before = self.at[..self.at.len().saturating_sub(1)].to_vec();
        let here = self.at.last().copied();
        let Some(menu) = menu_at(outermost, &before).filter(|_| !event.is_shortcut()) else {
            return MenuKey::Other;
        };
        let label = |index: usize| {
            let item: &CommandItem = &menu[index];
            (!item.is_separator()).then_some(item.label.as_str())
        };
        let there = if self.type_ahead.take(event) {
            self.type_ahead.find(here, menu.len(), label).or(here)
        } else {
            ListNavigation::new(menu.len())
                .wrapping()
                .go(event, here, |index| label(index).is_some())
        };
        if let Some(there) = there {
            self.go([before.as_slice(), &[there]].concat(), false);
            return MenuKey::Moved;
        }
        let Key::Named(key) = event.key else {
            return MenuKey::Other;
        };
        let item = here.and_then(|here| menu.get(here));
        let usable = item.filter(|item| !item.disabled);
        let opens = usable.and_then(|item| first_item(&item.children));
        match key {
            NamedKey::ArrowRight | NamedKey::Enter | NamedKey::Space if opens.is_some() => {
                self.at.extend(opens);
                self.peeks = false;
                self.type_ahead.clear();
                MenuKey::Moved
            },
            NamedKey::ArrowRight => MenuKey::Past { on: true },
            NamedKey::Enter | NamedKey::Space => {
                usable.map_or(MenuKey::Moved, |item| MenuKey::Chosen {
                    stays: key == NamedKey::Space && item.checked().is_some(),
                })
            },
            NamedKey::Escape if self.peeks => {
                self.peeks = false;
                MenuKey::Moved
            },
            NamedKey::ArrowLeft | NamedKey::Escape if !before.is_empty() => {
                self.back();
                MenuKey::Moved
            },
            NamedKey::ArrowLeft => MenuKey::Past { on: false },
            NamedKey::Escape => MenuKey::Close,
            NamedKey::Tab => MenuKey::Leave,
            _ => MenuKey::Other,
        }
    }

    /// The pointer is on an item, which gets the highlight. While an item beside it has its menu
    /// open the pointer has to rest there first, since it may only be on its way to that menu.
    /// Answers whether anything changed.
    pub fn point_at(&mut self, path: &[usize]) -> bool {
        let shows = self.shows(path);
        let beside = self.at.get(..path.len()).is_some_and(|at| self.shows(at));
        if self.at == path || (beside && !shows) {
            return false;
        }
        self.go(path.to_vec(), shows);
        true
    }

    /// The pointer has rested on an item for a while, whose own menu opens.
    pub fn rest_on(&mut self, path: &[usize], opens: bool) {
        if !self.shows(path) {
            self.go(path.to_vec(), opens);
        }
    }
}

mod rows;
#[cfg(test)]
mod tests;

pub(crate) use rows::{HoldsMenu, Menu, MenuLook, MenuView, menu_rows, row_id};
