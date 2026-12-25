//! How keys go through a list. Every control that has one keeps to these rules.
use std::time::Duration;

use crate::{Key, KeyEvent, NamedKey};

/// Which arrow keys go through a list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListAxis {
    #[default]
    Vertical,
    Horizontal,
    Both,
}

/// The way through a list of items, some of which may be out of use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListNavigation {
    pub len: usize,
    /// How far Page Up and Page Down go. At 0 those keys are left alone.
    pub page: usize,
    /// From the last item on to the first, and back.
    pub wrap: bool,
    pub axis: ListAxis,
    /// Left goes on and Right goes back.
    pub right_to_left: bool,
}

#[derive(Clone, Copy)]
enum Step {
    First,
    Last,
    One { on: bool },
    Page { on: bool },
}

impl ListNavigation {
    pub const fn new(len: usize) -> Self {
        Self {
            len,
            page: 0,
            wrap: false,
            axis: ListAxis::Vertical,
            right_to_left: false,
        }
    }

    pub const fn with_page(self, page: usize) -> Self {
        Self { page, ..self }
    }

    pub const fn wrapping(self) -> Self {
        Self { wrap: true, ..self }
    }

    pub const fn with_axis(self, axis: ListAxis) -> Self {
        Self { axis, ..self }
    }

    /// Where a key leads from an item, or from outside the list. That is the item itself when
    /// nothing in use lies that way, so that the key does nothing else either. `None` says that
    /// the key is no way through a list.
    pub fn go(
        &self,
        event: &KeyEvent,
        from: Option<usize>,
        usable: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        let Key::Named(key) = event.key else {
            return None;
        };
        if event.is_shortcut() {
            return None;
        }
        let from = from.filter(|from| *from < self.len);
        let ahead = |after: usize| (after..self.len).find(|&index| usable(index));
        let back = |before: usize| (0..before).rev().find(|&index| usable(index));
        let found = match (self.step(key)?, from) {
            (Step::First, _) | (Step::One { on: true } | Step::Page { on: true }, None) => ahead(0),
            (Step::Last, _) | (Step::One { .. } | Step::Page { .. }, None) => back(self.len),
            (Step::One { on: true }, Some(from)) => {
                ahead(from + 1).or_else(|| self.wrap.then(|| ahead(0)).flatten())
            },
            (Step::One { on: false }, Some(from)) => {
                back(from).or_else(|| self.wrap.then(|| back(self.len)).flatten())
            },
            // As far as a page goes, or to the nearest item in use on this side of there.
            (Step::Page { on: true }, Some(from)) => {
                let there = from.saturating_add(self.page).min(self.len - 1);
                back(there + 1)
                    .filter(|index| *index > from)
                    .or_else(|| ahead(there))
            },
            (Step::Page { on: false }, Some(from)) => {
                let there = from.saturating_sub(self.page);
                ahead(there)
                    .filter(|index| *index < from)
                    .or_else(|| back(there))
            },
        };
        found.or(from)
    }

    fn step(&self, key: NamedKey) -> Option<Step> {
        let down = self.axis != ListAxis::Horizontal;
        let across = self.axis != ListAxis::Vertical;
        Some(match key {
            NamedKey::Home => Step::First,
            NamedKey::End => Step::Last,
            NamedKey::ArrowDown if down => Step::One { on: true },
            NamedKey::ArrowUp if down => Step::One { on: false },
            NamedKey::ArrowRight if across => Step::One {
                on: !self.right_to_left,
            },
            NamedKey::ArrowLeft if across => Step::One {
                on: self.right_to_left,
            },
            NamedKey::PageDown if self.page > 0 => Step::Page { on: true },
            NamedKey::PageUp if self.page > 0 => Step::Page { on: false },
            _ => return None,
        })
    }
}

/// Finds an item by its first letters, typed one after another. One letter again and again goes
/// through all the items that begin with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeAhead {
    /// The next letter after a pause this long begins anew.
    pub pause: Duration,
    typed: String,
    last: Option<Duration>,
}

impl Default for TypeAhead {
    fn default() -> Self {
        Self {
            pause: Duration::from_secs(1),
            typed: String::new(),
            last: None,
        }
    }
}

impl TypeAhead {
    /// Takes a letter, or a space inside of a name that is being typed. Says whether the key was
    /// one of these.
    pub fn take(&mut self, event: &KeyEvent) -> bool {
        if event.is_shortcut() {
            return false;
        }
        let since = self.last.zip(event.time());
        let goes_on = since.is_some_and(|(last, now)| now.saturating_sub(last) < self.pause);
        let letters = match &event.key {
            Key::Character(text) if !text.trim().is_empty() => text.as_str(),
            Key::Character(_) | Key::Named(NamedKey::Space) if goes_on => " ",
            _ => return false,
        };
        if !goes_on {
            self.typed.clear();
        }
        self.typed.push_str(&letters.to_lowercase());
        self.last = event.time();
        true
    }

    /// The next item that begins with what was typed, from this one on and around. A `label` is
    /// `None` for an item that cannot be chosen.
    pub fn find<'a>(
        &self,
        from: Option<usize>,
        len: usize,
        label: impl Fn(usize) -> Option<&'a str>,
    ) -> Option<usize> {
        let mut letters = self.typed.chars();
        let first = letters.next()?;
        let one = letters.all(|letter| letter == first);
        let start = from.map_or(0, |from| if one { from + 1 } else { from });
        let word = if one {
            first.to_string()
        } else {
            self.typed.clone()
        };
        (0..len).map(|step| (start + step) % len).find(|&index| {
            label(index).is_some_and(|label| label.trim_start().to_lowercase().starts_with(&word))
        })
    }

    /// Forgets what was typed, as when a list closes.
    pub fn clear(&mut self) {
        self.typed.clear();
        self.last = None;
    }
}

#[cfg(test)]
mod tests;
