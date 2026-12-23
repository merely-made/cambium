use super::*;
use crate::{CaretAffinity, CaretMove, CaretPosition, CaretSelection, ClipboardCommand};
use crate::{TextFieldMode, wrap_selection};
use backstep::{Clipboard, ClipboardError};

const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";

struct Memory(Option<String>);

impl Clipboard for Memory {
    fn read_text(&mut self) -> Result<String, ClipboardError> {
        self.0.clone().ok_or(ClipboardError::Empty)
    }
    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.0 = Some(text.to_owned());
        Ok(())
    }
}

fn marks(count: usize) -> String {
    MASK.to_string().repeat(count)
}

fn at(byte: usize) -> CaretPosition {
    CaretPosition {
        byte,
        affinity: CaretAffinity::Downstream,
    }
}

fn select(anchor: usize, focus: usize) -> TextCommand {
    TextCommand::SetSelection(CaretSelection {
        anchor: at(anchor),
        focus: at(focus),
    })
}

fn moved(movement: CaretMove) -> TextCommand {
    TextCommand::Move {
        movement,
        extend: false,
    }
}

fn secret(text: &str) -> TextInput {
    let mut input = TextInput::new(text);
    input.set_secret(true);
    input
}

#[test]
fn a_secret_field_shows_a_mark_for_each_character_and_counts_in_marks() {
    let text = format!("e\u{301}{FAMILY}x");
    let mut input = secret(&text);
    assert_eq!(input.shown_text(), marks(3));
    assert_eq!(input.caret_position().byte, 9);
    input.apply(select(3, 6));
    assert_eq!(input.selection(), (1, 2));
    assert_eq!(input.selection_bytes(), (3, 6));
    assert_eq!(input.render_parts(), (marks(2), String::new(), marks(1)));
    assert_eq!(input.display(), format!("{}|{MASK}", marks(2)));
    input.apply(TextCommand::Insert("yz".into()));
    assert_eq!(input.text(), "e\u{301}yzx");
    assert_eq!(input.caret_position().byte, 9);
    // Between two marks, or past the last.
    input.apply(select(4, 99));
    assert_eq!(input.selection_bytes(), (3, 12));

    input.set_secret(false);
    assert_eq!(input.shown_text(), "e\u{301}yzx");
    assert_eq!(input.selection_bytes(), (3, 6));
}

#[test]
fn a_composition_in_a_secret_field_is_masked_too() {
    let mut input = secret("ab");
    input.apply(select(3, 3));
    input.apply(TextCommand::SetComposition {
        text: "\u{6f22}\u{5b57}z".into(),
        selection: Some((3, 6)),
    });
    assert_eq!(input.render_parts(), (marks(1), marks(3), marks(1)));
    assert_eq!(input.render_text(), marks(5));
    let shown = input.shown_composition().unwrap().into_owned();
    assert_eq!(shown.selection, Some((3, 6)));
    assert_eq!(input.caret_byte_in_render(), 9);
}

#[test]
fn debug_output_never_holds_a_secret() {
    let mut input = secret("");
    input.record_commands(true);
    for letter in ["k", "i", "w", "i"] {
        input.apply(TextCommand::Insert(letter.into()));
    }
    input.record_commands(false);
    input.apply(TextCommand::ReplaceAll("kiwi".into()));
    input.set_ghost("kiwi");
    input.apply(TextCommand::SetComposition {
        text: "kiwi".into(),
        selection: None,
    });
    assert!(input.can_undo());
    let said = format!("{input:?} {:?}", input.snapshot());
    assert!(!said.contains("kiwi"), "{said}");
    assert!(format!("{:?}", TextInput::new("kiwi")).contains("kiwi"));
}

#[test]
fn a_secret_is_pasted_into_but_not_copied_out_of() {
    let mut clipboard = Memory(Some("pear\n".into()));
    let mut input = secret("");
    let mode = TextFieldMode::SingleLine;
    assert_eq!(
        input.apply_clipboard(ClipboardCommand::Paste, mode, &mut clipboard),
        Ok(true)
    );
    assert_eq!(input.text(), "pear");
    input.apply(TextCommand::SelectAll);
    for command in [ClipboardCommand::Copy, ClipboardCommand::Cut] {
        assert_eq!(
            input.apply_clipboard(command, mode, &mut clipboard),
            Ok(false)
        );
    }
    assert_eq!(input.selected_text(), "");
    assert!(!wrap_selection(&mut input, '('));
    assert_eq!(input.text(), "pear");
    assert_eq!(clipboard.0.as_deref(), Some("pear\n"));
}

