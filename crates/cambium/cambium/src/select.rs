//! A box that shows one of several options and opens a list of them.
use std::rc::Rc;

use crate::pod::GenetElement;
use crate::{
    DISABLED_ATTRIBUTE, FOCUS_FOR_ATTRIBUTE, FocusEvent, FocusPhase, GenetCtx, Key, KeyEvent,
    ListNavigation, NamedKey, PointerClick, TypeAhead, View, el, on_click, on_focus, on_key, part,
    pop_up, with_ids,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectState {
    pub selected: usize,
    pub open: bool,
    pub label: String,
    pub disabled: bool,
    /// How far Page Up and Page Down go in the open list.
    pub page: usize,
    pub type_ahead: TypeAhead,
    /// Where the keys have come to in the open list. Before any, that is the selected option.
    highlighted: Option<usize>,
}

impl SelectState {
    pub fn new(selected: usize) -> Self {
        Self {
            selected,
            open: false,
            label: "Options".into(),
            disabled: false,
            page: 10,
            type_ahead: TypeAhead::default(),
            highlighted: None,
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn label<'a>(&self, options: &[&'a str]) -> &'a str {
        options.get(self.selected).copied().unwrap_or("")
    }

    /// The option that the keys have come to in the open list. Enter, Space, Tab, Alt+Up or
    /// leaving the box selects it.
    pub fn highlighted(&self) -> Option<usize> {
        self.open.then(|| self.highlighted.unwrap_or(self.selected))
    }

    fn show(&mut self, highlighted: Option<usize>) {
        self.open = true;
        self.highlighted = highlighted;
    }

    fn close(&mut self) {
        self.open = false;
        self.highlighted = None;
        self.type_ahead.clear();
    }

    fn choose(&mut self, options: &[SelectOption]) {
        if let Some(index) = self.highlighted()
            && usable(options, index)
        {
            self.selected = index;
        }
        self.close();
    }
}

