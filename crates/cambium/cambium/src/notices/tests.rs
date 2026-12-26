use genet_scripted_dom::NodeId;

use super::*;
use crate::test_page::{Page, PageView};

#[derive(Default)]
struct App {
    notices: Notices,
    dialog: bool,
    heard: Vec<NoticeEvent>,
}

const EIGHT: Duration = Duration::from_secs(8);

fn view(app: &App) -> PageView<App> {
    let open = button("Open", |_: &mut App, _| {});
    let notices = crate::map_action(
        crate::lens(
            |state: &mut Notices| notices(state),
            |app: &mut App| &mut app.notices,
        ),
        |app: &mut App, event: NoticeEvent| app.heard.push(event),
    );
    let dialog = app.dialog.then(|| {
        let yes = button("Yes", |_: &mut App, _| {});
        focus_scope(el("div", yes).attr("role", "dialog"), FocusScope::modal())
    });
    Box::new(el("div", (open, dialog, notices)))
}

fn page(notices: impl IntoIterator<Item = Notice>) -> Page<App> {
    let mut app = App::default();
    notices
        .into_iter()
        .for_each(|notice| app.notices.show(notice));
    Page::new(app, view)
}

fn texts(page: &Page<App>) -> Vec<String> {
    let nodes = page.within(page.runner.root()).into_iter();
    let texts = nodes.filter(|&node| page.attr(node, "class").as_deref() == Some("notice-text"));
    texts.map(|node| page.text(node)).collect()
}

fn live(page: &Page<App>) -> NodeId {
    let mut nodes = page.within(page.runner.root()).into_iter();
    let live = nodes.find(|&node| page.attr(node, "aria-live").as_deref() == Some("polite"));
    live.expect("the live part")
}

/// The close button of the notice with this text.
fn close(page: &Page<App>, text: &str) -> NodeId {
    let mut buttons = page.all("button").into_iter();
    let close = buttons.find(|&node| page.name(node) == "Close" && page.description(node) == text);
    close.unwrap_or_else(|| panic!("a button that closes {text:?}"))
}

fn hover(page: &mut Page<App>, phase: HoverPhase) {
    let region = live(page);
    let hover = HoverEvent::new(phase, (1.0, 1.0), (10.0, 10.0));
    page.runner.dispatch_hover(region, hover);
}

fn waits(page: &mut Page<App>) -> Vec<(u64, Duration)> {
    let wakes = page.runner.take_wakes().into_iter();
    wakes.map(|wake| (wake.id, wake.after)).collect()
}

fn saved() -> Notice {
    Notice::new("saved", "Saved")
}

#[test]
fn a_notice_comes_into_a_part_that_was_there_before_and_goes_by_itself() {
    let mut page = page([]);
    let region = live(&page);
    assert_eq!(page.attr(region, "role"), None, "nothing to go to");
    page.runner.update(|app| app.notices.show(saved()));
    assert_eq!(page.the("region"), region);
    assert_eq!(page.name(region), "Notifications");
    assert_eq!(texts(&page), ["Saved"]);

    let [(wake, EIGHT)] = waits(&mut page)[..] else {
        panic!("one that waits for its time")
    };
    page.runner.dispatch_wake(wake);
    assert!(texts(&page).is_empty());
    assert_eq!(live(&page), region);
    assert_eq!(page.state().heard, [NoticeEvent::Closed("saved".into())]);
}

#[test]
fn the_pointer_and_the_focus_hold_them() {
    let mut page = page([saved()]);
    let first = waits(&mut page)[0].0;
    hover(&mut page, HoverPhase::Enter);
    page.runner.dispatch_wake(first);
    assert_eq!(texts(&page), ["Saved"]);
    hover(&mut page, HoverPhase::Leave);
    let second = waits(&mut page)[0];
    assert_eq!(second.1, EIGHT, "the whole time again");

    let button = close(&page, "Saved");
    page.focus(button);
    page.runner.dispatch_wake(second.0);
    assert_eq!(texts(&page), ["Saved"]);
    let open = page.find("button", "Open");
    page.focus(open);
    let third = waits(&mut page)[0].0;
    page.runner.dispatch_wake(third);
    assert!(texts(&page).is_empty());
}

#[test]
fn what_needs_an_answer_stays() {
    let moved = Notice::new("moved", "Moved to the bin").with_action("Undo");
    let failed = Notice::new("failed", "The disk is full").with_severity(StatusSeverity::Refused);
    let mut page = page([moved, failed]);
    assert_eq!(waits(&mut page), []);
    assert_eq!(page.text(page.the("alert")), "The disk is full");
    let undo = page.find("button", "Undo");
    assert_eq!(page.description(undo), "Moved to the bin");
    page.click(undo);
    assert_eq!(page.state().heard, [NoticeEvent::Act("moved".into())]);
    assert_eq!(texts(&page), ["The disk is full"]);

    page.runner
        .update(|app| app.notices.show(saved().staying(true)));
    assert_eq!(waits(&mut page), []);
    page.runner.update(|app| {
        app.notices.show(saved());
        app.notices.time = None;
    });
    assert_eq!(
        waits(&mut page),
        [],
        "an app that gives everyone all the time"
    );
}

#[test]
fn a_new_one_takes_the_place_of_the_last_with_its_key() {
    let mut page = page([saved(), Notice::new("sent", "Sent")]);
    let old = waits(&mut page)[0].0;
    page.runner
        .update(|app| app.notices.show(Notice::new("saved", "Saved twice")));
    assert_eq!(texts(&page), ["Saved twice", "Sent"]);
    page.runner.dispatch_wake(old);
    assert_eq!(
        texts(&page),
        ["Saved twice", "Sent"],
        "its time starts anew"
    );
    assert_eq!(waits(&mut page).len(), 1);

    let button = close(&page, "Saved twice");
    page.focus(button);
    page.runner
        .update(|app| app.notices.show(Notice::new("saved", "Saved again")));
    assert_eq!(page.runner.focus(), Some(close(&page, "Saved again")));
}

#[test]
fn more_than_fit_wait_for_their_turn() {
    let mut page = page(["a", "b", "c", "d"].map(|key| Notice::new(key, key)));
    assert_eq!(texts(&page), ["a", "b", "c"]);
    assert_eq!(waits(&mut page).len(), 3);
    let button = close(&page, "b");
    page.click(button);
    assert_eq!(texts(&page), ["a", "c", "d"]);
}

#[test]
fn a_person_at_the_keyboard_goes_through_them_and_back() {
    let mut page = page([]);
    let open = page.find("button", "Open");
    page.focus(open);
    page.runner.update(|app| {
        app.notices.show(saved());
        app.notices.show(Notice::new("sent", "Sent"));
    });
    assert_eq!(page.runner.focus(), Some(open), "they don't take the focus");
    page.press(NamedKey::Tab);
    assert_eq!(page.runner.focus(), Some(close(&page, "Saved")));
    assert!(page.press(NamedKey::Escape));
    assert_eq!(page.runner.focus(), Some(close(&page, "Sent")));
    page.press(NamedKey::Enter);
    assert!(texts(&page).is_empty());
    assert_eq!(page.runner.focus(), Some(open));
}

#[test]
fn they_stay_in_use_beside_a_dialog() {
    let mut page = page([saved()]);
    page.runner.update(|app| app.dialog = true);
    let button = close(&page, "Saved");
    page.click(button);
    assert!(texts(&page).is_empty());
}
