use std::time::Duration;

use super::rows::key_shortcuts;
use super::*;
use crate::{Key, Modifiers};

fn items() -> Vec<CommandItem> {
    vec![
        CommandItem::new("Open"),
        CommandItem::separator(),
        CommandItem::new("Export").with_children([
            CommandItem::new("Plain text"),
            CommandItem::new("PDF").disabled(true),
            CommandItem::new("Pictures")
                .with_children([CommandItem::new("PNG"), CommandItem::new("JPEG")]),
        ]),
        CommandItem::check("Wrap lines", true),
        CommandItem::choice("Small", true),
        CommandItem::choice("Large", false),
        CommandItem::new("Print").disabled(true),
    ]
}

fn key(name: &str) -> KeyEvent {
    KeyEvent::new(match name {
        "Down" => Key::Named(NamedKey::ArrowDown),
        "Up" => Key::Named(NamedKey::ArrowUp),
        "Left" => Key::Named(NamedKey::ArrowLeft),
        "Right" => Key::Named(NamedKey::ArrowRight),
        "Home" => Key::Named(NamedKey::Home),
        "End" => Key::Named(NamedKey::End),
        "Enter" => Key::Named(NamedKey::Enter),
        "Space" => Key::Named(NamedKey::Space),
        "Escape" => Key::Named(NamedKey::Escape),
        "Tab" => Key::Named(NamedKey::Tab),
        letter => Key::Character(letter.into()),
    })
}

#[test]
fn each_key_does_what_the_menu_pattern_says() {
    use MenuKey::*;
    let next = Past { on: true };
    let previous = Past { on: false };
    let runs = Chosen { stays: false };
    let switches = Chosen { stays: true };
    let cases: &[(&str, &[usize], MenuKey)] = &[
        ("Down", &[2], Moved),
        ("Up", &[6], Moved),
        ("End", &[6], Moved),
        ("End Down", &[0], Moved),
        ("End Home", &[0], Moved),
        ("Enter", &[0], runs),
        ("Space", &[0], runs),
        ("Right", &[0], next),
        ("Left", &[0], previous),
        ("Escape", &[0], Close),
        ("Tab", &[0], Leave),
        // Menus open from menus.
        ("Down Right", &[2, 0], Moved),
        ("Down Enter", &[2, 0], Moved),
        ("Down Space", &[2, 0], Moved),
        ("Down Right Right", &[2, 0], next),
        ("Down Right Enter", &[2, 0], runs),
        ("Down Right End Right", &[2, 2, 0], Moved),
        ("Down Right End Right Down Enter", &[2, 2, 1], runs),
        ("Down Right End Right Right", &[2, 2, 0], next),
        ("Down Right End Right Left", &[2, 2], Moved),
        ("Down Right End Right Escape", &[2, 2], Moved),
        ("Down Right End Right Left Left", &[2], Moved),
        ("Down Right End Right Left Left Left", &[2], previous),
        ("Down Right End Right Escape Escape Escape", &[2], Close),
        // An item that is out of use can be read and does nothing.
        ("Down Right Down Enter", &[2, 1], Moved),
        ("Down Right Down Right", &[2, 1], next),
        ("End Enter", &[6], Moved),
        // Something that can be switched leaves the menu open for Space.
        ("Down Down Space", &[3], switches),
        ("Down Down Enter", &[3], runs),
        ("Down Down Down Down Space", &[5], switches),
        // First letters.
        ("p", &[6], Moved),
        ("l", &[5], Moved),
        ("e Right p", &[2, 1], Moved),
        ("e Right p i", &[2, 2], Moved),
        ("x", &[0], Moved),
    ];
    let items = items();
    for (keys, at, last) in cases {
        let mut place = MenuPlace::opened(&items, false);
        // Typed quickly, so that letters add up to a word.
        let answers: Vec<_> = keys
            .split(' ')
            .zip(1..)
            .map(|(name, n)| {
                let event = key(name).with_time(Duration::from_millis(100 * n));
                place.answer(&items, &event)
            })
            .collect();
        assert_eq!(
            (place.at.as_slice(), answers.last()),
            (*at, Some(last)),
            "{keys}"
        );
    }
}