impl Default for SelectState {
    fn default() -> Self {
        Self::new(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectOption {
    pub label: String,
    pub disabled: bool,
}

impl SelectOption {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            disabled: false,
        }
    }

    pub fn disabled(self, disabled: bool) -> Self {
        Self { disabled, ..self }
    }
}

fn usable(options: &[SelectOption], index: usize) -> bool {
    options.get(index).is_some_and(|option| !option.disabled)
}

pub fn select(
    state: &SelectState,
    options: &[&str],
) -> impl View<SelectState, (), GenetCtx, Element = GenetElement> + use<> {
    let options: Vec<_> = options.iter().copied().map(SelectOption::new).collect();
    select_options(state, &options)
}

/// Like [`select`], for options of which some may be out of use.
pub fn select_options(
    state: &SelectState,
    options: &[SelectOption],
) -> impl View<SelectState, (), GenetCtx, Element = GenetElement> + use<> {
    let open = state.open && !state.disabled;
    let highlighted = state.highlighted();
    let shown = options.get(state.selected);
    let mut field = el::<_, SelectState, ()>("div", shown.map_or("", |o| &o.label).to_owned())
        .attr("class", "select-box")
        .attr("role", "combobox")
        .attr("id", part("box"))
        .attr("aria-label", state.label.clone())
        .attr("aria-haspopup", "listbox")
        .attr("aria-expanded", if open { "true" } else { "false" });
    if state.disabled {
        field = field
            .attr("aria-disabled", "true")
            .attr(DISABLED_ATTRIBUTE, "");
    } else {
        field = field.attr("tabindex", "0");
    }
    if open {
        field = field.attr("aria-controls", part("list"));
        if let Some(index) = highlighted.filter(|index| *index < options.len()) {
            field = field.attr("aria-activedescendant", part(option_part(index)));
        }
    }

    let list = open.then(|| {
        let rows: Vec<_> = options
            .iter()
            .enumerate()
            .map(|(index, option)| option_row(state, option, index))
            .collect();
        // Pressing in the list leaves the focus to the box, or the box would close it.
        let list = el::<_, SelectState, ()>("div", rows)
            .attr("class", "select-list")
            .attr("role", "listbox")
            .attr("id", part("list"))
            .attr("aria-label", state.label.clone())
            .attr("style", "position: absolute; top: 100%; inset-inline-start: 0;")
            .attr(FOCUS_FOR_ATTRIBUTE, part("box"));
        pop_up(list)
    });

    let options: Rc<[SelectOption]> = options.into();
    let at_keys = options.clone();
    let field = on_click(field, |state: &mut SelectState, _: PointerClick| {
        if state.open {
            state.close();
        } else {
            state.show(None);
        }
    });
    let field = on_key(field, move |state: &mut SelectState, event: KeyEvent| {
        if answer_key(state, &at_keys, &event) {
            event.prevent_default();
        }
    });
    let field = on_focus(field, move |state: &mut SelectState, event: FocusEvent| {
        if event.phase == FocusPhase::Lost && state.open {
            state.choose(&options);
        }
    });
    with_ids(
        el::<_, SelectState, ()>("div", (field, list))
            .attr("class", "select")
            .attr("style", "position: relative;"),
    )
}

fn option_part(index: usize) -> String {
    format!("option-{index}")
}

fn option_row(
    state: &SelectState,
    option: &SelectOption,
    index: usize,
) -> impl View<SelectState, (), GenetCtx, Element = GenetElement> + use<> {
    let selected = index == state.selected;
    let class = match (selected, state.highlighted() == Some(index)) {
        (false, false) => "select-option",
        (true, false) => "select-option selected",
        (false, true) => "select-option highlighted",
        (true, true) => "select-option selected highlighted",
    };
    let mut row = el::<_, SelectState, ()>("div", option.label.clone())
        .attr("class", class)
        .attr("role", "option")
        .attr("id", part(option_part(index)))
        .attr("aria-selected", if selected { "true" } else { "false" });
    let disabled = option.disabled;
    if disabled {
        row = row.attr("aria-disabled", "true");
    }
    on_click(row, move |state: &mut SelectState, _: PointerClick| {
        if !disabled {
            state.selected = index;
            state.close();
        }
    })
}

/// Says whether the key was one of the box's own.
fn answer_key(state: &mut SelectState, options: &[SelectOption], event: &KeyEvent) -> bool {
    let at = Some(state.highlighted().unwrap_or(state.selected));
    let usable = |index| usable(options, index);
    if state.type_ahead.take(event) {
        let label = |index: usize| usable(index).then(|| options[index].label.as_str());
        let found = state.type_ahead.find(at, options.len(), label);
        state.show(found.or(state.highlighted));
        return true;
    }
    let Key::Named(key) = event.key else {
        return false;
    };
    if event.mods.ctrl || event.mods.meta {
        return false;
    }
    let way = ListNavigation::new(options.len()).with_page(state.page);
    match (key, state.open, event.mods.alt) {
        (NamedKey::Enter | NamedKey::Space, true, false) | (NamedKey::ArrowUp, true, true) => {
            state.choose(options);
        },
        (NamedKey::Tab, true, _) => {
            state.choose(options);
            return false;
        },
        (NamedKey::Escape, true, _) => state.close(),
        (NamedKey::ArrowDown, true, true) => {},
        (_, true, false) => match way.go(event, at, usable) {
            Some(index) => state.highlighted = Some(index),
            None => return false,
        },
        (NamedKey::Enter | NamedKey::Space, false, false)
        | (NamedKey::ArrowDown, false, _)
        | (NamedKey::ArrowUp, false, true) => state.show(None),
        (NamedKey::ArrowUp, false, false) => {
            state.show((0..options.len()).find(|index| usable(*index)));
        },
        (NamedKey::Home | NamedKey::End, false, false) => state.show(way.go(event, at, usable)),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests;
