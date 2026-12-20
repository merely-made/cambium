#![warn(missing_docs)]

use crate::{
    Action, CommandEvent, CommandItem, CommandState, GenetCtx, GenetElement, View, command_picker,
    map_action, request_focus,
};
use dramatis::roster::{Roster, RosterEntry};
use identity::vault::ProfileId;

const CREATE_ROW_ID: &str = "\u{0}persona-picker:create";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickerEvent {
    Chose(ProfileId),
    CreateRequested,
    Dismissed,
}

impl Action for PickerEvent {}

pub fn picker_state() -> CommandState {
    CommandState::default()
        .with_label("Persona")
        .with_id("persona-picker")
}

pub fn roster_items(roster: &Roster) -> Vec<CommandItem> {
    let mut items: Vec<CommandItem> = roster.entries.iter().map(persona_item).collect();
    items.push(
        CommandItem::new(if roster.is_empty() {
            "Create your first persona…"
        } else {
            "New persona…"
        })
        .with_id(CREATE_ROW_ID),
    );
    items
}

fn persona_item(entry: &RosterEntry) -> CommandItem {
    let label = if entry.display_name.trim().is_empty() {
        entry.id.0.clone()
    } else {
        entry.display_name.clone()
    };
    let column = if entry.chosen {
        "in use".to_string()
    } else {
        match entry.slot_count {
            0 => String::new(),
            1 => "1 key".to_string(),
            n => format!("{n} keys"),
        }
    };
    let item = CommandItem::new(label).with_id(entry.id.0.as_str());
    if column.is_empty() {
        item
    } else {
        item.with_shortcut(column)
    }
}

pub fn persona_picker(
    state: &CommandState,
    roster: &Roster,
) -> impl View<CommandState, PickerEvent, GenetCtx, Element = GenetElement> + use<> {
    picker(state, roster, false)
}

pub fn persona_picker_focused(
    state: &CommandState,
    roster: &Roster,
) -> impl View<CommandState, PickerEvent, GenetCtx, Element = GenetElement> + use<> {
    picker(state, roster, true)
}

fn picker(
    state: &CommandState,
    roster: &Roster,
    focus: bool,
) -> impl View<CommandState, PickerEvent, GenetCtx, Element = GenetElement> + use<> {
    let items = roster_items(roster);
    let ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    map_action(
        request_focus(command_picker(state, &items), focus),
        move |_state, event| {
            let CommandEvent::Activate(path) = event else {
                return PickerEvent::Dismissed;
            };
            match path.first().and_then(|index| ids.get(*index)) {
                Some(id) if id == CREATE_ROW_ID => PickerEvent::CreateRequested,
                Some(id) => PickerEvent::Chose(ProfileId(id.clone())),
                None => PickerEvent::Dismissed,
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str, slots: usize, chosen: bool) -> RosterEntry {
        RosterEntry {
            id: ProfileId(id.into()),
            display_name: name.into(),
            slot_count: slots,
            chosen,
        }
    }

    fn roster(entries: Vec<RosterEntry>) -> Roster {
        let chosen = entries
            .iter()
            .find(|e| e.chosen)
            .map(|e| e.id.clone())
            .unwrap_or(ProfileId("default".into()));
        Roster {
            entries,
            chosen,
            description: "test storage".into(),
        }
    }

    #[test]
    fn the_persona_in_use_says_so_and_the_others_report_their_keys() {
        let items = roster_items(&roster(vec![
            entry("work", "Work", 3, true),
            entry("alt", "Late Night Alt", 1, false),
            entry("bare", "Bare", 0, false),
        ]));
        assert_eq!(items[0].shortcut.as_deref(), Some("in use"));
        assert_eq!(items[1].shortcut.as_deref(), Some("1 key"));
        assert_eq!(
            items[2].shortcut, None,
            "a persona with no keys says nothing"
        );
    }

    #[test]
    fn a_persona_without_a_display_name_falls_back_to_its_id() {
        let items = roster_items(&roster(vec![entry("work", "   ", 0, false)]));
        assert_eq!(items[0].label, "work");
    }

    #[test]
    fn every_row_carries_its_profile_id_so_activation_resolves_by_identity() {
        let items = roster_items(&roster(vec![
            entry("work", "Work", 0, true),
            entry("alt", "Alt", 0, false),
        ]));
        let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["work", "alt", CREATE_ROW_ID]);
    }

    #[test]
    fn a_fresh_vault_offers_the_first_persona_rather_than_an_empty_list() {
        let items = roster_items(&roster(Vec::new()));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "Create your first persona…");
        assert_eq!(items[0].id, CREATE_ROW_ID);
    }

    #[test]
    fn a_persona_named_like_the_create_row_is_still_pickable() {
        let items = roster_items(&roster(vec![entry(
            "new-persona",
            "New persona…",
            0,
            false,
        )]));
        assert_ne!(items[0].id, CREATE_ROW_ID);
        assert_eq!(items[1].id, CREATE_ROW_ID);
    }
}
