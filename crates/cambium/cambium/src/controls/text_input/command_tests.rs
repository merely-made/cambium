use crate::{CompositionEvent, Key, KeyEvent, Modifiers, NamedKey};

use super::*;

#[test]
fn a_recording_field_logs_every_command_and_leaves_undo_to_the_recorder() {
    let mut input = TextInput::new("");
    input.record_commands(true);
    input.apply(TextCommand::Insert("a".into()));
    input.apply(TextCommand::Insert("b".into()));
    assert!(!input.apply(TextCommand::Undo));
    assert_eq!(input.text(), "ab", "undo is the recorder's to run");
    assert!(input.has_commands());
    assert_eq!(
        input.take_commands(),
        vec![
            TextCommand::Insert("a".into()),
            TextCommand::Insert("b".into()),
            TextCommand::Undo,
        ]
    );
    assert!(!input.has_commands());
    input.record_commands(false);
    input.apply(TextCommand::Insert("c".into()));
    assert!(input.take_commands().is_empty());
    assert!(input.apply(TextCommand::Undo));
}

#[test]
fn primary_shortcuts_do_not_insert_literal_characters() {
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    let event = KeyEvent::with_mods(Key::Character("v".to_owned()), ctrl);
    assert_eq!(
        text_command_from_key(&event, TextFieldMode::SingleLine),
        None
    );
}

#[test]
fn composition_round_trips_through_the_focused_event_shape() {
    let mut input = TextInput::new("ab");
    input.set_caret_byte(1, false);
    input.apply_key(
        &KeyEvent::new(Key::Composition(CompositionEvent::Preedit {
            text: "漢".to_owned(),
            selection: Some((3, 3)),
        })),
        TextFieldMode::SingleLine,
    );
    assert_eq!(input.render_text(), "a漢b");
    assert_eq!(input.caret_byte_in_render(), 4);

    input.apply_key(
        &KeyEvent::new(Key::Composition(CompositionEvent::Commit("漢".to_owned()))),
        TextFieldMode::SingleLine,
    );
    assert_eq!(input.text(), "a漢b");
    assert!(input.composition().is_none());
    assert!(input.apply(TextCommand::Undo));
    assert_eq!(input.text(), "ab");
}

#[test]
fn a_selection_without_a_composition_renders_every_byte_split_at_the_caret() {
    let mut input = TextInput::new("abcd");
    input.set_caret_byte(1, false);
    input.set_caret_byte(3, true);
    assert_eq!(
        input.render_parts(),
        ("abc".to_owned(), String::new(), "d".to_owned())
    );
    assert_eq!(input.caret_byte_in_render(), 3);
}

#[test]
fn composition_replaces_the_active_selection_in_render_and_commit() {
    let mut input = TextInput::new("abcd");
    input.set_caret_byte(1, false);
    input.set_caret_byte(3, true);
    input.apply(TextCommand::SetComposition {
        text: "漢".to_owned(),
        selection: Some((0, 0)),
    });
    assert_eq!(
        input.render_parts(),
        ("a".to_owned(), "漢".to_owned(), "d".to_owned())
    );
    assert_eq!(input.render_text(), "a漢d");
    assert_eq!(input.caret_byte_in_render(), 1);

    input.apply(TextCommand::CommitComposition("漢".to_owned()));
    assert_eq!(input.text(), "a漢d");
    assert!(input.apply(TextCommand::Undo));
    assert_eq!(input.text(), "abcd");
    assert_eq!(input.selected_text(), "bc");
}

#[test]
fn transient_composition_clears_without_creating_an_undo_step() {
    let mut input = TextInput::new("base");
    input.apply(TextCommand::SetComposition {
        text: "候補".to_owned(),
        selection: None,
    });

    assert!(input.apply(TextCommand::CommitComposition(String::new())));
    assert!(input.composition().is_none());
    assert!(!input.can_undo());

    input.apply(TextCommand::Insert("!".to_owned()));
    input.apply(TextCommand::SetComposition {
        text: "x".to_owned(),
        selection: None,
    });
    assert!(input.apply(TextCommand::Undo));
    assert_eq!(input.text(), "base");
    assert!(input.composition().is_none());
}

#[test]
fn default_field_history_coalesces_typing_and_separates_deletes() {
    let mut input = TextInput::default();
    input.apply(TextCommand::Insert("h".to_owned()));
    input.apply(TextCommand::Insert("i".to_owned()));
    input.apply(TextCommand::Backspace);
    assert_eq!(input.text(), "h");
    assert!(input.apply(TextCommand::Undo));
    assert_eq!(input.text(), "hi");
    assert!(input.apply(TextCommand::Undo));
    assert_eq!(input.text(), "");
}

#[test]
fn grapheme_motion_and_deletion_never_split_combining_or_zwj_sequences() {
    let family = "👨‍👩‍👧‍👦";
    let mut input = TextInput::new(format!("e\u{301}{family}x"));
    assert_eq!(input.caret(), 3, "three user-perceived characters");

    input.apply(TextCommand::Move {
        movement: CaretMove::GraphemeLeft,
        extend: false,
    });
    assert_eq!(input.caret(), 2, "left crosses the x grapheme");
    input.apply(TextCommand::Backspace);
    assert_eq!(input.text(), "e\u{301}x", "the whole ZWJ family is deleted");
    input.apply(TextCommand::Backspace);
    assert_eq!(
        input.text(),
        "x",
        "base plus combining mark is one deletion"
    );
}

