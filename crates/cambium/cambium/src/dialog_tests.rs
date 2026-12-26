use super::*;
use crate::test_page::{Page, PageView};
use crate::{Modifiers, NamedKey};

struct App {
    dialog: Dialog,
    open: bool,
    fields: bool,
    heard: Vec<DialogEvent>,
}

fn view(app: &App) -> PageView<App> {
    let ask = button("Ask", |app: &mut App, _| app.open = true);
    let dialog = app.open.then(|| {
        let field = app
            .fields
            .then(|| button("Pick a folder", |_: &mut App, _| {}));
        super::dialog(&app.dialog, field, |app: &mut App, event| {
            app.open = false;
            app.heard.push(event);
        })
    });
    Box::new(el("div", (ask, dialog)))
}

/// Opens the dialog by a key on the button that asks for it.
fn opened(dialog: Dialog, fields: bool) -> Page<App> {
    let mut page = Page::new(
        App {
            dialog,
            open: false,
            fields,
            heard: Vec::new(),
        },
        view,
    );
    let ask = page.find("button", "Ask");
    page.focus(ask);
    page.press(NamedKey::Enter);
    page
}

fn answers() -> [DialogAnswer; 2] {
    [
        DialogAnswer::new("save", "Save", AnswerKind::Main),
        DialogAnswer::new("back", "Cancel", AnswerKind::Cancel),
    ]
}

fn deletes() -> Dialog {
    Dialog::alert("Delete the note?", "It can't be brought back.").with_answers([
        DialogAnswer::new("delete", "Delete", AnswerKind::Destructive),
        DialogAnswer::new("back", "Cancel", AnswerKind::Cancel),
    ])
}

fn focused(page: &Page<App>) -> String {
    page.name(page.runner.focus().expect("something has the focus"))
}

#[test]
fn it_says_what_it_is_and_takes_the_focus_until_it_is_answered() {
    let dialog = Dialog::new("Save as")
        .with_message("Where should it go?")
        .with_answers(answers());
    let mut page = opened(dialog, true);
    let panel = page.the("dialog");
    assert_eq!(page.name(panel), "Save as");
    assert_eq!(page.description(panel), "Where should it go?");
    assert_eq!(page.attr(panel, "aria-modal").as_deref(), Some("true"));

    assert_eq!(focused(&page), "Pick a folder");
    for next in ["Save", "Cancel", "Pick a folder"] {
        page.press(NamedKey::Tab);
        assert_eq!(focused(&page), next);
    }
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    page.press_with(NamedKey::Tab, shift);
    page.press(NamedKey::Enter);
    assert_eq!(page.state().heard, [DialogEvent::Answer("back".into())]);
    assert_eq!(focused(&page), "Ask");
}

#[test]
fn an_alert_starts_on_the_answer_that_does_no_harm() {
    let page = opened(deletes(), true);
    let alert = page.the("alertdialog");
    assert_eq!(page.name(alert), "Delete the note?");
    assert_eq!(page.description(alert), "It can't be brought back.");
    assert_eq!(focused(&page), "Cancel");

    let mut without = deletes();
    without.alert = false;
    without.answers.pop();
    let page = opened(without, true);
    assert_eq!(
        page.runner.focus(),
        Some(page.the("dialog")),
        "no answer is safe"
    );
}

#[test]
fn escape_and_a_press_outside_close_it_if_they_may() {
    for (closed_by, by_escape, by_press) in [
        (ClosedBy::Any, true, true),
        (ClosedBy::Request, true, false),
        (ClosedBy::None, false, false),
    ] {
        let dialog = Dialog::new("Save as")
            .with_answers(answers())
            .closed_by(closed_by);
        let mut page = opened(dialog.clone(), false);
        assert_eq!(focused(&page), "Save");
        page.press(NamedKey::Escape);
        assert_eq!(!page.state().open, by_escape, "{closed_by:?}");

        let mut page = opened(dialog, false);
        let mut nodes = page.within(page.runner.root()).into_iter();
        let backdrop = nodes
            .find(|&node| page.attr(node, "class").as_deref() == Some("dialog-backdrop"))
            .expect("what lies around the dialog");
        page.click(backdrop);
        assert_eq!(!page.state().open, by_press, "{closed_by:?}");
        if by_press {
            let outside = DialogEvent::Close(OverlayDismiss::OutsideClick);
            assert_eq!(page.state().heard, [outside]);
        }
    }
}

#[test]
fn an_answer_can_be_out_of_use() {
    let mut dialog = Dialog::new("Save as").with_answers(answers());
    dialog.answers[0].disabled = true;
    let mut page = opened(dialog, false);
    assert_eq!(focused(&page), "Cancel");
    let save = page.find("button", "Save");
    page.click(save);
    assert!(page.state().open);
}
