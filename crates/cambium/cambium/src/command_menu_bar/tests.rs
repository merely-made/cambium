use super::*;
use crate::{DomHandle, GenetAppRunner};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use std::{cell::RefCell, rc::Rc};

fn items() -> Vec<CommandItem> {
    vec![
        CommandItem::new("File").with_id("file").with_children([
            CommandItem::new("Open")
                .with_id("open")
                .with_shortcut("Ctrl+O"),
            CommandItem::new("Export").with_id("export").with_children([
                CommandItem::new("Plain text").with_id("plain"),
                CommandItem::new("PDF")
                    .with_id("pdf")
                    .disabled_because("PDF unavailable"),
            ]),
            CommandItem::new("Close")
                .with_id("close")
                .disabled_because("Keep one document open"),
        ]),
        CommandItem::new("Edit")
            .with_id("edit")
            .with_children([CommandItem::new("Undo").with_id("undo")]),
    ]
}

fn attr<'a>(dom: &'a ScriptedDom, node: NodeId, name: &str) -> Option<&'a str> {
    dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
}

fn find(dom: &ScriptedDom, root: NodeId, name: &str, value: &str) -> Option<NodeId> {
    if attr(dom, root, name) == Some(value) {
        return Some(root);
    }
    dom.dom_children(root)
        .find_map(|child| find(dom, child, name, value))
}

/// The title, and the highlighted item of each open menu.
fn way(state: &CommandMenuBarState) -> Vec<usize> {
    [state.way_in().as_slice(), &state.place.at].concat()
}

#[test]
fn top_roving_and_command_activation_keep_original_path() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |state: &CommandMenuBarState| command_menu_bar(state, &items(), false),
        CommandMenuBarState::default(),
    );
    assert_eq!(attr(&dom.borrow(), runner.root(), "role"), Some("menubar"));
    runner.set_focus(Some(runner.root()));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowRight)));
    assert_eq!(runner.state().active, 1);
    let edit = find(&dom.borrow(), runner.root(), "data-key", "edit").expect("Edit item");
    assert_eq!(attr(&dom.borrow(), edit, "tabindex"), Some("0"));
    assert_eq!(runner.focus(), Some(edit));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Home)));
    assert_eq!(runner.state().active, 0);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    let row = find(&dom.borrow(), runner.root(), "data-key", "open").expect("open row");
    assert_eq!(attr(&dom.borrow(), row, "role"), Some("menuitem"));
    assert_eq!(
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter))),
        [CommandEvent::Activate(vec![0, 0])]
    );
}

#[test]
fn submenu_disabled_item_is_described_and_inert() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |state: &CommandMenuBarState| command_menu_bar(state, &items(), false),
        CommandMenuBarState::default(),
    );
    runner.set_focus(Some(runner.root()));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowRight)));
    assert_eq!(way(runner.state()), [0, 1, 0]);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    let row = find(&dom.borrow(), runner.root(), "data-key", "pdf").expect("PDF row");
    assert_eq!(
        attr(&dom.borrow(), row, "aria-description"),
        Some("PDF unavailable")
    );
    assert!(
        runner
            .dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)))
            .is_empty()
    );
    assert!(
        runner
            .dispatch_click(row, PointerClick::at((1.0, 1.0)))
            .is_empty()
    );
    assert!(runner.state().open);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Home)));
    assert_eq!(
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter))),
        [CommandEvent::Activate(vec![0, 1, 0])]
    );
}

#[test]
fn compact_overflow_is_one_button_and_keeps_paths() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |state: &CommandMenuBarState| command_menu_bar(state, &items(), true),
        CommandMenuBarState::default(),
    );
    let button = find(&dom.borrow(), runner.root(), "data-key", "menu").expect("Menu button");
    assert!(find(&dom.borrow(), runner.root(), "data-key", "file").is_none());
    runner.dispatch_click(button, PointerClick::at((1.0, 1.0)));
    assert!(find(&dom.borrow(), runner.root(), "data-key", "file").is_some());
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)));
    assert_eq!(way(runner.state()), [0, 0]);
    assert_eq!(
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter))),
        [CommandEvent::Activate(vec![0, 0])]
    );
}

#[test]
fn entry_keys_and_escape() {
    let mut state = CommandMenuBarState::default();
    assert!(state.handle_entry_key(&KeyEvent::new(Key::Named(NamedKey::F10))));
    assert!(state.handle_entry_key(&KeyEvent::new(Key::Named(NamedKey::Alt))));
    assert!(!state.handle_entry_key(&KeyEvent::new(Key::Character("a".into()))));
    assert!(!state.handle_entry_key(&KeyEvent::with_mods(
        Key::Named(NamedKey::F10),
        crate::Modifiers {
            shift: true,
            ..Default::default()
        }
    )));
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom,
        |state: &CommandMenuBarState| command_menu_bar(state, &items(), false),
        state,
    );
    runner.set_focus(Some(runner.root()));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    assert_eq!(
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape))),
        [CommandEvent::Dismiss]
    );
    assert!(!runner.state().open);
}

