use super::super::focused_text::tests::{TestHost, app, clipboard, focused, open, press_at};
use super::*;
use cambium::{Clipboard as _, MemoryClipboard};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Default)]
struct Window(Rc<RefCell<Vec<Option<TextPurpose>>>>);

impl crate::HostWindow for Window {
    fn request_redraw(&self) {}
    fn inner_size(&self) -> (u32, u32) {
        (300, 300)
    }
    fn scale_factor(&self) -> f64 {
        1.0
    }
    fn set_text_input(&self, purpose: Option<TextPurpose>) {
        let mut said = self.0.borrow_mut();
        if said.last() != Some(&purpose) {
            said.push(purpose);
        }
    }
    fn set_ime_cursor_area(&self, _: f64, _: f64, _: f64, _: f64) {}
}

fn in_a_window(mut host: TestHost) -> (TestHost, Window) {
    let window = Window::default();
    host.s.window = Some(Box::new(window.clone()));
    (host, window)
}

fn compose(host: &mut TestHost, text: &str) {
    host.ime(CompositionEvent::Preedit {
        text: text.into(),
        selection: None,
    });
}

#[test]
fn a_composition_stays_in_the_field_where_it_was_begun() {
    let (mut host, window) = in_a_window(focused("ab", 1));
    compose(&mut host, "か");
    assert_eq!(host.focused_field().unwrap().text, "ab");
    window.0.borrow_mut().clear();

    press_at(&mut host, 15.0, 105.0, 1);
    assert_eq!(app(&host).notes.text(), "aかb");
    assert_eq!(app(&host).query.text(), "aa bb cc");
    assert_eq!(app(&host).notes.composition(), None);
    let plain = Some(TextPurpose::Plain);
    assert_eq!(
        *window.0.borrow(),
        [None, plain, None, plain],
        "the platform forgets it, and starts anew in the next field"
    );

    // What the platform says of its end reaches the next field, and changes nothing there.
    let all = CaretSelection {
        anchor: CaretPosition::default(),
        focus: CaretPosition {
            byte: 8,
            ..Default::default()
        },
    };
    let runner = host.s.runner.as_mut().unwrap();
    runner.update(|app| {
        app.query.apply(TextCommand::SetSelection(all));
    });
    compose(&mut host, "");
    host.ime(CompositionEvent::Commit(String::new()));
    host.ime(CompositionEvent::Disabled);
    assert_eq!(app(&host).query.text(), "aa bb cc");
    assert_eq!(app(&host).query.selected_text(), "aa bb cc");

    compose(&mut host, "き");
    host.s.runner.as_mut().unwrap().set_focus(None);
    host.after_dispatch();
    assert_eq!(app(&host).query.text(), "き");
    assert_eq!(app(&host).notes.text(), "aかb");
}

#[test]
fn a_press_in_the_same_field_ends_a_composition() {
    let mut host = focused("ab", 1);
    compose(&mut host, "かき");
    host.relayout(300.0, 300.0);
    press_at(&mut host, 15.0, 15.0, 1);
    assert_eq!(app(&host).notes.text(), "aかきb");
    assert_eq!(app(&host).notes.caret_selection().focus.byte, 0);
    assert_eq!(app(&host).notes.preedit(), "");
    let undo = KeyPress::character("z").with_modifiers(crate::Modifiers {
        ctrl: true,
        ..crate::Modifiers::NONE
    });
    host.key(&undo);
    assert_eq!(app(&host).notes.text(), "ab", "one step back");
}

#[test]
fn the_window_is_told_what_a_field_is_for() {
    let (mut host, window) = in_a_window(open("ab"));
    let told = |host: &mut TestHost| {
        host.after_dispatch();
        std::mem::take(&mut *window.0.borrow_mut())
    };
    assert_eq!(told(&mut host), [None]);
    press_at(&mut host, 15.0, 15.0, 1);
    assert_eq!(told(&mut host), [Some(TextPurpose::Plain)]);
    press_at(&mut host, 15.0, 205.0, 1);
    assert_eq!(told(&mut host), [None, Some(TextPurpose::Password)]);

    press_at(&mut host, 15.0, 15.0, 1);
    told(&mut host);
    let runner = host.s.runner.as_mut().unwrap();
    runner.update(|app| app.notes.set_secret(true));
    assert_eq!(told(&mut host), [None, Some(TextPurpose::Password)]);
    let runner = host.s.runner.as_mut().unwrap();
    runner.update(|app| app.notes.set_read_only(true));
    assert_eq!(told(&mut host), [None], "nothing can be typed");
}