#[test]
fn a_range_replacement_is_one_undo_step_that_restores_the_prior_selection() {
    use crate::{CaretAffinity, CaretPosition};
    let at = |byte| CaretPosition {
        byte,
        affinity: CaretAffinity::Downstream,
    };
    let original = "say \"hi\" 日本";
    let mut input = TextInput::new(original);
    let caret = CaretSelection {
        anchor: at(1),
        focus: at(1),
    };
    input.apply(TextCommand::SetSelection(caret));
    let after = CaretSelection {
        anchor: at(0),
        focus: at(0),
    };
    assert!(!input.replace_range(5..4, "x", after));
    assert!(!input.replace_range(13..14, "x", after));
    assert!(input.replace_range(4..8, "\u{201c}hi\u{201d}", after));
    assert_eq!(input.text(), "say \u{201c}hi\u{201d} 日本");
    assert_eq!(input.caret_selection(), after);
    input.apply(TextCommand::Insert("x".to_owned()));
    assert!(input.apply(TextCommand::Undo));
    assert_eq!(input.text(), "say \u{201c}hi\u{201d} 日本");
    assert!(input.apply(TextCommand::Undo));
    assert_eq!(input.text(), original);
    assert_eq!(input.caret_selection(), caret);
    assert!(input.apply(TextCommand::Redo));
    assert_eq!(input.text(), "say \u{201c}hi\u{201d} 日本");
}

#[test]
fn undo_restores_buffer_byte_exactly_for_edit_sequences() {
    fn command(index: usize) -> TextCommand {
        match index {
            0 => TextCommand::Insert("a".to_owned()),
            1 => TextCommand::Insert("é".to_owned()),
            2 => TextCommand::Insert("👩‍🚀".to_owned()),
            3 => TextCommand::Backspace,
            4 => TextCommand::Delete,
            5 => TextCommand::Move {
                movement: CaretMove::GraphemeLeft,
                extend: false,
            },
            _ => TextCommand::Move {
                movement: CaretMove::GraphemeRight,
                extend: true,
            },
        }
    }

    let original = "A👨‍👩‍👧‍👦e\u{301}Z";
    for a in 0..7 {
        for b in 0..7 {
            for c in 0..7 {
                for d in 0..7 {
                    let mut input = TextInput::new(original);
                    for op in [a, b, c, d] {
                        input.apply(command(op));
                    }
                    while input.can_undo() {
                        assert!(input.apply(TextCommand::Undo));
                    }
                    assert_eq!(
                        input.text().as_bytes(),
                        original.as_bytes(),
                        "sequence [{a}, {b}, {c}, {d}]"
                    );
                }
            }
        }
    }
}

#[test]
fn keys_move_the_caret_by_page_and_as_on_macos() {
    use NamedKey::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, PageDown, PageUp};
    let meta = Modifiers {
        meta: true,
        ..Modifiers::default()
    };
    let none = Modifiers::default();
    let moves = |key, mods, mode| match text_command_from_key(
        &KeyEvent::with_mods(Key::Named(key), mods),
        mode,
    ) {
        Some(TextCommand::Move {
            movement,
            extend: false,
        }) => Some(movement),
        other => {
            assert_eq!(other, None);
            None
        },
    };
    let keys = [
        (PageUp, none, Some(CaretMove::PageUp), None),
        (PageDown, none, Some(CaretMove::PageDown), None),
        (ArrowUp, meta, Some(CaretMove::BufferHome), None),
        (ArrowDown, meta, Some(CaretMove::BufferEnd), None),
        (
            ArrowLeft,
            meta,
            Some(CaretMove::LineHome),
            Some(CaretMove::BufferHome),
        ),
        (
            ArrowRight,
            meta,
            Some(CaretMove::LineEnd),
            Some(CaretMove::BufferEnd),
        ),
    ];
    for (key, mods, in_lines, in_a_line) in keys {
        assert_eq!(moves(key, mods, TextFieldMode::Multiline), in_lines);
        assert_eq!(moves(key, mods, TextFieldMode::SingleLine), in_a_line);
    }

    let mut input = TextInput::new("0\n1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11");
    input.set_caret_byte(0, false);
    let mut page = |key| {
        input.apply_key(&KeyEvent::new(Key::Named(key)), TextFieldMode::Multiline);
        input.caret_selection().focus.byte
    };
    assert_eq!([page(PageDown), page(PageDown), page(PageUp)], [20, 25, 2]);
}

#[test]
fn a_composition_given_up_takes_nothing_away() {
    let mut input = TextInput::new("abc");
    input.select_all();
    for event in [
        CompositionEvent::Preedit {
            text: "漢".to_owned(),
            selection: None,
        },
        CompositionEvent::Commit(String::new()),
    ] {
        input.apply_key(
            &KeyEvent::new(Key::Composition(event)),
            TextFieldMode::SingleLine,
        );
    }
    assert_eq!((input.text(), input.selected_text()), ("abc", "abc"));
    assert_eq!(input.composition(), None);
}
