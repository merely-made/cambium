use backstep::MemoryClipboard;
use genet_scripted_dom::NodeId;

use super::*;
use crate::test_page::{Page, PageView};
use crate::{DateOrder, Modifiers, SharedClipboard, Weekday};

fn date(text: &str) -> Date {
    Date::from_iso(text).unwrap_or_else(|| panic!("{text} is a date"))
}

fn calendar(value: Option<&str>) -> Calendar {
    let calendar = Calendar::new(
        date("2020-01-01"),
        date("2030-12-31"),
        Some(date("2026-12-23")),
    );
    calendar.with_value(value.map(date))
}

fn view(state: &DateField) -> PageView<DateField> {
    let spec = FieldSpec::new("Day").with_hint("Closed on Sundays.");
    date_field_with(state, &spec, |day| day.weekday() != Weekday::Sunday)
}

fn page(value: Option<&str>) -> Page<DateField> {
    Page::new(DateField::new(calendar(value)), view)
}

impl Page<DateField> {
    fn part(&self, name: &str) -> NodeId {
        self.find("spinbutton", name)
    }

    /// What stands in the parts, in their order.
    fn parts(&self) -> String {
        let parts = self.all("spinbutton");
        let shown = |part: &NodeId| self.attr(*part, "data-cambium-text-value");
        let shown: Vec<_> = parts.iter().filter_map(shown).collect();
        shown.join("|")
    }

    /// The part that has the focus.
    fn on(&self) -> String {
        self.name(self.runner.focus().expect("something has the focus"))
    }

    fn enter(&mut self, name: &str) {
        self.focus(self.part(name));
    }
}

#[test]
fn it_says_what_its_parts_are() {
    let page = page(Some("2026-12-25"));
    let group = page.the("group");
    assert_eq!(page.name(group), "Day");
    assert_eq!(page.description(group), "Closed on Sundays.");
    let parts = page.all("spinbutton");
    let names: Vec<_> = parts.iter().map(|&part| page.name(part)).collect();
    assert_eq!(names, ["Year", "Month", "Day"]);
    let month = page.part("Month");
    for (name, value) in [
        ("aria-valuenow", "12"),
        ("aria-valuetext", "December"),
        ("aria-valuemin", "1"),
        ("aria-valuemax", "12"),
    ] {
        assert_eq!(page.attr(month, name).as_deref(), Some(value), "{name}");
    }
    assert_eq!(page.attr(page.part("Day"), "aria-valuetext"), None);
    let empty = self::page(None);
    assert_eq!(empty.attr(empty.part("Year"), "aria-valuenow"), None);
    let shown = empty.attr(empty.part("Year"), "aria-placeholder");
    assert_eq!(shown.as_deref(), Some("yyyy"));
}

#[test]
fn typing_goes_on_from_part_to_part() {
    let mut page = page(None);
    page.enter("Year");
    page.type_in("2026");
    assert_eq!(page.on(), "Month");
    page.type_in("1");
    assert_eq!(page.on(), "Month", "there are months from 10 on");
    page.type_in("2");
    assert_eq!(page.on(), "Day");
    page.type_in("5");
    assert_eq!(page.parts(), "2026|12|05");
    assert_eq!(page.state().value(), Some(date("2026-12-05")));

    page.enter("Month");
    page.type_in("1-");
    assert_eq!(page.on(), "Day", "what stands between the parts leads on");
    assert_eq!(page.parts(), "2026|01|05");
    page.type_in("x0");
    assert_eq!(page.parts(), "2026|01|0");
    page.type_in("0");
    assert_eq!(page.parts(), "2026|01|0", "there is no such day");
    page.type_in("742");
    assert_eq!(page.parts(), "2026|01|2", "it begins anew");
    page.runner.set_focus(None);
    assert_eq!(page.parts(), "2026|01|02");
}

#[test]
fn parts_are_stepped_and_left_with_the_arrows() {
    use NamedKey::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, End, Home, PageUp};
    let mut page = page(Some("2028-01-31"));
    page.enter("Month");
    for (key, parts) in [
        (ArrowUp, "2028|02|29"),
        (ArrowDown, "2028|01|29"),
        (ArrowDown, "2028|12|29"),
        (PageUp, "2028|12|29"),
        (Home, "2028|01|29"),
        (End, "2028|12|29"),
    ] {
        assert!(page.press(key));
        assert_eq!(page.parts(), parts, "{key:?}");
    }
    page.press(ArrowLeft);
    assert_eq!(page.on(), "Year");
    page.press(ArrowLeft);
    assert_eq!(page.on(), "Year", "it is the first");
    page.press(End);
    page.press(ArrowUp);
    assert_eq!(page.parts(), "2030|12|29", "years don't go round");
    page.press(ArrowRight);
    page.press(ArrowRight);
    assert_eq!(page.on(), "Day");
    page.press(End);
    page.press(ArrowUp);
    assert_eq!(page.parts(), "2030|12|01");

    let mut empty = self::page(None);
    empty.enter("Day");
    empty.press(ArrowUp);
    assert_eq!(
        empty.parts(),
        "||23",
        "it starts with the day that it is now"
    );
}

