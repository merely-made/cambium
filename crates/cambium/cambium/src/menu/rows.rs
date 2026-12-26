//! The items of a menu as elements.
use meristem::{AnyView, ViewSequence};

use super::{MenuPlace, first_item, menu_at};
use crate::{
    CommandEvent, CommandItem, CommandKind, El, ElementView, GenetCtx, GenetElement, HoverEvent,
    HoverPhase, PointerClick, PointerRest, el, on_click, on_hover, on_pointer_rest, pop_up,
};

pub(crate) type MenuView<State> = Box<dyn AnyView<State, CommandEvent, GenetCtx, GenetElement>>;

/// What the parts of a menu are called in a sheet.
pub(crate) struct MenuLook {
    pub item: &'static str,
    pub label: &'static str,
    pub reason: &'static str,
    pub shortcut: &'static str,
    pub arrow: &'static str,
    pub separator: &'static str,
    /// Holds an item together with the menu that opens from it. Each has a class, and a style if
    /// that is not in a sheet.
    pub branch: (&'static str, Option<&'static str>),
    pub submenu: (&'static str, Option<&'static str>),
}

/// The state of a control that has a menu.
pub(crate) trait HoldsMenu: Sized + 'static {
    const LOOK: MenuLook;

    fn change_place<R>(&mut self, change: impl FnOnce(&mut MenuPlace) -> R) -> R;
    /// The item at a path in the menu was chosen.
    fn choose(&mut self, path: &[usize], stays: bool) -> CommandEvent;
}

/// The id of an item, which begins with that of its menu.
pub(crate) fn row_id(menu: &str, path: &[usize]) -> String {
    path.iter()
        .fold(menu.to_owned(), |id, index| format!("{id}-{index}"))
}

/// One menu with all that opens from it.
pub(crate) struct Menu<'a> {
    /// What the ids of its items begin with.
    pub id: &'a str,
    pub items: &'a [CommandItem],
    pub place: &'a MenuPlace,
    /// Open menus lie beside their items. Otherwise one takes the place of the other.
    pub beside: bool,
}

/// The items of the menu at `path`.
pub(crate) fn menu_rows<State: HoldsMenu>(menu: &Menu<'_>, path: &[usize]) -> Vec<MenuView<State>> {
    let items = menu_at(menu.items, path).unwrap_or_default();
    let marked = items.iter().any(|item| item.checked().is_some());
    let is_choice = |item: &CommandItem| matches!(item.kind, CommandKind::Choice(_));
    let mut rows = Vec::new();
    let mut next = 0;
    for together in items.chunk_by(|one, other| is_choice(one) && is_choice(other)) {
        let first = next;
        next += together.len();
        let parts = (first..next).map(|index| part(menu, [path, &[index]].concat(), marked));
        if is_choice(&together[0]) {
            let choices: Vec<_> = parts.collect();
            rows.push(Box::new(el("div", choices).attr("role", "group")) as MenuView<State>);
        } else {
            rows.extend(parts);
        }
    }
    rows
}

/// An item, with its menu beside it if that is open.
fn part<State: HoldsMenu>(menu: &Menu<'_>, path: Vec<usize>, marked: bool) -> MenuView<State> {
    let look = State::LOOK;
    let (index, before) = path.split_last().expect("an item has a place");
    let item = &menu_at(menu.items, before).unwrap_or_default()[*index];
    if item.is_separator() {
        return Box::new(
            el::<_, State, CommandEvent>("div", ())
                .attr("class", look.separator)
                .attr("role", "separator"),
        );
    }
    let row = answering::<State>(menu, item, &path, row::<State>(menu, item, &path, marked));
    if !menu.beside || item.children.is_empty() {
        return Box::new(row);
    }
    let submenu = menu.place.shows(&path).then(|| {
        let submenu = looking("div", menu_rows::<State>(menu, &path), look.submenu)
            .attr("id", row_id(menu.id, &path) + "-menu")
            .attr("role", "menu")
            .attr("aria-label", item.label.clone());
        pop_up(submenu)
    });
    Box::new(looking("div", (row, submenu), look.branch))
}

fn looking<Seq, State>(
    name: &str,
    children: Seq,
    (class, style): (&str, Option<&str>),
) -> El<Seq, State, CommandEvent>
where
    State: 'static,
    Seq: ViewSequence<State, CommandEvent, GenetCtx, GenetElement>,
{
    let element = el(name, children).attr("class", class.to_owned());
    match style {
        Some(style) => element.attr("style", style.to_owned()),
        None => element,
    }
}

/// A row that hears the pointer.
fn answering<State: HoldsMenu>(
    menu: &Menu<'_>,
    item: &CommandItem,
    path: &[usize],
    row: impl ElementView<State, CommandEvent>,
) -> impl ElementView<State, CommandEvent> {
    let disabled = item.disabled;
    let opens = first_item(&item.children).filter(|_| !disabled);
    let pressed = path.to_vec();
    let row = on_click(row, move |state: &mut State, click: PointerClick| {
        click.stop_propagation();
        if let Some(first) = opens {
            state.change_place(|place| place.enter(&pressed, first));
        }
        (opens.is_none() && !disabled).then(|| state.choose(&pressed, false))
    });
    let pointed = path.to_vec();
    let row = on_hover(row, move |state: &mut State, hover: HoverEvent| {
        let left = hover.phase == HoverPhase::Leave;
        if left || !state.change_place(|place| place.point_at(&pointed)) {
            hover.defer_rebuild();
        }
    });
    let rested = path.to_vec();
    on_pointer_rest(row, move |state: &mut State, _: PointerRest| {
        state.change_place(|place| place.rest_on(&rested, opens.is_some()));
    })
    .enabled(menu.beside)
}

