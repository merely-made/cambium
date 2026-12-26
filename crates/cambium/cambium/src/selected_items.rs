//! Items picked from a list, one or several.
use std::collections::BTreeSet;

use crate::{Key, KeyEvent, Modifiers};

/// How an item joins what is selected already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Nothing else stays selected.
    Only,
    /// Selects it, or takes it out again.
    Toggle,
    /// Selects everything from the last one that was picked alone up to this one.
    Through,
}

impl Pick {
    /// What a press does in a list where several items can be selected.
    pub(crate) fn by_press(mods: Modifiers) -> Self {
        match mods {
            Modifiers { shift: true, .. } => Self::Through,
            Modifiers { ctrl: true, .. } | Modifiers { meta: true, .. } => Self::Toggle,
            _ => Self::Only,
        }
    }

    /// What Space does there. It has no press that would select one item alone.
    pub(crate) fn by_space(mods: Modifiers) -> Self {
        if mods.shift {
            Self::Through
        } else {
            Self::Toggle
        }
    }

    /// Whether the key selects everything: Ctrl+A, or Command+A on a Mac.
    pub(crate) fn is_all(event: &KeyEvent) -> bool {
        let Modifiers {
            shift,
            ctrl,
            alt,
            meta,
        } = event.mods;
        let letter = matches!(&event.key, Key::Character(key) if key.eq_ignore_ascii_case("a"));
        letter && (ctrl || meta) && !alt && !shift
    }
}

/// Selected items of a list, by names that they keep when their order changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedItems<Id> {
    ids: BTreeSet<Id>,
    /// Where a selection of several items starts.
    from: Option<Id>,
}

impl<Id> Default for SelectedItems<Id> {
    fn default() -> Self {
        Self {
            ids: BTreeSet::new(),
            from: None,
        }
    }
}

impl<Id: Clone + Ord> SelectedItems<Id> {
    pub fn has(&self, id: &Id) -> bool {
        self.ids.contains(id)
    }

    pub fn ids(&self) -> impl ExactSizeIterator<Item = &Id> {
        self.ids.iter()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// `all` are the names of all items, in their order now.
    pub fn select(&mut self, how: Pick, id: Id, all: impl IntoIterator<Item = Id>) {
        match how {
            Pick::Only => self.ids = BTreeSet::from([id.clone()]),
            Pick::Toggle => {
                if !self.ids.remove(&id) {
                    self.ids.insert(id.clone());
                }
            },
            Pick::Through => {
                let from = self.from.get_or_insert_with(|| id.clone()).clone();
                let mut ends = if from == id { 1 } else { 2 };
                let is_end = |item: &Id| *item == from || *item == id;
                self.ids.clear();
                for item in all.into_iter().skip_while(|item| !is_end(item)) {
                    ends -= usize::from(is_end(&item));
                    self.ids.insert(item);
                    if ends == 0 {
                        return;
                    }
                }
                // The one where it started is gone.
                self.ids = BTreeSet::from([id.clone()]);
            },
        }
        self.from = Some(id);
    }

    pub fn select_all(&mut self, all: impl IntoIterator<Item = Id>) {
        self.ids = all.into_iter().collect();
    }

    /// Lets go of items that are gone.
    pub fn retain(&mut self, is_there: impl Fn(&Id) -> bool) {
        self.ids.retain(&is_there);
        self.from = self.from.take().filter(is_there);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_selected_as_in_a_list_of_the_system() {
        use Pick::*;
        let table: [(&[(Pick, char)], &str); 7] = [
            (&[(Only, 'b'), (Only, 'd')], "d"),
            (&[(Only, 'b'), (Toggle, 'd')], "bd"),
            (&[(Only, 'b'), (Toggle, 'b')], ""),
            (&[(Only, 'b'), (Through, 'd')], "bcd"),
            (&[(Only, 'b'), (Through, 'd'), (Through, 'a')], "ab"),
            (&[(Only, 'a'), (Toggle, 'c'), (Through, 'd')], "cd"),
            (&[(Through, 'c')], "c"),
        ];
        for (steps, selected) in table {
            let mut picked = SelectedItems::default();
            for (how, id) in steps {
                picked.select(*how, *id, 'a'..='e');
            }
            assert_eq!(picked.ids().collect::<String>(), selected, "{steps:?}");
        }
    }

    #[test]
    fn a_selection_outlives_a_new_order_and_items_that_go() {
        let mut picked = SelectedItems::default();
        picked.select(Pick::Only, 'b', 'a'..='e');
        // Sorted the other way round, c is the one above b.
        picked.select(Pick::Through, 'c', ['e', 'd', 'c', 'b', 'a']);
        assert_eq!(picked.ids().collect::<String>(), "bc");
        picked.retain(|id| *id != 'b');
        assert_eq!(picked.ids().collect::<String>(), "c");
        picked.select(Pick::Through, 'e', ['e', 'd', 'c', 'a']);
        assert_eq!(picked.ids().collect::<String>(), "e", "it starts anew");
        picked.select_all('a'..='c');
        assert!(picked.has(&'a') && picked.ids().len() == 3);
        picked.clear();
        assert_eq!(picked, SelectedItems::default());
    }
}