#[test]
fn a_part_is_emptied_and_then_left_by_backspace() {
    let mut page = page(Some("2026-12-25"));
    page.enter("Day");
    page.press(NamedKey::Backspace);
    assert_eq!(page.parts(), "2026|12|");
    assert_eq!(page.state().value(), None);
    page.press(NamedKey::Backspace);
    assert_eq!(page.on(), "Month");
}

#[test]
fn a_whole_date_can_be_pasted_into_any_part() {
    let mut page = page(None);
    let paste = |page: &mut Page<DateField>, text: &str| {
        let clipboard = SharedClipboard::new(MemoryClipboard(Some(text.into())));
        let mods = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        let event = KeyEvent::with_mods(Key::Character("v".into()), mods);
        page.key(event.with_clipboard(clipboard));
    };
    page.enter("Month");
    paste(&mut page, " 2026-12-24\n");
    assert_eq!(page.state().value(), Some(date("2026-12-24")));
    paste(&mut page, "7");
    assert_eq!(page.state().value(), Some(date("2026-07-24")));
}

#[test]
fn it_says_what_is_wrong_with_a_date() {
    let mut page = page(None);
    let error = |page: &Page<DateField>| {
        let alerts = page.all("alert");
        alerts.first().map(|&alert| page.text(alert))
    };
    page.enter("Day");
    page.type_in("3");
    assert_eq!(error(&page), None, "nobody is done yet");
    page.runner.set_focus(None);
    assert_eq!(page.parts(), "||03");
    assert_eq!(error(&page).as_deref(), Some("Enter a whole date"));
    assert!(page.state().is_refused());
    let invalid = page.attr(page.part("Year"), "aria-invalid");
    assert_eq!(invalid.as_deref(), Some("true"));

    for (text, wrong) in [
        ("20260231", Some("Enter a whole date")),
        (
            "20310101",
            Some("Enter a day from 2020-01-01 to 2030-12-31"),
        ),
        ("20261227", Some("This day can't be chosen")),
        ("20261226", None),
    ] {
        page.enter("Year");
        page.type_in(text);
        page.runner.set_focus(None);
        assert_eq!(error(&page).as_deref(), wrong, "{text}");
    }
}

#[test]
fn a_day_is_picked_from_the_calendar() {
    let mut page = page(None);
    let button = page.find("button", "Choose Day");
    page.click(button);
    assert_eq!(page.name(page.the("dialog")), "Choose Day");
    assert_eq!(
        page.on(),
        "Wednesday 23 December 2026",
        "today has the focus"
    );
    page.press(NamedKey::ArrowRight);
    page.press(NamedKey::Enter);
    assert_eq!(page.parts(), "2026|12|24");
    assert!(!page.state().is_open());
    assert_eq!(page.runner.focus(), Some(button), "the focus comes back");

    page.enter("Year");
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    page.press_with(NamedKey::ArrowDown, alt);
    assert_eq!(
        page.on(),
        "Thursday 24 December 2026",
        "the day in the field"
    );
    page.click(page.find("button", "Next month"));
    assert_eq!(page.on(), "Next month", "the focus stays with the button");
    page.press(NamedKey::Escape);
    assert_eq!(page.parts(), "2026|12|24");
    page.click(button);
    assert_eq!(
        page.on(),
        "Thursday 24 December 2026",
        "it starts there again"
    );
}

#[test]
fn a_field_that_can_only_be_read_stays_as_it_is() {
    let mut field = DateField::new(calendar(Some("2026-12-25")));
    field.set_read_only(true);
    let mut page = Page::new(field, view);
    page.enter("Day");
    page.press(NamedKey::ArrowUp);
    page.press(NamedKey::Backspace);
    page.type_in("1");
    assert_eq!(page.parts(), "2026|12|25");
    let year = page.part("Year");
    assert_eq!(page.attr(year, "aria-readonly").as_deref(), Some("true"));
    let button = page.find("button", "Choose Day");
    assert!(page.attr(button, "disabled").is_some());
}

#[test]
fn it_is_laid_out_in_the_order_of_its_format() {
    let format = DateFormat::new(DateOrder::DayMonthYear, ".", Weekday::Monday);
    let field = DateField::new(calendar(Some("2026-12-25")).with_format(format));
    let mut page = Page::new(field, view);
    assert_eq!(page.parts(), "25|12|2026");
    page.enter("Day");
    page.type_in("24.1.");
    assert_eq!(page.on(), "Year");
    assert_eq!(page.state().value(), Some(date("2026-01-24")));
}
