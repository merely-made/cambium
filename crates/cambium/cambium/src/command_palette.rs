//! Every command of an app in one list, to be found by typing some of its name.
//!
//! An app has the palette in its view while it is open. It lies over the window, starts with the
//! focus in its field, and gives the focus back when it is gone.
use std::rc::Rc;

use crate::combo_box::{ComboWords, Completion, option_part, over_options, status_line};
use crate::command_surface::{CommandRow, command_row};
use crate::controls::{FieldSpec, TextFieldMode, TextInput};
use crate::dialog::over_window;
use crate::{
    CommandEvent, CommandItem, ElementView, ExpandEvent, FocusScope, Key, KeyEvent, ListNavigation,
    NamedKey, el, focus_scope, on_dismiss, on_expand, on_key, part,
};

/// How far Page Up and Page Down go.
const PAGE: usize = 10;

#[derive(Clone, Debug)]
pub struct CommandPalette {
    /// What is typed to find a command.
    pub text: TextInput,
    /// What the list holds.
    pub label: String,
    /// Shown in the field while it is empty.
    pub placeholder: Option<String>,
    pub words: ComboWords,
    /// The command that the keys have come to: its id, its name and its place among all of them.
    highlighted: Option<(String, String, Vec<usize>)>,
}

impl CommandPalette {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            text: TextInput::default(),
            label: label.into(),
            placeholder: None,
            words: ComboWords {
                count: "{} commands".into(),
                count_of_one: "1 command".into(),
                none: "No commands".into(),
                ..ComboWords::default()
            },
            highlighted: None,
        }
    }

    #[must_use]
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The commands that have every typed word in their names.
    fn found<'a>(&self, items: &'a [CommandItem]) -> Vec<Found<'a>> {
        let typed = self.text.text().to_lowercase();
        let mut found = Vec::new();
        collect(items, &[], "", &mut found);
        found.retain(|found| {
            let name = found.name.to_lowercase();
            typed.split_whitespace().all(|word| name.contains(word))
        });
        found
    }

    /// Where the keys are among what is found. They start on the first command that can be used.
    fn highlighted(&self, found: &[Found<'_>]) -> Option<usize> {
        let mut usable = found
            .iter()
            .enumerate()
            .filter(|(_, one)| !one.item.disabled);
        let same = self.highlighted.as_ref().and_then(|(id, name, path)| {
            // Two commands without ids of their own can share one.
            let same = usable.clone().filter(|(_, one)| one.item.id == *id);
            same.min_by_key(|(_, one)| (one.name != *name, one.path != *path))
        });
        same.or_else(|| usable.next()).map(|(at, _)| at)
    }

    fn key(&mut self, items: &[CommandItem], event: &KeyEvent) -> Option<CommandEvent> {
        use NamedKey::{ArrowDown, ArrowUp, Enter, PageDown, PageUp};
        let is_plain = !event.is_shortcut() && self.text.composition().is_none();
        let found = self.found(items);
        let here = self.highlighted(&found);
        match event.key {
            Key::Named(ArrowDown | ArrowUp | PageDown | PageUp)
                if is_plain && !event.mods.shift =>
            {
                let ways = ListNavigation::new(found.len()).with_page(PAGE).wrapping();
                let to = ways.go(event, here, |at| !found[at].item.disabled);
                if let Some(to) = to.map(|to| &found[to]) {
                    let id = to.item.id.clone();
                    self.highlighted = Some((id, to.name.clone(), to.path.clone()));
                }
            },
            Key::Named(Enter) if is_plain => {
                event.prevent_default();
                return here.map(|at| CommandEvent::Activate(found[at].path.clone()));
            },
            _ => {
                let before = self.text.text().to_owned();
                self.text.apply_key(event, TextFieldMode::SingleLine);
                if self.text.text() != before {
                    self.highlighted = None;
                }
                return None;
            },
        }
        event.prevent_default();
        None
    }
}

struct Found<'a> {
    path: Vec<usize>,
    /// Its label behind those of the menus that it is in.
    name: String,
    item: &'a CommandItem,
}

/// Nothing opens in a palette, so what lies in a menu stands there itself.
fn collect<'a>(
    items: &'a [CommandItem],
    within: &[usize],
    menus: &str,
    found: &mut Vec<Found<'a>>,
) {
    for (index, item) in items.iter().enumerate() {
        let path = [within, &[index]].concat();
        let name = format!("{menus}{}", item.label);
        if item.opens() {
            collect(&item.children, &path, &format!("{name}: "), found);
        } else if !item.is_separator() {
            found.push(Found { path, name, item });
        }
    }
}

pub fn command_palette(
    state: &CommandPalette,
    items: &[CommandItem],
) -> impl ElementView<CommandPalette, CommandEvent> + use<> {
    let found = state.found(items);
    let highlighted = state.highlighted(&found);
    let mut spec = FieldSpec::new(state.label.clone()).bare();
    spec.placeholder.clone_from(&state.placeholder);
    let field = spec.tied(spec.field(&state.text), None);
    let field = over_options(field, Completion::List, highlighted, !found.is_empty())
        .attr("class", "command-query");
    let all: Rc<[CommandItem]> = items.into();
    let field = on_key(field, move |state: &mut CommandPalette, event: KeyEvent| {
        state.key(&all, &event)
    });
    // The list is open as long as the palette is.
    let field = on_expand(field, |_: &mut CommandPalette, wants: ExpandEvent| {
        (!wants.expanded).then_some(CommandEvent::Dismiss)
    });

    let rows: Vec<_> = found
        .iter()
        .enumerate()
        .map(|(at, found)| {
            command_row(CommandRow {
                id: part(option_part(at)),
                name: &found.name,
                item: found.item,
                path: found.path.clone(),
                highlighted: highlighted == Some(at),
            })
        })
        .collect();
    let status = state.words.how_many(rows.len());
    let nothing = rows.is_empty().then(|| {
        el::<_, CommandPalette, CommandEvent>("div", status.clone())
            .attr("class", "list-empty")
            .attr("aria-hidden", "true")
    });
    let list = (!rows.is_empty()).then(|| {
        el::<_, CommandPalette, CommandEvent>("div", rows)
            .attr("class", "command-items")
            .attr("role", "listbox")
            .attr("id", part("list"))
            .attr("aria-label", state.label.clone())
    });
    let panel =
        el::<_, CommandPalette, CommandEvent>("div", (field, list, nothing, status_line(status)))
            .attr("class", "command-surface command-palette")
            .attr("role", "dialog")
            .attr("aria-modal", "true")
            .attr("aria-label", state.label.clone());
    let panel = on_dismiss(
        focus_scope(panel, FocusScope::modal()),
        |_: &mut CommandPalette, _| CommandEvent::Dismiss,
    );
    over_window(panel, |_: &mut CommandPalette| CommandEvent::Dismiss)
}

#[cfg(test)]
#[path = "command_palette_tests.rs"]
mod tests;
