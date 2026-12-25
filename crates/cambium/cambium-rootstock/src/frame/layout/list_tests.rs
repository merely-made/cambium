//! An open list goes along with the option that the keys have come to.
use super::*;
use crate::{Key, KeyPress, NamedKey};
use cambium::{AnyView, GenetCtx, GenetElement, SelectState, select};
use std::{cell::RefCell, rc::Rc, sync::Arc};

const SHEET: &str = ".select-box, .select-option { height: 20px } \
     .select-list { height: 60px; width: 100px; overflow: scroll }";

type Child = Box<dyn AnyView<SelectState, (), GenetCtx, GenetElement>>;
type Logic = fn(&SelectState) -> Child;

/// Ten pears and then ten plums.
fn view(state: &SelectState) -> Child {
    let names: Vec<_> = ["pear", "plum"]
        .iter()
        .flat_map(|name| (0..10).map(move |at| format!("{name} {at}")))
        .collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    Box::new(select(state, &names))
}

fn open() -> Host<SelectState, Logic, Child> {
    let mut state: crate::HostState<SelectState, Logic, Child> = crate::HostState::new();
    state.shared.sheet = SHEET.into();
    let mut runner = crate::Runner::new(
        Rc::new(RefCell::new(crate::ScriptedDom::new())),
        view as Logic,
        SelectState::new(0),
    );
    let field = runner.focusables()[0];
    runner.set_focus(Some(field));
    state.runner = Some(runner);
    let wake = crate::HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let hooks = crate::HostHooks::inert();
    let mut host = Host::new(crate::HostOptions::default(), None, hooks, state, wake);
    host.relayout(300.0, 300.0);
    host
}

#[test]
fn an_open_list_goes_along_with_the_keys() {
    let mut host = open();
    let mut press = |key: Key| {
        host.key(&KeyPress::new(key));
        host.relayout(300.0, 300.0);
        let layout = host.s.layout.as_ref().unwrap();
        let scrolled = layout
            .element_scroll()
            .values()
            .next()
            .map_or(0.0, |at| at.1);
        let state = host.s.runner.as_ref().unwrap().state();
        (state.highlighted(), scrolled)
    };
    assert_eq!(press(Key::Named(NamedKey::ArrowDown)), (Some(0), 0.0));
    assert_eq!(press(Key::Named(NamedKey::End)), (Some(19), 340.0));
    assert_eq!(press(Key::Named(NamedKey::ArrowUp)), (Some(18), 340.0));
    assert_eq!(press(Key::Named(NamedKey::Home)), (Some(0), 0.0));
    // The two letters come right after each other, so they are one word.
    assert_eq!(press(Key::Character("p".into())), (Some(1), 0.0));
    assert_eq!(press(Key::Character("l".into())), (Some(10), 160.0));
}