#[test]
fn words_in_a_secret_are_not_told_apart() {
    let mut input = secret("two words here");
    input.apply(moved(CaretMove::WordLeft));
    assert_eq!(input.caret(), 0);
    input.apply(moved(CaretMove::WordRight));
    assert_eq!(input.caret(), 14);
    input.apply(TextCommand::DeleteWordLeft);
    assert_eq!(input.text(), "");
}

#[test]
fn an_app_replaces_part_of_a_secret_by_what_it_shows() {
    let mut input = secret("e\u{301}bc");
    assert!(input.replace_range(3..6, "yy", CaretSelection::default()));
    assert_eq!(input.text(), "e\u{301}yyc");
}

#[test]
fn a_read_only_field_moves_selects_and_copies_but_takes_no_edit() {
    let mut input = TextInput::new("one two");
    input.apply(TextCommand::Insert("!".into()));
    input.set_ghost("more");
    input.set_read_only(true);
    let mut clipboard = Memory(Some("x".into()));
    let edits = [
        TextCommand::Insert("x".into()),
        TextCommand::ReplaceAll("x".into()),
        TextCommand::Backspace,
        TextCommand::Delete,
        TextCommand::DeleteWordLeft,
        TextCommand::DeleteWordRight,
        TextCommand::SetComposition {
            text: "x".into(),
            selection: None,
        },
        TextCommand::CommitComposition("x".into()),
        TextCommand::AcceptGhost,
        TextCommand::Undo,
        TextCommand::Redo,
    ];
    input.record_commands(true);
    for edit in edits {
        assert!(!input.apply(edit.clone()), "{edit:?}");
    }
    assert!(!input.has_commands(), "a refused edit is not logged");
    input.record_commands(false);
    let mode = TextFieldMode::SingleLine;
    input.apply(TextCommand::SelectAll);
    for command in [ClipboardCommand::Cut, ClipboardCommand::Paste] {
        assert_eq!(
            input.apply_clipboard(command, mode, &mut clipboard),
            Ok(false)
        );
    }
    assert_eq!(clipboard.0.as_deref(), Some("x"));
    assert!(!wrap_selection(&mut input, '('));
    assert_eq!(input.text(), "one two!");

    assert_eq!(
        input.apply_clipboard(ClipboardCommand::Copy, mode, &mut clipboard),
        Ok(false)
    );
    assert_eq!(clipboard.0.as_deref(), Some("one two!"));
    assert!(input.apply(moved(CaretMove::WordLeft)));
    assert!(input.replace_range(0..3, "ONE", CaretSelection::default()));
    assert_eq!(input.text(), "ONE two!");
}

#[test]
fn line_breaks_from_outside_fit_the_field() {
    let text = "a\r\nb\rc\nd\n";
    assert_eq!(TextFieldMode::SingleLine.fit(text), "a b c d");
    assert_eq!(TextFieldMode::Multiline.fit(text), "a\nb\nc\nd\n");
    let mut input = TextInput::default();
    let mut clipboard = Memory(Some(text.into()));
    let mode = TextFieldMode::Multiline;
    assert_eq!(
        input.apply_clipboard(ClipboardCommand::Paste, mode, &mut clipboard),
        Ok(true)
    );
    assert_eq!(input.text(), "a\nb\nc\nd\n");
}

#[test]
fn every_move_leaves_the_caret_on_the_side_it_came_to() {
    for movement in [
        CaretMove::WordLeft,
        CaretMove::WordRight,
        CaretMove::LineUp,
        CaretMove::LineDown,
        CaretMove::LineHome,
        CaretMove::LineEnd,
    ] {
        let mut input = TextInput::new("one two\r\nthree four");
        let upstream = CaretPosition {
            byte: 12,
            affinity: CaretAffinity::Upstream,
        };
        input.set_caret_position(upstream, false);
        input.apply(moved(movement));
        let selection = input.caret_selection();
        assert_eq!(selection.anchor, selection.focus, "{movement:?}");
        assert_eq!(
            selection.focus.affinity,
            CaretAffinity::Downstream,
            "{movement:?}"
        );
    }
}

#[test]
fn a_two_letter_line_break_ends_a_line_as_one() {
    let mut input = TextInput::new("one\r\ntwo");
    input.apply(moved(CaretMove::LineHome));
    assert_eq!(input.caret_position().byte, 5);
    input.apply(moved(CaretMove::LineUp));
    assert_eq!(input.caret_position().byte, 0);
    input.apply(moved(CaretMove::LineEnd));
    assert_eq!(input.caret_position().byte, 3);
}
