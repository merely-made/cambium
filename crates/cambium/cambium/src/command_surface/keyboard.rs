use super::*;

pub(super) fn in_menu(
    state: &mut CommandState,
    items: &[CommandItem],
    event: &KeyEvent,
) -> Option<CommandEvent> {
    let (key, at) = state.change_place(|place| {
        place.fit(items);
        (place.answer(items, event), place.at.clone())
    });
    if !matches!(key, MenuKey::Other | MenuKey::Leave) {
        event.prevent_default();
    }
    match key {
        MenuKey::Chosen { stays } => Some(state.choose(&at, stays)),
        MenuKey::Close | MenuKey::Leave => Some(CommandEvent::Dismiss),
        MenuKey::Other | MenuKey::Moved | MenuKey::Past { .. } => None,
    }
}

pub(super) fn in_list(
    state: &mut CommandState,
    items: &[CommandItem],
    kind: CommandSurfaceKind,
    event: &KeyEvent,
) -> Option<CommandEvent> {
    let shown = shown(state, items, kind);
    let here = highlighted(state, &shown);
    let label = |position: usize| {
        let (_, item) = shown[position];
        (!item.disabled).then_some(item.label.as_str())
    };
    let picks = kind == CommandSurfaceKind::Picker;
    let there = if picks && state.place.type_ahead.take(event) {
        let found = state.place.type_ahead.find(here, shown.len(), label);
        found.or(here)
    } else {
        ListNavigation::new(shown.len())
            .with_page(10)
            .wrapping()
            .go(event, here, |position| label(position).is_some())
    };
    let chosen = here.map(|position| CommandEvent::Activate(vec![shown[position].0]));
    let mut answer = None;
    match &event.key {
        _ if there.is_some() => state.selected = there.unwrap_or_default(),
        _ if event.is_shortcut() => return None,
        Key::Named(NamedKey::Enter) => answer = chosen,
        Key::Named(NamedKey::Space) if picks => answer = chosen,
        Key::Named(NamedKey::Escape) => answer = Some(CommandEvent::Dismiss),
        Key::Named(NamedKey::Space) => search(state, |query| query.push(' ')),
        Key::Named(NamedKey::Backspace) if !picks => search(state, |query| {
            query.pop();
        }),
        Key::Character(text) if !picks => search(state, |query| query.push_str(text)),
        _ => return None,
    }
    event.prevent_default();
    answer
}

fn search(state: &mut CommandState, change: impl FnOnce(&mut String)) {
    change(&mut state.query);
    state.selected = 0;
}
