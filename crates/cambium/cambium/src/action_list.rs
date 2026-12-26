use crate::{
    Action, CommandEvent, CommandItem, CommandPalette, GenetCtx, GenetElement, View,
    command_palette, map_action,
};

pub type ActionItem = CommandItem;
pub type ActionListState = CommandPalette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionListEvent {
    Activate(usize),
    Dismiss,
}

impl Action for ActionListEvent {}

/// A palette of commands that lie in no menus, each known by its place among them.
pub fn action_list(
    state: &ActionListState,
    items: &[ActionItem],
) -> impl View<ActionListState, ActionListEvent, GenetCtx, Element = GenetElement> + use<> {
    map_action(command_palette(state, items), |_state, event| match event {
        CommandEvent::Activate(path) | CommandEvent::Toggle(path) => {
            ActionListEvent::Activate(path.first().copied().unwrap_or(0))
        },
        CommandEvent::Dismiss => ActionListEvent::Dismiss,
    })
}
