//! A text field with a list of options under it.
//!
//! The focus stays in the field. Typing finds options, the arrow keys go through them, and Enter
//! takes the one that they have come to.
use std::hash::Hash;
use std::rc::Rc;

use crate::controls::{FieldSpec, TextFieldMode, TextInput};
use crate::list_box::{RowView, grouped, said, words};
use crate::{
    El, ExpandEvent, FOCUS_FOR_ATTRIBUTE, FocusEvent, FocusPhase, GenetCtx, GenetElement,
    ItemEvent, Key, KeyEvent, ListItem, ListNavigation, NamedKey, PointerClick, TextCommand, View,
    button, el, on_click, on_expand, on_focus, on_key, part, pop_up,
};

/// What typing does with the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Completion {
    /// Nothing: the list always holds every option.
    None,
    /// The list holds the options that fit what is typed.
    #[default]
    List,
    /// The field shows the rest of the first of them as well, behind the caret.
    Both,
}

impl Completion {
    const fn token(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::List => "list",
            Self::Both => "both",
        }
    }
}

/// Which options fit what is typed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Matching {
    /// Those that have it anywhere in their names.
    #[default]
    Anywhere,
    /// Those that begin with it.
    Start,
    /// All of them, since the app has looked for them itself.
    ByApp,
}

/// What a combo box says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboWords {
    /// What the button shows. The label of the field comes after it.
    pub options: String,
    /// How many options there are. `{}` stands for the number.
    pub count: String,
    pub count_of_one: String,
    pub none: String,
    pub loading: String,
    /// What is wrong with a text that is no option.
    pub refusal: String,
}

impl Default for ComboWords {
    fn default() -> Self {
        Self {
            options: "Options for".into(),
            count: "{} options".into(),
            count_of_one: "1 option".into(),
            none: "No options".into(),
            loading: "Loading".into(),
            refusal: "Choose one of the options".into(),
        }
    }
}

impl ComboWords {
    /// How many options there are to choose from.
    pub(crate) fn how_many(&self, options: usize) -> String {
        match options {
            0 => self.none.clone(),
            1 => self.count_of_one.clone(),
            _ => self.count.replace("{}", &options.to_string()),
        }
    }
}

/// A text that is being typed, and the option that was taken last.
#[derive(Clone, Debug)]
pub struct ComboBox<Id> {
    /// What stands in the field.
    pub text: TextInput,
    pub completion: Completion,
    pub matching: Matching,
    /// Takes a text that is no option.
    pub free: bool,
    /// More options are on their way.
    pub loading: bool,
    /// How far Page Up and Page Down go in the open list.
    pub page: usize,
    pub words: ComboWords,
    value: Option<Id>,
    open: bool,
    /// Where the keys have come to in the open list.
    highlighted: Option<Id>,
    /// The text is no longer what the value or the app put there.
    edited: bool,
    /// The list holds only what fits the text.
    filtered: bool,
    refused: bool,
}

impl<Id> Default for ComboBox<Id> {
    fn default() -> Self {
        Self {
            text: TextInput::default(),
            completion: Completion::default(),
            matching: Matching::default(),
            free: false,
            loading: false,
            page: 10,
            words: ComboWords::default(),
            value: None,
            open: false,
            highlighted: None,
            edited: false,
            filtered: false,
            refused: false,
        }
    }
}

impl<Id: Clone + Ord> ComboBox<Id> {
    #[must_use]
    pub fn with_completion(self, completion: Completion, matching: Matching) -> Self {
        Self {
            completion,
            matching,
            ..self
        }
    }

    /// Lets it hold a text that is no option.
    #[must_use]
    pub fn free(self) -> Self {
        Self { free: true, ..self }
    }