#[test]
fn a_field_is_reported_as_it_is_shown() {
    let mut host = focused("añb", 3);
    let field = host.focused_field().unwrap();
    assert_eq!(
        (field.text.as_str(), field.selection.focus.byte),
        ("añb", 3)
    );
    let runner = host.s.runner.as_mut().unwrap();
    runner.update(|app| app.notes.set_secret(true));
    let field = host.focused_field().unwrap();
    assert_eq!(field.text, "•••");
    assert_eq!(field.selection.focus.byte, "••".len());

    press_at(&mut host, 15.0, 205.0, 1);
    assert_eq!(
        host.focused_field(),
        None,
        "only the app knows what it shows"
    );
}

#[test]
fn a_platform_changes_its_own_copy_and_the_field_follows() {
    let mut host = focused("teh end", 7);
    let at = |byte| CaretPosition {
        byte,
        ..Default::default()
    };
    assert_eq!(
        host.replace_in_focused_field(1..3, "he"),
        DispatchOutcome::Handled
    );
    assert_eq!(app(&host).notes.text(), "the end");
    assert_eq!(app(&host).notes.caret_selection().focus, at(3));
    let end = CaretSelection {
        anchor: at(4),
        focus: at(7),
    };
    host.select_in_focused_field(end);
    assert_eq!(app(&host).notes.selected_text(), "end");
    host.replace_in_focused_field(6..7, "");
    assert_eq!(app(&host).notes.text(), "the en");

    let undo = KeyPress::character("z").with_modifiers(crate::Modifiers {
        ctrl: true,
        ..crate::Modifiers::NONE
    });
    host.replace_in_focused_field(6..6, "a");
    host.replace_in_focused_field(7..7, "b");
    assert_eq!(app(&host).notes.text(), "the enab");
    host.key(&undo);
    assert_eq!(
        app(&host).notes.text(),
        "the en",
        "both letters in one step"
    );

    host.s.runner.as_mut().unwrap().set_focus(None);
    assert_eq!(
        host.replace_in_focused_field(0..0, "x"),
        DispatchOutcome::Unhandled
    );
}

#[test]
fn a_part_of_a_letter_is_replaced_with_the_letter() {
    let accented = "xe\u{301}y";
    let mut host = focused(accented, 0);
    host.replace_in_focused_field(2..4, "\u{300}");
    assert_eq!(app(&host).notes.text(), "xe\u{300}y");
    host.replace_in_focused_field(2..2, "f");
    assert_eq!(app(&host).notes.text(), "xef\u{300}y");
    let backwards = Range { start: 3, end: 2 };
    for outside in [backwards, 0..99, 4..4] {
        assert_eq!(
            host.replace_in_focused_field(outside, "z"),
            DispatchOutcome::Unhandled
        );
    }
    assert_eq!(
        host.replace_in_focused_field(1..1, ""),
        DispatchOutcome::Unchanged
    );
    assert_eq!(app(&host).notes.text(), "xef\u{300}y");
}

#[test]
fn a_clipboard_by_name_gets_nothing_that_an_app_hides() {
    let mut host = open("");
    press_at(&mut host, 15.0, 205.0, 1);
    host.s.runner.as_mut().unwrap().update(|app| {
        app.hidden.apply(TextCommand::SelectAll);
    });
    let brought = SharedClipboard::new(MemoryClipboard(Some("x".into())));
    host.use_clipboard(ClipboardCommand::Cut, &brought);
    assert_eq!(app(&host).hidden.text(), "hunter2");
    assert_eq!(brought.clone().read_text().as_deref(), Ok("x"));
    host.use_clipboard(ClipboardCommand::Paste, &brought);
    assert_eq!(app(&host).hidden.text(), "x");
    assert_eq!(clipboard(&host), None, "the window's own is left alone");
}
