use crate::menu::{HoldsMenu, Menu, MenuKey, MenuLook, MenuPlace, MenuView, menu_rows, row_id};
use crate::{
    Action, ElementView, ExpandEvent, FocusScope, GenetCtx, GenetElement, Key, KeyEvent,
    ListNavigation, NamedKey, PointerClick, View, el, focus_scope, on_click, on_dismiss, on_expand,
    on_key,
};

/// What choosing an item of a menu does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CommandKind {
    #[default]
    Plain,
    /// Switches something that is on or off now.
    Check(bool),
    /// Picks one of several things. Choices that follow each other belong together.
    Choice(bool),
    /// A line between items, which nobody can choose. Lists of commands leave it out.
    Separator,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandItem {
    pub id: String,
    pub label: String,
    pub shortcut: Option<String>,
    pub disabled: bool,
    pub disabled_reason: Option<String>,
    pub children: Vec<CommandItem>,
    pub kind: CommandKind,
}

impl From<&::hest::menu::Command> for CommandItem {
    fn from(command: &::hest::menu::Command) -> Self {
        let mut item = CommandItem::new(command.label.clone()).with_id(command.id.clone());
        if let Some(shortcut) = &command.shortcut {
            item = item.with_shortcut(shortcut.clone());
        }
        if let Some(reason) = &command.disabled_reason {
            item = item.disabled_because(reason.clone());
        }
        item
    }
}