#[test]
fn a_shortcut_is_none_of_the_menus_keys() {
    let items = items();
    let mut place = MenuPlace::opened(&items, false);
    for name in ["Down", "Enter", "Escape", "p"] {
        let mut event = key(name);
        event.mods = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        assert_eq!(place.answer(&items, &event), MenuKey::Other, "{name}");
    }
    assert_eq!(place.at, [0]);
}

#[test]
fn a_menu_opens_at_its_first_item_or_its_last() {
    let items = items();
    let framed = [
        &[CommandItem::separator()],
        &items[..],
        &[CommandItem::separator()],
    ]
    .concat();
    assert_eq!(MenuPlace::opened(&framed, false).at, [1]);
    assert_eq!(MenuPlace::opened(&framed, true).at, [7]);
    assert!(
        MenuPlace::opened(&[CommandItem::separator()], false)
            .at
            .is_empty()
    );
}

#[test]
fn an_empty_menu_can_be_closed() {
    let mut place = MenuPlace::default();
    assert_eq!(place.answer(&[], &key("Down")), MenuKey::Other);
    assert_eq!(place.answer(&[], &key("Escape")), MenuKey::Close);
}

#[test]
fn the_pointer_moves_the_highlight() {
    let items = items();
    let mut place = MenuPlace::opened(&items, false);
    assert!(place.point_at(&[3]));
    assert_eq!(place.at, [3]);
    assert!(!place.point_at(&[3]), "nothing changes");

    // Resting on an item opens its menu, and the highlight stays with the item.
    place.point_at(&[2]);
    assert!(!place.shows(&[2]));
    place.rest_on(&[2], true);
    assert!(place.shows(&[2]));
    assert_eq!(place.at, [2]);

    // On the way there the pointer crosses others, and they do not close it.
    assert!(!place.point_at(&[3]));
    assert!(place.shows(&[2]));
    assert!(place.point_at(&[2, 1]));
    assert_eq!(place.at, [2, 1]);

    // Back on the item its menu stays open. Resting beside it closes that.
    assert!(place.point_at(&[2]));
    assert!(place.shows(&[2]));
    assert!(!place.point_at(&[0]));
    place.rest_on(&[0], false);
    assert!(!place.shows(&[2]));
    assert_eq!(place.at, [0]);
}

#[test]
fn a_menu_that_the_pointer_opened_answers_keys_too() {
    let items = items();
    let resting = || {
        let mut place = MenuPlace::at(vec![2]);
        place.rest_on(&[2], true);
        assert!(place.shows(&[2]));
        place
    };
    for (name, at, open) in [
        ("Right", &[2, 0][..], true),
        ("Escape", &[2], false),
        ("Down", &[3], false),
        ("Up", &[0], false),
    ] {
        let mut place = resting();
        assert_eq!(place.answer(&items, &key(name)), MenuKey::Moved, "{name}");
        assert_eq!(
            (place.at.as_slice(), place.shows(&[2])),
            (at, open),
            "{name}"
        );
    }
}

#[test]
fn the_highlight_keeps_to_the_items_there_are() {
    let mut items = items();
    let mut place = MenuPlace::at(vec![2, 2, 1]);
    place.fit(&items);
    assert_eq!(place.at, [2, 2, 1]);
    items[2].children[2].children.pop();
    place.fit(&items);
    assert_eq!(place.at, [2, 2, 0], "the last one there is");
    items[2].children[2].disabled = true;
    place.fit(&items);
    assert_eq!(place.at, [2, 2], "one that is out of use opens nothing");
    items.truncate(2);
    place.fit(&items);
    assert_eq!(place.at, [0], "a line is no item");
    place.fit(&[]);
    assert!(place.at.is_empty());
}

#[test]
fn shortcuts_are_said_in_the_standards_names() {
    for (shown, said) in [
        ("Ctrl+O", Some("Control+O")),
        ("Ctrl+Shift+R", Some("Control+Shift+R")),
        ("⌘S", Some("Meta+S")),
        ("⌃⌥⇧⌘K", Some("Control+Alt+Shift+Meta+K")),
        ("Ctrl++", Some("Control+Plus")),
        ("+", Some("Plus")),
        ("Alt + Left", Some("Alt+ArrowLeft")),
        ("F5", Some("F5")),
        ("Esc", Some("Escape")),
        ("Ctrl+K Ctrl+S", None),
        ("", None),
    ] {
        assert_eq!(key_shortcuts(shown).as_deref(), said, "{shown}");
    }
}
