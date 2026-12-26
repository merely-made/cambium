use meristem::AnyView;

use crate::menu::{HoldsMenu, Menu, MenuKey, MenuLook, MenuPlace, menu_at, menu_rows, row_id};
use crate::{
    CommandEvent, CommandItem, ElementView, FocusWithin, GenetCtx, GenetElement, HoverEvent,
    HoverPhase, Key, KeyEvent, ListAxis, ListNavigation, NamedKey, PointerClick, TypeAhead, View,
    el, focusable, focusable_if, on_click, on_focus_within, on_hover, on_key, pop_up,
    request_focus,
};

type BarView = Box<dyn AnyView<CommandMenuBarState, CommandEvent, GenetCtx, GenetElement>>;

pub const COMMAND_MENU_BAR_CSS: &str =
    include_str!(concat!(env!("OUT_DIR"), "/command_menu_bar.css"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandMenuBarState {
    pub active: usize,
    /// Whether the menu of the active title is open. One that an app opens starts at its first
    /// item.
    pub open: bool,
    pub id: String,
    pub label: String,
    pub focus_active: bool,
    /// Whether one menu stands for all titles, once that is known.
    compact: Option<bool>,
    /// Where the highlight is in the open menu.
    place: MenuPlace,
    type_ahead: TypeAhead,
}

impl Default for CommandMenuBarState {
    fn default() -> Self {
        Self {
            active: 0,
            open: false,
            id: "cambium-command-menu-bar".into(),
            label: "Application commands".into(),
            focus_active: false,
            compact: None,
            place: MenuPlace::default(),
            type_ahead: TypeAhead::default(),
        }
    }
}

impl HoldsMenu for CommandMenuBarState {
    const LOOK: MenuLook = MenuLook {
        item: "command-menu-bar-row",
        label: "command-menu-bar-label",
        reason: "command-menu-bar-reason",
        shortcut: "command-menu-bar-shortcut",
        arrow: "command-menu-bar-arrow",
        separator: "command-menu-bar-separator",
        branch: ("command-menu-bar-branch", None),
        submenu: ("command-menu-bar-menu command-menu-bar-submenu", None),
    };

    fn change_place<R>(&mut self, change: impl FnOnce(&mut MenuPlace) -> R) -> R {
        change(&mut self.place)
    }

    fn choose(&mut self, path: &[usize], stays: bool) -> CommandEvent {
        let path = [self.way_in().as_slice(), path].concat();
        if stays {
            CommandEvent::Toggle(path)
        } else {
            self.close();
            CommandEvent::Activate(path)
        }
    }
}

impl CommandMenuBarState {
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn enter(&mut self) {
        self.open = false;
        self.place = MenuPlace::default();
        self.focus_active = true;
    }

    pub fn handle_entry_key(&mut self, event: &KeyEvent) -> bool {
        let plain_f10 = matches!(event.key, Key::Named(NamedKey::F10))
            && !event.mods.shift
            && !event.mods.ctrl
            && !event.mods.alt
            && !event.mods.meta;
        let plain_alt = matches!(event.key, Key::Named(NamedKey::Alt))
            && !event.mods.shift
            && !event.mods.ctrl
            && !event.mods.meta;
        if plain_f10 || plain_alt {
            self.enter();
            event.prevent_default();
            true
        } else {
            false
        }
    }

    /// Closes the menu, and the focus goes back to its title.
    fn close(&mut self) {
        self.enter();
    }

    /// Closes the menu, since the focus has gone elsewhere.
    fn leave(&mut self) {
        self.enter();
        self.focus_active = false;
    }

    fn is_compact(&self) -> bool {
        self.compact == Some(true)
    }

    /// The path of the open menu among all the items.
    fn way_in(&self) -> Vec<usize> {
        if self.is_compact() {
            Vec::new()
        } else {
            vec![self.active]
        }
    }

    fn menu<'a>(&self, items: &'a [CommandItem]) -> &'a [CommandItem] {
        menu_at(items, &self.way_in()).unwrap_or_default()
    }

    /// Goes to a title and opens its menu, if it has one.
    fn show(&mut self, items: &[CommandItem], title: usize, at_end: bool) {
        self.active = title;
        let menu = self.menu(items);
        self.place = MenuPlace::opened(menu, at_end);
        self.open = !self.place.at.is_empty();
        self.focus_active = true;
    }

    /// Follows what the app has changed about the items or the room there is.
    fn fit(&mut self, items: &[CommandItem], compact: bool) {
        self.open &= self.compact.is_none_or(|before| before == compact);
        self.compact = Some(compact);
        let usable = |index: &usize| items.get(*index).is_some_and(|item| !item.disabled);
        if !compact && !usable(&self.active) {
            self.active = (0..items.len()).find(usable).unwrap_or(0);
            self.open = false;
        }
        let menu = menu_at(items, &self.way_in()).unwrap_or_default();
        self.place.fit(menu);
        if self.open && self.place.at.is_empty() {
            self.place = MenuPlace::opened(menu, false);
        }
        self.open &= !self.place.at.is_empty();
    }
}

