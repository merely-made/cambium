use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::{AnyView, GenetAppRunner, Modifiers, TextInput, button, el, text_field};

#[derive(Default)]
struct App {
    note: TextInput,
    opened: bool,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<App, fn(&App) -> Child, Child>;

fn page(app: &App) -> Child {
    let one = button("one", |app: &mut App, _| app.opened = true);
    let two = button("two", |_: &mut App, _| {});
    let note = crate::lens(
        |note: &mut TextInput| text_field(note),
        |app: &mut App| &mut app.note,
    );
    let opened = app
        .opened
        .then(|| crate::request_focus(button("inside", |_: &mut App, _| {}), true));
    Box::new(el::<_, App, ()>("main", (one, two, note, opened)))
}

fn open() -> (Runner, Vec<NodeId>) {
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let runner = Runner::new(dom, page, App::default());
    let all = runner.focusables();
    (runner, all)
}

fn key(runner: &mut Runner, key: Key, mods: Modifiers) {
    runner.dispatch_key(KeyEvent::with_mods(key, mods));
}

#[test]
fn a_key_shows_the_focus_and_a_press_does_not() {
    let (mut runner, all) = open();
    assert!(!runner.focus_shows(), "nothing has it");
    key(&mut runner, Key::Named(NamedKey::Tab), Modifiers::default());
    assert_eq!((runner.focus(), runner.focus_shows()), (Some(all[0]), true));
    runner.note_press(all[1]);
    assert_eq!(
        (runner.focus(), runner.focus_shows()),
        (Some(all[1]), false)
    );
    key(&mut runner, Key::Named(NamedKey::Tab), Modifiers::default());
    assert!(runner.focus_shows());
}

#[test]
fn a_key_after_a_press_shows_it_where_it_is() {
    let (mut runner, all) = open();
    runner.note_press(all[1]);
    let ctrl = Modifiers {
        ctrl: true,
        ..Default::default()
    };
    key(&mut runner, Key::Character("s".into()), ctrl);
    key(&mut runner, Key::Named(NamedKey::Alt), Modifiers::default());
    assert!(
        !runner.focus_shows(),
        "a command is not a way through a page"
    );
    key(
        &mut runner,
        Key::Named(NamedKey::ArrowDown),
        Modifiers::default(),
    );
    assert_eq!((runner.focus(), runner.focus_shows()), (Some(all[1]), true));
}

#[test]
fn a_field_shows_it_after_a_press_too() {
    let (mut runner, all) = open();
    runner.note_press(all[2]);
    assert!(runner.focus_shows());
    runner.note_press(all[0]);
    assert!(!runner.focus_shows());
}

/// As when a click opens a dialog, and then Enter does.
#[test]
fn what_an_opening_focuses_goes_by_what_opened_it() {
    for by_key in [false, true] {
        let (mut runner, all) = open();
        if by_key {
            runner.set_focus(Some(all[0]));
            key(
                &mut runner,
                Key::Named(NamedKey::Enter),
                Modifiers::default(),
            );
        } else {
            runner.dispatch_click(all[0], PointerClick::at((0.0, 0.0)));
        }
        assert!(runner.state().opened);
        assert_eq!(runner.focus(), runner.focusables().last().copied());
        assert_eq!(runner.focus_shows(), by_key);
    }
}

#[test]
fn a_request_shows_it() {
    let (mut runner, all) = open();
    runner.note_press(all[0]);
    runner.set_focus(Some(all[1]));
    assert!(!runner.focus_shows(), "the app answers the press");
    runner.show_focus();
    runner.set_focus(Some(all[0]));
    assert!(runner.focus_shows());
}