    /// The option that was taken last. There is none after a text that is no option.
    pub fn value(&self) -> Option<&Id> {
        self.value.as_ref()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The option that the keys have come to in the open list. Enter, Tab or leaving the field
    /// takes it.
    pub fn highlighted(&self) -> Option<&Id> {
        self.highlighted.as_ref().filter(|_| self.open)
    }

    /// Whether the text was done and is no option.
    pub fn is_refused(&self) -> bool {
        self.refused
    }

    /// Takes an option, or empties the field.
    pub fn set(&mut self, item: Option<&ListItem<Id>>) {
        self.value = item.map(|item| item.id.clone());
        let label = item.map(|item| item.label.clone()).unwrap_or_default();
        let fixed = self.text.is_read_only();
        self.text.set_read_only(false);
        self.text.apply(TextCommand::ReplaceAll(label));
        self.text.set_read_only(fixed);
        self.edited = false;
        self.refused = false;
        self.close();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.filtered = false;
        self.highlighted = None;
        self.text.clear_ghost();
    }

    /// Opens the list at the option that was taken last.
    fn show(&mut self, filtered: bool) {
        self.open = true;
        self.filtered = filtered && self.edited;
        self.highlighted = self.value.clone().filter(|_| !self.edited);
    }

    fn typed(&self) -> String {
        self.text.text().trim().to_lowercase()
    }

    fn holds(&self, item: &ListItem<Id>) -> bool {
        if !self.filtered || self.completion == Completion::None {
            return true;
        }
        let label = item.label.to_lowercase();
        match self.matching {
            Matching::Anywhere => label.contains(&self.typed()),
            Matching::Start => label.starts_with(&self.typed()),
            Matching::ByApp => true,
        }
    }

    /// The places of the options that the list holds now.
    fn shown(&self, items: &[ListItem<Id>]) -> Vec<usize> {
        let held = items.iter().enumerate();
        held.filter(|(_, item)| self.holds(item))
            .map(|(at, _)| at)
            .collect()
    }

    /// The text has changed by typing.
    fn follow(&mut self, items: &[ListItem<Id>], is_longer: bool) {
        self.edited = true;
        self.refused = false;
        self.close();
        let typed = self.typed();
        if typed.is_empty() && self.free {
            return;
        }
        self.open = true;
        self.filtered = true;
        // Nothing comes back that was just deleted.
        if typed.is_empty() || !is_longer {
            return;
        }
        let shown = self.shown(items);
        let mut usable = shown
            .iter()
            .map(|at| &items[*at])
            .filter(|item| !item.disabled);
        let begins = |item: &&ListItem<Id>| item.label.to_lowercase().starts_with(&typed);
        let first = usable.clone().next().filter(|_| !self.free);
        let Some(item) = usable.find(begins).or(first) else {
            return;
        };
        if self.completion == Completion::Both || !self.free {
            self.highlighted = Some(item.id.clone());
        }
        let rest = item.label.chars().skip(self.text.text().chars().count());
        if self.completion == Completion::Both && begins(&item) && self.is_at_end() {
            self.text.set_ghost(rest.collect::<String>());
        }
    }

    /// Takes the text as it stands: as the option that it names, if there is one.
    fn settle(&mut self, items: &[ListItem<Id>]) {
        let highlighted = self.highlighted().cloned();
        if let Some(item) = items
            .iter()
            .find(|item| Some(&item.id) == highlighted.as_ref())
        {
            return self.set(Some(item));
        }
        self.close();
        if !self.edited {
            return;
        }
        let typed = self.typed();
        let named = |item: &&ListItem<Id>| !item.disabled && item.label.to_lowercase() == typed;
        if typed.is_empty() {
            self.set(None);
        } else if let Some(item) = items.iter().find(named) {
            self.set(Some(item));
        } else if self.free {
            self.value = None;
        } else {
            self.refused = true;
        }
    }

    fn key(&mut self, items: &[ListItem<Id>], event: &KeyEvent) -> Option<ItemEvent<Id>> {
        use NamedKey::{ArrowDown, ArrowRight, ArrowUp, End, Enter, Escape, PageDown, PageUp, Tab};
        let goes_on = matches!(event.reading_key(), Some(ArrowRight | End));
        if self.text.composition().is_some() || self.text.is_read_only() {
            self.type_in(items, event);
            return None;
        }
        let alt = event.mods.alt && !event.mods.ctrl && !event.mods.meta;
        match event.key {
            Key::Named(ArrowDown) if alt => self.show(true),
            Key::Named(ArrowUp) if alt && self.open => self.settle(items),
            Key::Named(ArrowDown | ArrowUp | PageDown | PageUp)
                if !event.is_shortcut() && !event.mods.shift =>
            {
                if !self.go(items, event) {
                    return None;
                }
            },
            Key::Named(Enter) if !event.is_shortcut() => {
                let taken = self.highlighted().cloned();
                self.settle(items);
                // With nothing to take it goes on to the app.
                let event_of = taken.map(ItemEvent::Entered);
                if event_of.is_some() {
                    event.prevent_default();
                }
                return event_of;
            },
            Key::Named(Tab) => {
                if self.open {
                    self.settle(items);
                }
                return None;
            },
            Key::Named(Escape) if self.open => self.close(),
            Key::Named(Escape) if self.edited && !self.free => {
                let value = self.value.clone();
                let item = items.iter().find(|item| Some(&item.id) == value.as_ref());
                self.set(item);
            },
            _ if goes_on && !event.is_shortcut() && !event.mods.shift && self.has_ghost() => {
                self.text.apply(TextCommand::AcceptGhost);
            },
            _ => {
                self.type_in(items, event);
                return None;
            },
        }
        event.prevent_default();
        None
    }

    fn is_at_end(&self) -> bool {
        !self.text.has_selection() && self.text.caret() == self.text.text().chars().count()
    }

    fn has_ghost(&self) -> bool {
        !self.text.ghost().is_empty() && self.is_at_end()
    }

    /// Goes through the open list. A closed one opens, at its first or its last option if nothing
    /// was taken yet.
    fn go(&mut self, items: &[ListItem<Id>], event: &KeyEvent) -> bool {
        let is_page = matches!(event.key, Key::Named(NamedKey::PageDown | NamedKey::PageUp));
        if !self.open {
            if is_page {
                return false;
            }
            self.show(true);
            if self.highlighted.is_some() {
                return true;
            }
        }
        let shown = self.shown(items);
        let from = shown
            .iter()
            .position(|at| Some(&items[*at].id) == self.highlighted.as_ref());
        let way = ListNavigation::new(shown.len()).with_page(self.page);
        if let Some(to) = way.go(event, from, |at| !items[shown[at]].disabled) {
            self.highlighted = Some(items[shown[to]].id.clone());
        }
        self.text.clear_ghost();
        true
    }

    fn type_in(&mut self, items: &[ListItem<Id>], event: &KeyEvent) {
        let before = self.text.text().to_owned();
        self.text.apply_key(event, TextFieldMode::SingleLine);
        let length = |text: &str| text.chars().count();
        if self.text.text() != before {
            self.follow(items, length(self.text.text()) > length(&before));
        }
        // Whoever asks for a whole text won't leave the field afterwards.
        if event.replaces_all() {
            self.highlighted = None;
            self.settle(items);
        }
    }

    fn press(&mut self, item: &ListItem<Id>) -> ItemEvent<Id> {
        self.set(Some(item));
        ItemEvent::Pressed(item.id.clone())
    }

    fn status(&self, shown: usize) -> String {
        match (self.open, self.loading) {
            (false, _) => String::new(),
            (true, true) => self.words.loading.clone(),
            (true, false) => self.words.how_many(shown),
        }
    }
}

/// The name of the part that an option is.
pub(crate) fn option_part(at: usize) -> String {
    format!("option-{at}")
}

/// Ties a field to the options that its keys go through.
pub(crate) fn over_options<Seq, State, Action>(
    field: El<Seq, State, Action>,
    completion: Completion,
    highlighted: Option<usize>,
    has_list: bool,
) -> El<Seq, State, Action> {
    let field = field
        .attr("role", "combobox")
        .attr("aria-autocomplete", completion.token())
        .attr("aria-haspopup", "listbox")
        .attr("aria-expanded", if has_list { "true" } else { "false" });
    let field = match has_list {
        true => field.attr("aria-controls", part("list")),
        false => field,
    };
    match highlighted {
        Some(at) => field.attr("aria-activedescendant", part(option_part(at))),
        None => field,
    }
}

/// Says how many options there are while the focus stays in the field.
pub(crate) fn status_line<State: 'static, Action: 'static>(
    status: String,
) -> El<String, State, Action> {
    el("div", status)
        .attr("class", "only-spoken")
        .attr("role", "status")
        .attr("aria-live", "polite")
}

/// The field, a button that opens the list, and the list, with the label and the notes of the form
/// around them. Enter goes on to the app when there is no option for it to take.
pub fn combo_box<Id>(
    state: &ComboBox<Id>,
    items: &[ListItem<Id>],
    spec: &FieldSpec,
) -> impl View<ComboBox<Id>, ItemEvent<Id>, GenetCtx, Element = GenetElement> + use<Id>
where
    Id: Clone + Hash + Ord + 'static,
{
    let mut spec = spec.clone();
    if state.refused && spec.error.is_none() {
        spec.error = Some(state.words.refusal.clone());
    }
    let fixed = spec.disabled || state.text.is_read_only();
    let open = state.open && !fixed;
    let shown = if open { state.shown(items) } else { Vec::new() };
    let highlighted = state.highlighted();
    let highlighted = shown
        .iter()
        .copied()
        .find(|at| Some(&items[*at].id) == highlighted);
    let has_list = !shown.is_empty();
    let all: Rc<[ListItem<Id>]> = items.into();

    let field = spec.tied(spec.field(&state.text), None);
    let field = over_options(field, state.completion, highlighted, has_list);
    let there = Rc::clone(&all);
    let field = on_key(field, move |state: &mut ComboBox<Id>, event: KeyEvent| {
        state.key(&there, &event)
    });
    let field = on_expand(field, |state: &mut ComboBox<Id>, wants: ExpandEvent| {
        if wants.expanded {
            state.show(false);
        } else {
            state.close();
        }
    })
    .enabled(!fixed);
    let there = Rc::clone(&all);
    let field = on_focus(field, move |state: &mut ComboBox<Id>, event: FocusEvent| {
        if event.phase == FocusPhase::Lost {
            state.settle(&there);
        }
    });

    // Tab passes the button over, since the arrow keys in the field do the same.
    let toggle = button("\u{25be}", |state: &mut ComboBox<Id>, _| {
        if state.open {
            state.close();
        } else {
            state.show(false);
        }
    })
    .attr("class", "combo-box-toggle")
    .attr(
        "aria-label",
        format!("{} {}", state.words.options, spec.label),
    )
    .attr("aria-expanded", if has_list { "true" } else { "false" })
    .attr("tabindex", "-1")
    .attr(FOCUS_FOR_ATTRIBUTE, part("field"))
    .disabled(fixed);

    let list = has_list.then(|| {
        let held: Vec<ListItem<Id>> = shown.iter().map(|at| items[*at].clone()).collect();
        let rows = grouped(&held, |nth| {
            let at = shown[nth];
            option_row(state, &all, at, highlighted == Some(at))
        });
        el::<_, ComboBox<Id>, ItemEvent<Id>>("div", rows)
            .attr("class", "combo-box-options")
            .attr("role", "listbox")
            .attr("id", part("list"))
            .attr("aria-label", spec.label.clone())
    });
    let status = state.status(shown.len());
    let note = (open && (state.loading || !has_list)).then(|| {
        el::<_, ComboBox<Id>, ItemEvent<Id>>("div", status.clone())
            .attr("class", "list-empty")
            .attr("aria-hidden", "true")
    });
    let popup = open.then(|| {
        let popup = el::<_, ComboBox<Id>, ItemEvent<Id>>("div", (list, note))
            .attr("class", "combo-box-popup")
            .attr("style", "position: absolute; top: 100%; inset-inline-start: 0;")
            .attr(FOCUS_FOR_ATTRIBUTE, part("field"));
        pop_up(popup)
    });
    spec.framed(
        el("div", (field, toggle, popup, status_line(status)))
            .attr("class", "combo-box")
            .attr("style", "position: relative;"),
    )
}

fn option_row<Id>(
    state: &ComboBox<Id>,
    all: &Rc<[ListItem<Id>]>,
    at: usize,
    is_highlighted: bool,
) -> RowView<ComboBox<Id>, ItemEvent<Id>>
where
    Id: Clone + Hash + Ord + 'static,
{
    let item = &all[at];
    let is_selected = state.value.as_ref() == Some(&item.id) && !state.edited;
    let class = match (is_selected, is_highlighted) {
        (false, false) => "list-item",
        (true, false) => "list-item selected",
        (false, true) => "list-item highlighted",
        (true, true) => "list-item selected highlighted",
    };
    let mut row = el("div", words(item))
        .attr("class", class)
        .attr("role", "option")
        .attr("id", part(option_part(at)))
        .attr("aria-label", said(item))
        .attr("aria-selected", if is_selected { "true" } else { "false" });
    if item.disabled {
        row = row.attr("aria-disabled", "true");
    }
    let all = Rc::clone(all);
    Box::new(on_click(
        row,
        move |state: &mut ComboBox<Id>, _: PointerClick| {
            (!all[at].disabled).then(|| state.press(&all[at]))
        },
    ))
}

#[cfg(test)]
#[path = "combo_box_tests.rs"]
mod tests;