pub fn command_menu_bar(
    state: &CommandMenuBarState,
    items: &[CommandItem],
    compact: bool,
) -> impl View<CommandMenuBarState, CommandEvent, GenetCtx, Element = GenetElement> + use<> {
    command_menu_bar_with_icons(state, items, compact, |_| None)
}

pub fn command_menu_bar_with_icons(
    state: &CommandMenuBarState,
    items: &[CommandItem],
    compact: bool,
    icon: fn(&str) -> Option<&'static str>,
) -> impl View<CommandMenuBarState, CommandEvent, GenetCtx, Element = GenetElement> + use<> {
    let mut fitted = state.clone();
    fitted.fit(items, compact);
    let state = &fitted;
    let titles: Vec<BarView> = if compact {
        let whole = CommandItem::new("Menu")
            .with_id("menu")
            .with_children(items.to_vec());
        vec![title(state, items, 0, &whole, icon)]
    } else {
        let titles = items.iter().enumerate();
        titles
            .map(|(index, item)| title(state, items, index, item, icon))
            .collect()
    };
    let root = el::<_, CommandMenuBarState, CommandEvent>("div", titles)
        .attr("id", state.id.clone())
        .attr("class", "command-menu-bar")
        .attr("role", "menubar")
        .attr("aria-label", state.label.clone())
        .attr("aria-orientation", "horizontal");
    let root = on_focus_within(
        root,
        |state: &mut CommandMenuBarState, focus: FocusWithin| {
            if !focus.within {
                state.leave();
            }
        },
    );
    let items = items.to_vec();
    on_key(root, move |state: &mut CommandMenuBarState, event| {
        state.fit(&items, compact);
        let answer = if state.open {
            key_in_menu(state, &items, &event)
        } else {
            key_on_title(state, &items, &event)
        };
        match answer {
            Answer::Other => None,
            Answer::Taken(command) => {
                event.prevent_default();
                command
            },
            Answer::Left => Some(CommandEvent::Dismiss),
        }
    })
}

/// A title of the bar, with its menu if that is open.
fn title(
    state: &CommandMenuBarState,
    items: &[CommandItem],
    index: usize,
    item: &CommandItem,
    icon: fn(&str) -> Option<&'static str>,
) -> BarView {
    let compact = state.is_compact();
    let label = item.label.as_str();
    let active = compact || index == state.active;
    let open = state.open && active;
    let bool = |on: bool| if on { "true" } else { "false" };
    let mark = icon(&item.id);
    let hint = mark.map(|_| {
        el("span", label.to_owned())
            .attr("aria-hidden", "true")
            .attr("class", "title-command-hint")
    });
    let mut title =
        el::<_, CommandMenuBarState, CommandEvent>("div", (mark.unwrap_or(label).to_owned(), hint))
            .attr("aria-label", label.to_owned())
            .attr("title", label.to_owned())
            .attr("id", format!("{}-top-{index}", state.id))
            .attr(
                "class",
                if open {
                    "command-menu-bar-item open"
                } else {
                    "command-menu-bar-item"
                },
            )
            .attr("role", "menuitem")
            .attr("tabindex", if active { "0" } else { "-1" })
            .attr("aria-disabled", bool(item.disabled))
            .attr("data-key", item.id.clone());
    if mark.is_some() {
        title = title.attr(crate::TIP_ATTRIBUTE, "");
    }
    if !item.children.is_empty() {
        title = title
            .attr("aria-haspopup", "menu")
            .attr("aria-expanded", bool(open));
    }
    if open {
        title = title.attr("aria-controls", format!("{}-menu", state.id));
    }
    if let Some(reason) = &item.disabled_reason {
        title = title.attr("aria-description", reason.clone());
    }
    let (disabled, opens) = (item.disabled, item.opens());
    let all = items.to_vec();
    let title = on_click(
        title,
        move |state: &mut CommandMenuBarState, click: PointerClick| {
            click.stop_propagation();
            state.fit(&all, compact);
            if state.open && (compact || state.active == index) {
                state.close();
            } else if opens {
                state.show(&all, index, false);
            } else if !disabled && !compact {
                state.active = index;
                return Some(state.choose(&[], false));
            }
            None
        },
    );
    // While one menu is open the pointer opens the others.
    let all = items.to_vec();
    let title = on_hover(
        title,
        move |state: &mut CommandMenuBarState, hover: HoverEvent| {
            let other = state.open && !compact && state.active != index && !disabled;
            if other && hover.phase == HoverPhase::Enter {
                state.show(&all, index, false);
            } else {
                hover.defer_rebuild();
            }
        },
    );
    let title = request_focus(
        // A press on another title keeps the focus in the bar, and so the open menu open.
        focusable_if(title, active || state.open),
        state.focus_active && active && !state.open,
    );
    let menu = open.then(|| menu_view(state, items, label));
    Box::new(el("div", (title, menu)).attr("class", "command-menu-bar-title"))
}