fn row<State: HoldsMenu>(
    menu: &Menu<'_>,
    item: &CommandItem,
    path: &[usize],
    marked: bool,
) -> impl ElementView<State, CommandEvent> + use<State> {
    let look = State::LOOK;
    let unsaid = |class: &str, text: &str| {
        el::<_, State, CommandEvent>("span", text.to_owned())
            .attr("class", class.to_owned())
            .attr("aria-hidden", "true")
    };
    let mark = marked.then(|| {
        let round = matches!(item.kind, CommandKind::Choice(_));
        let class = match (item.checked() == Some(true), round) {
            (false, _) => "control-mark",
            (true, false) => "control-mark on",
            (true, true) => "control-mark on round",
        };
        unsaid(class, "")
    });
    let mut class = look.item.to_owned();
    if marked {
        class.push_str(" marked");
    }
    if menu.place.at.starts_with(path) {
        class.push_str(" selected");
    }
    let bool = |on: bool| if on { "true" } else { "false" };
    let mut row = el::<_, State, CommandEvent>(
        "div",
        (
            mark,
            el::<_, State, CommandEvent>("span", item.label.clone()).attr("class", look.label),
            item.disabled_reason
                .as_deref()
                .map(|reason| unsaid(look.reason, reason)),
            item.shortcut
                .as_deref()
                .map(|shortcut| unsaid(look.shortcut, shortcut)),
            (!item.children.is_empty()).then(|| unsaid(look.arrow, "›")),
        ),
    )
    .attr("id", row_id(menu.id, path))
    .attr("data-key", item.id.clone())
    .attr("class", class)
    .attr(
        "role",
        match item.kind {
            CommandKind::Check(_) => "menuitemcheckbox",
            CommandKind::Choice(_) => "menuitemradio",
            CommandKind::Plain | CommandKind::Separator => "menuitem",
        },
    )
    .attr("aria-label", item.label.clone())
    .attr("aria-disabled", bool(item.disabled));
    if let Some(on) = item.checked() {
        row = row.attr("aria-checked", bool(on));
    }
    if let Some(reason) = &item.disabled_reason {
        row = row.attr("aria-description", reason.clone());
    }
    if let Some(shortcut) = item.shortcut.as_deref().and_then(key_shortcuts) {
        row = row.attr("aria-keyshortcuts", shortcut);
    }
    if !item.children.is_empty() {
        let open = menu.beside && menu.place.shows(path);
        row = row
            .attr("aria-haspopup", "menu")
            .attr("aria-expanded", bool(open));
        if open {
            row = row.attr("aria-controls", row_id(menu.id, path) + "-menu");
        }
    }
    row
}

/// A shortcut as people read it, in the names that `aria-keyshortcuts` has for its keys. Keys to
/// be pressed one after another cannot be said there.
pub(crate) fn key_shortcuts(shown: &str) -> Option<String> {
    const NAMES: [(&str, &str); 25] = [
        ("Ctrl", "Control"),
        ("⌃", "Control"),
        ("Cmd", "Meta"),
        ("Command", "Meta"),
        ("⌘", "Meta"),
        ("Win", "Meta"),
        ("Super", "Meta"),
        ("Opt", "Alt"),
        ("Option", "Alt"),
        ("⌥", "Alt"),
        ("⇧", "Shift"),
        ("Esc", "Escape"),
        ("Del", "Delete"),
        ("Ins", "Insert"),
        ("Return", "Enter"),
        ("PgUp", "PageUp"),
        ("PgDn", "PageDown"),
        ("Up", "ArrowUp"),
        ("Down", "ArrowDown"),
        ("Left", "ArrowLeft"),
        ("Right", "ArrowRight"),
        ("↑", "ArrowUp"),
        ("↓", "ArrowDown"),
        ("←", "ArrowLeft"),
        ("→", "ArrowRight"),
    ];
    let name = |key: &str| {
        let known = NAMES.iter().find(|(shown, _)| *shown == key);
        known.map_or(key.to_owned(), |(_, name)| (*name).to_owned())
    };
    let mut keys = Vec::new();
    let mut rest = shown.trim();
    // macOS writes them without a plus between.
    while let Some(sign) = rest.chars().next().filter(|sign| "⌃⌥⇧⌘".contains(*sign)) {
        keys.push(name(&sign.to_string()));
        rest = rest[sign.len_utf8()..].trim_start_matches('+').trim_start();
    }
    // The last key may be the plus itself.
    let plus = rest == "+" || rest.ends_with("++");
    keys.extend(
        rest.split('+')
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(name),
    );
    if plus {
        keys.push("Plus".to_owned());
    }
    let one_at_a_time = keys.iter().any(|key| key.contains(char::is_whitespace));
    (!one_at_a_time && !keys.is_empty()).then(|| keys.join("+"))
}
