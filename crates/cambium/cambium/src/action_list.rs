use crate::{
    Action, CommandEvent, CommandItem, CommandState, GenetCtx, GenetElement, View, command_palette,
    map_action,
};

pub type ActionItem = CommandItem;
pub type ActionListState = CommandState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionListEvent {
    Activate(usize),
    Dismiss,
}

impl Action for ActionListEvent {}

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

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use genet_scripted_dom::ScriptedDom;

    use super::*;
    use crate::{DomHandle, GenetAppRunner, Key, KeyEvent, NamedKey};

    #[test]
    fn keyboard_filters_moves_and_activates_original_index() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::new(
            dom,
            |state: &ActionListState| {
                action_list(
                    state,
                    &[
                        ActionItem::new("Open"),
                        ActionItem::new("Close").disabled(true),
                        ActionItem::new("Copy"),
                    ],
                )
            },
            ActionListState::default(),
        );
        runner.set_focus(Some(runner.root()));

        runner.dispatch_key(KeyEvent::new(Key::Character("o".into())));
        assert_eq!(runner.state().query, "o");

        let actions = runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
        assert!(actions.is_empty());
        let actions = runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)));
        assert_eq!(actions, [ActionListEvent::Activate(2)]);
    }
}