/// The open menu. It keeps the focus while others open from it, and says which item is
/// highlighted.
fn menu_view(
    state: &CommandMenuBarState,
    items: &[CommandItem],
    label: &str,
) -> impl ElementView<CommandMenuBarState, CommandEvent> + use<> {
    let id = row_id(&format!("{}-item", state.id), &state.way_in());
    let menu = Menu {
        id: &id,
        items: state.menu(items),
        place: &state.place,
        beside: !state.is_compact(),
    };
    let mut rows: Vec<BarView> = Vec::new();
    let inner = state.place.at.len().saturating_sub(1);
    let shown = &state.place.at[..if state.is_compact() { inner } else { 0 }];
    if !shown.is_empty() {
        rows.push(Box::new(on_click(
            el::<_, CommandMenuBarState, CommandEvent>("div", "‹ Back")
                .attr("class", "command-menu-bar-row command-menu-bar-back")
                .attr("role", "menuitem")
                .attr("aria-label", "Back to parent menu"),
            |state: &mut CommandMenuBarState, click: PointerClick| {
                click.stop_propagation();
                state.place.back();
            },
        )));
    }
    rows.extend(menu_rows(&menu, shown));
    let around = shown.split_last().and_then(|(last, path)| {
        let item = menu_at(menu.items, path)?.get(*last)?;
        Some(item.label.clone())
    });
    let view = el::<_, CommandMenuBarState, CommandEvent>("div", rows)
        .attr("id", format!("{}-menu", state.id))
        .attr(
            "class",
            if state.is_compact() {
                "command-menu-bar-menu command-menu-bar-compact"
            } else {
                "command-menu-bar-menu"
            },
        )
        .attr("role", "menu")
        .attr("aria-label", around.unwrap_or_else(|| label.to_owned()))
        .attr("tabindex", "0")
        .attr("aria-activedescendant", row_id(&id, &state.place.at));
    pop_up(request_focus(focusable(view), state.focus_active))
}

enum Answer {
    Other,
    Taken(Option<CommandEvent>),
    /// The focus goes on to what comes after the bar.
    Left,
}

/// The way from title to title.
fn go_on(state: &mut CommandMenuBarState, items: &[CommandItem], event: &KeyEvent) -> bool {
    let label = |index: usize| {
        let item: &CommandItem = &items[index];
        (!item.disabled).then_some(item.label.as_str())
    };
    let here = Some(state.active);
    let there = if !state.open && state.type_ahead.take(event) {
        state.type_ahead.find(here, items.len(), label).or(here)
    } else {
        ListNavigation::new(items.len())
            .with_axis(ListAxis::Horizontal)
            .wrapping()
            .go(event, here, |index| label(index).is_some())
    };
    if let Some(there) = there {
        state.active = there;
        state.focus_active = true;
    }
    there.is_some()
}

fn key_on_title(
    state: &mut CommandMenuBarState,
    items: &[CommandItem],
    event: &KeyEvent,
) -> Answer {
    if event.is_shortcut() {
        return Answer::Other;
    }
    if !state.is_compact() && go_on(state, items, event) {
        return Answer::Taken(None);
    }
    let Key::Named(key) = event.key else {
        return Answer::Other;
    };
    let title = items.get(state.active).filter(|_| !state.is_compact());
    let usable = title.is_none_or(|title| !title.disabled) && !items.is_empty();
    match key {
        NamedKey::ArrowDown | NamedKey::ArrowUp | NamedKey::Enter | NamedKey::Space if usable => {
            if title.is_none_or(CommandItem::opens) {
                state.show(items, state.active, key == NamedKey::ArrowUp);
            } else if event.presses() {
                return Answer::Taken(Some(state.choose(&[], false)));
            }
            Answer::Taken(None)
        },
        NamedKey::Escape => {
            state.focus_active = false;
            Answer::Taken(Some(CommandEvent::Dismiss))
        },
        _ => Answer::Other,
    }
}

fn key_in_menu(state: &mut CommandMenuBarState, items: &[CommandItem], event: &KeyEvent) -> Answer {
    let menu = state.menu(items);
    match state.place.answer(menu, event) {
        MenuKey::Other => return Answer::Other,
        MenuKey::Moved => {},
        MenuKey::Past { on } if state.is_compact() => {
            if !on {
                state.close();
            }
        },
        MenuKey::Past { .. } => {
            go_on(state, items, event);
            state.show(items, state.active, false);
        },
        MenuKey::Chosen { stays } => {
            let at = state.place.at.clone();
            return Answer::Taken(Some(state.choose(&at, stays)));
        },
        MenuKey::Close => {
            state.close();
            return Answer::Taken(Some(CommandEvent::Dismiss));
        },
        MenuKey::Leave => {
            state.close();
            return Answer::Left;
        },
    }
    Answer::Taken(None)
}

#[cfg(test)]
#[path = "command_menu_bar/tests.rs"]
mod tests;