#[test]
fn entry_request_rearms_after_focus_leaves_the_bar() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |state: &CommandMenuBarState| command_menu_bar(state, &items(), false),
        CommandMenuBarState::default(),
    );
    let file = find(&dom.borrow(), runner.root(), "data-key", "file").expect("File item");
    runner.update(|state| state.enter());
    assert_eq!(runner.focus(), Some(file));
    runner.set_focus(None);
    assert!(
        !runner.state().focus_active,
        "blur resets the retained edge"
    );
    runner.update(|state| state.enter());
    assert_eq!(runner.focus(), Some(file), "F10 can enter again");

    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    assert!(runner.state().open);
    runner.set_focus(None);
    assert!(!runner.state().open, "blur dismisses the open popup");
    assert!(!runner.state().focus_active);
    runner.update(|state| state.enter());
    assert_eq!(runner.focus(), Some(file));
}

#[test]
fn width_mode_change_normalizes_an_open_menu() {
    let items = items();
    let mut state = CommandMenuBarState::default();
    state.fit(&items, true);
    state.show(&items, 0, false);
    assert_eq!(way(&state), [0]);
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        move |state: &CommandMenuBarState| command_menu_bar(state, &items, false),
        state,
    );
    assert!(find(&dom.borrow(), runner.root(), "data-key", "open").is_none());
    runner.set_focus(Some(runner.root()));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    assert_eq!(way(runner.state()), [0, 0]);
    assert!(find(&dom.borrow(), runner.root(), "data-key", "open").is_some());
}

#[test]
fn disabled_top_items_do_not_take_home_end_tabstop() {
    let items = vec![
        CommandItem::new("File").disabled_because("Unavailable"),
        CommandItem::new("Edit").with_children([CommandItem::new("Undo")]),
        CommandItem::new("View").disabled(true),
    ];
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        move |state: &CommandMenuBarState| command_menu_bar(state, &items, false),
        CommandMenuBarState::default(),
    );
    let edit = find(&dom.borrow(), runner.root(), "data-key", "Edit").expect("Edit");
    assert_eq!(attr(&dom.borrow(), edit, "tabindex"), Some("0"));
    runner.set_focus(Some(runner.root()));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Home)));
    assert_eq!(runner.state().active, 1);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::End)));
    assert_eq!(runner.state().active, 1);
    assert_eq!(runner.focus(), Some(edit));
}

#[test]
fn a_press_anywhere_in_the_bar_keeps_the_open_menu() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |state: &CommandMenuBarState| command_menu_bar(state, &items(), false),
        CommandMenuBarState::default(),
    );
    let root = runner.root();
    let part = |key: &str| find(&dom.borrow(), root, "data-key", key).expect("part of the bar");
    let click = || PointerClick::at((1.0, 1.0));
    runner.dispatch_click(part("file"), click());
    runner.dispatch_click(part("export"), click());
    assert_eq!(way(runner.state()), [0, 1, 0]);

    // The focus is in the menu of "Export", and goes to the title while the button is held.
    for held in ["open", "export", "file", "edit"] {
        runner.note_press(part(held));
        assert_eq!(way(runner.state()), [0, 1, 0], "a press on {held}");
    }
    assert_eq!(
        runner.dispatch_click(part("open"), click()),
        [CommandEvent::Activate(vec![0, 0])]
    );
    assert!(!runner.state().open);

    runner.dispatch_click(part("file"), click());
    runner.dispatch_click(part("edit"), click());
    assert_eq!(way(runner.state()), [1, 0], "another title opens its own");
    runner.dispatch_click(part("edit"), click());
    assert!(!runner.state().open, "and the same one closes it");
    assert_eq!(runner.focus(), Some(part("edit")));
}

type Bar = GenetAppRunner<
    CommandMenuBarState,
    Box<dyn Fn(&CommandMenuBarState) -> BarView>,
    BarView,
    CommandEvent,
>;

fn bar(items: Vec<CommandItem>, compact: bool) -> (DomHandle, Bar) {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let logic = move |state: &CommandMenuBarState| -> BarView {
        Box::new(command_menu_bar(state, &items, compact))
    };
    let runner = GenetAppRunner::new(
        dom.clone(),
        Box::new(logic) as Box<dyn Fn(&_) -> _>,
        CommandMenuBarState::default(),
    );
    (dom, runner)
}

fn press(runner: &mut Bar, keys: &str) -> Vec<CommandEvent> {
    let mut commands = Vec::new();
    for name in keys.split(' ') {
        commands.extend(runner.dispatch_key(KeyEvent::new(match name {
            "Down" => Key::Named(NamedKey::ArrowDown),
            "Up" => Key::Named(NamedKey::ArrowUp),
            "Left" => Key::Named(NamedKey::ArrowLeft),
            "Right" => Key::Named(NamedKey::ArrowRight),
            "Enter" => Key::Named(NamedKey::Enter),
            "Space" => Key::Named(NamedKey::Space),
            "Escape" => Key::Named(NamedKey::Escape),
            letter => Key::Character(letter.into()),
        })));
    }
    commands
}