impl CommandItem {
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            id: label.clone(),
            label,
            shortcut: None,
            disabled: false,
            disabled_reason: None,
            children: Vec::new(),
            kind: CommandKind::Plain,
        }
    }

    pub fn check(label: impl Into<String>, on: bool) -> Self {
        Self {
            kind: CommandKind::Check(on),
            ..Self::new(label)
        }
    }

    pub fn choice(label: impl Into<String>, on: bool) -> Self {
        Self {
            kind: CommandKind::Choice(on),
            ..Self::new(label)
        }
    }

    pub fn separator() -> Self {
        Self {
            kind: CommandKind::Separator,
            ..Self::new("")
        }
    }

    pub(crate) fn is_separator(&self) -> bool {
        self.kind == CommandKind::Separator
    }

    /// Whether it opens a menu of its own.
    pub(crate) fn opens(&self) -> bool {
        !self.disabled && self.children.iter().any(|item| !item.is_separator())
    }

    pub(crate) fn checked(&self) -> Option<bool> {
        match self.kind {
            CommandKind::Check(on) | CommandKind::Choice(on) => Some(on),
            CommandKind::Plain | CommandKind::Separator => None,
        }
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn with_shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if !disabled {
            self.disabled_reason = None;
        }
        self
    }

    pub fn disabled_because(mut self, reason: impl Into<String>) -> Self {
        self.disabled = true;
        self.disabled_reason = Some(reason.into());
        self
    }

    pub fn with_children(mut self, children: impl IntoIterator<Item = CommandItem>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandState {
    pub query: String,
    pub selected: usize,
    pub submenu: Option<usize>,
    pub submenu_selected: usize,
    pub label: String,
    pub id: String,
    /// Holds what the fields above cannot say: menus further in, and what is being typed.
    place: MenuPlace,
}

impl Default for CommandState {
    fn default() -> Self {
        Self {
            query: String::new(),
            selected: 0,
            submenu: None,
            submenu_selected: 0,
            label: "Actions".into(),
            id: "cambium-action-list".into(),
            place: MenuPlace::default(),
        }
    }
}

impl CommandState {
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    /// Where the highlight is in a menu. An app may have put it elsewhere since.
    fn place(&self) -> MenuPlace {
        let mut at = vec![self.submenu.unwrap_or(self.selected)];
        at.extend(self.submenu.map(|_| self.submenu_selected));
        if self.place.at.get(..2).unwrap_or(&self.place.at) == at {
            self.place.clone()
        } else {
            MenuPlace::at(at)
        }
    }
}

impl HoldsMenu for CommandState {
    const LOOK: MenuLook = MenuLook {
        item: "command-item",
        label: "command-label",
        reason: "command-disabled-reason",
        shortcut: "command-shortcut",
        arrow: "command-submenu-mark",
        separator: "command-separator",
        // No app loads the sheet that these are in, so they bring along where they lie.
        branch: ("command-branch", Some("position: relative;")),
        submenu: (
            "command-submenu",
            Some("position: absolute; left: 100%; top: 0; z-index: 1;"),
        ),
    };

    fn change_place<R>(&mut self, change: impl FnOnce(&mut MenuPlace) -> R) -> R {
        let mut place = self.place();
        let answer = change(&mut place);
        self.selected = place.at.first().copied().unwrap_or(0);
        self.submenu = (place.at.len() > 1).then_some(self.selected);
        self.submenu_selected = place.at.get(1).copied().unwrap_or(0);
        self.place = place;
        answer
    }

    fn choose(&mut self, path: &[usize], stays: bool) -> CommandEvent {
        if stays {
            CommandEvent::Toggle(path.to_vec())
        } else {
            CommandEvent::Activate(path.to_vec())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CommandSurfaceKind {
    Palette,
    Picker,
    ContextMenu { x: f32, y: f32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandEvent {
    /// The item at this path was chosen, and the menu is done with.
    Activate(Vec<usize>),
    /// Switch the check item at this path, or pick this choice. The menu stays open.
    Toggle(Vec<usize>),
    Dismiss,
}

impl Action for CommandEvent {}

pub fn command_surface(
    state: &CommandState,
    items: &[CommandItem],
    kind: CommandSurfaceKind,
) -> impl View<CommandState, CommandEvent, GenetCtx, Element = GenetElement>
+ ElementView<CommandState, CommandEvent>
+ use<> {
    let (rows, active) = match kind {
        CommandSurfaceKind::ContextMenu { .. } => context_menu(state, items),
        CommandSurfaceKind::Palette | CommandSurfaceKind::Picker => options(state, items, kind),
    };
    let palette = kind == CommandSurfaceKind::Palette;
    let (query_class, list_class, list_role, list_id) = if palette {
        (
            "command-query action-list-query",
            "command-items action-list-options",
            "listbox",
            format!("{}-options", state.id),
        )
    } else {
        (
            "command-query",
            "command-items",
            "presentation",
            format!("{}-items", state.id),
        )
    };
    let query = (!state.query.is_empty()).then(|| {
        el::<_, CommandState, CommandEvent>("div", format!("{}: {}", state.label, state.query))
            .attr("class", query_class)
            .attr("aria-hidden", "true")
    });
    let mut list = el::<_, CommandState, CommandEvent>("div", rows)
        .attr("id", list_id.clone())
        .attr("class", list_class)
        .attr("role", list_role);
    if palette {
        list = list.attr("aria-label", state.label.clone());
    }
    let mut root = el::<_, CommandState, CommandEvent>("div", (query, list))
        .attr("id", state.id.clone())
        .attr("class", kind.root_class())
        .attr("role", kind.root_role())
        .attr("aria-label", state.label.clone())
        .attr("aria-activedescendant", active)
        .attr("tabindex", "0");
    if palette {
        root = root
            .attr("aria-autocomplete", "list")
            .attr("aria-expanded", "true")
            .attr("aria-controls", list_id);
    }
    if let CommandSurfaceKind::ContextMenu { x, y } = kind {
        root = root.attr(
            "style",
            format!("position: absolute; left: {x}px; top: {y}px;"),
        );
    }
    let items = items.to_vec();
    let root = on_key(root, move |state: &mut CommandState, event| match kind {
        CommandSurfaceKind::ContextMenu { .. } => keyboard::in_menu(state, &items, &event),
        CommandSurfaceKind::Palette | CommandSurfaceKind::Picker => {
            keyboard::in_list(state, &items, kind, &event)
        },
    });
    // A picker is a part of what it stands in. The others open over it.
    let opens = kind != CommandSurfaceKind::Picker;
    let scope = on_dismiss(
        focus_scope(root, opens.then(FocusScope::returning)),
        |_: &mut CommandState, _| CommandEvent::Dismiss,
    )
    .enabled(opens);
    // A combo box that is open says that it closes.
    on_expand(scope, |_: &mut CommandState, event: ExpandEvent| {
        (!event.expanded).then_some(CommandEvent::Dismiss)
    })
    .enabled(palette)
}

pub fn command_palette(
    state: &CommandState,
    items: &[CommandItem],
) -> impl View<CommandState, CommandEvent, GenetCtx, Element = GenetElement>
+ ElementView<CommandState, CommandEvent>
+ use<> {
    command_surface(state, items, CommandSurfaceKind::Palette)
}

pub fn command_picker(
    state: &CommandState,
    items: &[CommandItem],
) -> impl View<CommandState, CommandEvent, GenetCtx, Element = GenetElement>
+ ElementView<CommandState, CommandEvent>
+ use<> {
    command_surface(state, items, CommandSurfaceKind::Picker)
}

pub fn command_menu(
    state: &CommandState,
    items: &[CommandItem],
    x: f32,
    y: f32,
) -> impl View<CommandState, CommandEvent, GenetCtx, Element = GenetElement>
+ ElementView<CommandState, CommandEvent>
+ use<> {
    command_surface(state, items, CommandSurfaceKind::ContextMenu { x, y })
}

impl CommandSurfaceKind {
    fn root_role(self) -> &'static str {
        match self {
            Self::Palette => "combobox",
            Self::Picker => "listbox",
            Self::ContextMenu { .. } => "menu",
        }
    }

    fn root_class(self) -> &'static str {
        match self {
            Self::Palette => "command-surface command-palette action-list",
            Self::Picker => "command-surface command-picker",
            Self::ContextMenu { .. } => "command-surface command-menu",
        }
    }
}

/// The rows of a context menu, and the id of the highlighted one.
fn context_menu(
    state: &CommandState,
    items: &[CommandItem],
) -> (Vec<MenuView<CommandState>>, String) {
    let mut place = state.place();
    place.fit(items);
    let id = format!("{}-item", state.id);
    let menu = Menu {
        id: &id,
        items,
        place: &place,
        beside: true,
    };
    let active = if place.at.is_empty() {
        String::new()
    } else {
        row_id(&id, &place.at)
    };
    (menu_rows(&menu, &[]), active)
}

/// The commands that a palette or a picker shows, each with its place among all of them.
fn shown<'a>(
    state: &CommandState,
    items: &'a [CommandItem],
    kind: CommandSurfaceKind,
) -> Vec<(usize, &'a CommandItem)> {
    let query = state.query.to_lowercase();
    let found = |item: &CommandItem| {
        kind != CommandSurfaceKind::Palette || item.label.to_lowercase().contains(&query)
    };
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| !item.is_separator() && found(item))
        .collect()
}

/// The highlighted command: the selected one, or the nearest after it that can be used, or the
/// first.
fn highlighted(state: &CommandState, shown: &[(usize, &CommandItem)]) -> Option<usize> {
    let usable = |position: &usize| shown.get(*position).is_some_and(|(_, item)| !item.disabled);
    (state.selected..shown.len())
        .find(usable)
        .or_else(|| (0..shown.len()).find(usable))
}

/// The rows of a palette or a picker, and the id of the highlighted one.
fn options(
    state: &CommandState,
    items: &[CommandItem],
    kind: CommandSurfaceKind,
) -> (Vec<MenuView<CommandState>>, String) {
    let shown = shown(state, items, kind);
    let highlighted = highlighted(state, &shown);
    let id = match kind {
        CommandSurfaceKind::Palette => format!("{}-option", state.id),
        _ => format!("{}-item", state.id),
    };
    let rows = shown.iter().enumerate().map(|(position, (index, item))| {
        option(
            row_id(&id, &[*index]),
            *index,
            item,
            Some(position) == highlighted,
            kind,
        )
    });
    let active = highlighted.map_or(String::new(), |position| row_id(&id, &[shown[position].0]));
    (rows.collect(), active)
}

fn option(
    id: String,
    index: usize,
    item: &CommandItem,
    highlighted: bool,
    kind: CommandSurfaceKind,
) -> MenuView<CommandState> {
    let unsaid = |class: &'static str, text: &str| {
        el::<_, CommandState, CommandEvent>("span", text.to_owned())
            .attr("class", class)
            .attr("aria-hidden", "true")
    };
    let mut class = String::from("command-item");
    if kind == CommandSurfaceKind::Palette {
        class.push_str(" action-item");
    }
    if highlighted {
        class.push_str(" selected");
    }
    let bool = |on: bool| if on { "true" } else { "false" };
    let look = CommandState::LOOK;
    let mut row = el::<_, CommandState, CommandEvent>(
        "div",
        (
            el::<_, CommandState, CommandEvent>("span", item.label.clone())
                .attr("class", look.label),
            item.disabled_reason
                .as_deref()
                .map(|reason| unsaid(look.reason, reason)),
            item.shortcut
                .as_deref()
                .map(|shortcut| unsaid(look.shortcut, shortcut)),
            (!item.children.is_empty()).then(|| unsaid(look.arrow, "›")),
        ),
    )
    .attr("id", id)
    .attr("data-key", item.id.clone())
    .attr("class", class)
    .attr("role", "option")
    .attr("aria-disabled", bool(item.disabled))
    .attr("aria-selected", bool(highlighted));
    if let Some(on) = item.checked() {
        row = row.attr("aria-checked", bool(on));
    }
    if let Some(reason) = &item.disabled_reason {
        row = row.attr("aria-description", reason.clone());
    }
    let disabled = item.disabled;
    Box::new(on_click(
        row,
        move |_: &mut CommandState, _: PointerClick| {
            (!disabled).then(|| CommandEvent::Activate(vec![index]))
        },
    ))
}

#[path = "command_surface/keyboard.rs"]
mod keyboard;

#[cfg(test)]
#[path = "command_surface/tests.rs"]
mod tests;