/// With a title that has no menu of its own.
fn four_titles() -> Vec<CommandItem> {
    let mut titles = items();
    titles.push(CommandItem::new("Help"));
    titles.push(CommandItem::new("View").with_children([
        CommandItem::check("Outline", true),
        CommandItem::separator(),
        CommandItem::choice("Page", true),
        CommandItem::choice("Scroll", false),
    ]));
    titles
}

#[test]
fn right_and_left_lead_from_any_menu_to_the_one_beside() {
    let (dom, mut runner) = bar(four_titles(), false);
    let root = runner.root();
    runner.update(|state| state.enter());
    press(&mut runner, "Down Down Right Right");
    assert_eq!(way(runner.state()), [1, 0], "out of a menu in a menu");
    press(&mut runner, "Left Left");
    assert_eq!(way(runner.state()), [3, 0], "round to the last");
    press(&mut runner, "Left");
    let help = find(&dom.borrow(), root, "data-key", "Help");
    assert!(!runner.state().open, "there is no menu here");
    assert_eq!((runner.state().active, runner.focus()), (2, help));
    assert_eq!(press(&mut runner, "Down"), []);
    assert_eq!(
        press(&mut runner, "Enter"),
        [CommandEvent::Activate(vec![2])]
    );
    press(&mut runner, "Right Up");
    assert_eq!(way(runner.state()), [3, 3], "Up opens at the end");
}

#[test]
fn letters_find_a_title_and_then_an_item() {
    let (_, mut runner) = bar(four_titles(), false);
    runner.update(|state| state.enter());
    press(&mut runner, "v");
    assert_eq!((runner.state().active, runner.state().open), (3, false));
    press(&mut runner, "Down s");
    assert_eq!(way(runner.state()), [3, 3]);
}

#[test]
fn what_can_be_switched_says_so_and_leaves_the_menu_open() {
    let (dom, mut runner) = bar(four_titles(), false);
    let root = runner.root();
    runner.update(|state| state.enter());
    press(&mut runner, "v Down");
    let read = |key: &str, name: &str| {
        let dom = dom.borrow();
        let row = find(&dom, root, "data-key", key).expect("an item");
        attr(&dom, row, name).map(str::to_owned)
    };
    for (key, role, on) in [
        ("Outline", "menuitemcheckbox", "true"),
        ("Page", "menuitemradio", "true"),
        ("Scroll", "menuitemradio", "false"),
    ] {
        assert_eq!(read(key, "role").as_deref(), Some(role));
        assert_eq!(read(key, "aria-checked").as_deref(), Some(on));
    }
    {
        let dom = dom.borrow();
        assert!(find(&dom, root, "role", "separator").is_some());
        let choices = find(&dom, root, "role", "group").expect("the choices");
        assert_eq!(dom.dom_children(choices).count(), 2);
    }
    assert_eq!(
        press(&mut runner, "Space"),
        [CommandEvent::Toggle(vec![3, 0])]
    );
    assert!(runner.state().open);
    assert_eq!(
        press(&mut runner, "s Enter"),
        [CommandEvent::Activate(vec![3, 3])]
    );
    assert!(!runner.state().open);
}

#[test]
fn the_pointer_leads_from_title_to_title_while_a_menu_is_open() {
    let (dom, mut runner) = bar(four_titles(), false);
    let root = runner.root();
    let part = |key: &str| find(&dom.borrow(), root, "data-key", key).expect("part of the bar");
    let enter = || HoverEvent::new(HoverPhase::Enter, (1.0, 1.0), (40.0, 20.0));
    runner.dispatch_hover(part("edit"), enter());
    assert!(!runner.state().open);
    runner.dispatch_click(part("file"), PointerClick::at((1.0, 1.0)));
    runner.dispatch_hover(part("edit"), enter());
    assert_eq!(way(runner.state()), [1, 0]);
    let menu = find(&dom.borrow(), root, "role", "menu");
    assert_eq!(runner.focus(), menu);

    // Resting on an item opens its menu.
    runner.dispatch_hover(part("file"), enter());
    runner.take_wakes();
    runner.dispatch_hover(part("export"), enter());
    assert_eq!(way(runner.state()), [0, 1]);
    assert!(find(&dom.borrow(), root, "data-key", "plain").is_none());
    let wakes = runner.take_wakes();
    assert_eq!(wakes.len(), 1);
    runner.dispatch_wake(wakes[0].id);
    runner.dispatch_hover(part("plain"), enter());
    assert_eq!(way(runner.state()), [0, 1, 0]);
}

#[test]
fn less_room_does_not_bring_the_focus_to_the_bar() {
    for compact in [false, true] {
        let (_, runner) = bar(items(), compact);
        assert_eq!(runner.focus(), None);
    }
}
