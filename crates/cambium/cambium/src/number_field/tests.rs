use genet_scripted_dom::NodeId;

use super::*;
use crate::test_page::{Page, PageView};
use crate::{Modifiers, SharedClipboard};

struct Form {
    width: NumberField,
    spec: FieldSpec,
}

fn view(form: &Form) -> PageView<Form> {
    let spec = form.spec.clone();
    Box::new(crate::lens(
        move |width: &mut NumberField| number_field(width, &spec),
        |form: &mut Form| &mut form.width,
    ))
}

fn open(width: NumberField, spec: FieldSpec) -> (Page<Form>, NodeId) {
    let page = Page::new(Form { width, spec }, view);
    let field = page.the("spinbutton");
    (page, field)
}

fn tens() -> NumberField {
    NumberField::new(
        ValueRange::new(0.0, 100.0).with_steps(1.0, 10.0),
        Some(20.0),
    )
}

fn width() -> FieldSpec {
    FieldSpec::new("Width")
}

fn says(page: &Page<Form>, field: NodeId, name: &str) -> Option<String> {
    page.attr(field, name)
}

#[test]
fn it_says_its_value_its_bounds_and_its_unit() {
    let pixels = NumberFormat {
        unit: "px".into(),
        ..NumberFormat::default()
    };
    let spec = width().with_hint("Without the border");
    let bare = open(tens().with_format(pixels.clone()), spec.clone().bare());
    assert_eq!(bare.0.name(bare.1), "Width");
    assert_eq!(bare.0.description(bare.1), "px Without the border");

    let (mut page, field) = open(tens().with_format(pixels), spec);
    assert_eq!(page.name(field), "Width");
    assert_eq!(page.description(field), "px Without the border");
    for (name, value) in [
        ("aria-valuenow", Some("20")),
        ("aria-valuemin", Some("0")),
        ("aria-valuemax", Some("100")),
        ("data-cambium-text-value", Some("20")),
        ("data-cambium-set-value", Some("true")),
        ("aria-invalid", None),
    ] {
        assert_eq!(says(&page, field, name).as_deref(), value, "{name}");
    }

    page.runner.update(|form| form.width.set(None));
    assert_eq!(says(&page, field, "aria-valuenow"), None);

    let endless = ValueRange::new(0.0, f64::INFINITY);
    let (page, field) = open(NumberField::new(endless, Some(3.0)), width());
    assert_eq!(says(&page, field, "aria-valuemin").as_deref(), Some("0"));
    assert_eq!(says(&page, field, "aria-valuemax"), None);
}

#[test]
fn what_is_typed_counts_once_it_is_done() {
    let (mut page, field) = open(tens(), width());
    page.focus(field);
    page.runner.update(|form| form.width.text.select_all());
    page.type_in("45");
    assert_eq!(page.state().width.value(), Some(20.0));
    assert!(
        !page.press(NamedKey::Enter),
        "a form may still answer Enter"
    );
    assert_eq!(page.state().width.value(), Some(45.0));

    page.type_in("0");
    page.runner.set_focus(None);
    assert_eq!(page.state().width.value(), Some(100.0));
    assert_eq!(page.state().width.text.text(), "100");

    page.focus(field);
    page.type_in("7");
    assert!(page.press(NamedKey::Escape));
    assert_eq!(page.state().width.text.text(), "100");
    assert!(!page.press(NamedKey::Escape), "nothing is left to undo");

    page.runner.update(|form| form.width.text.select_all());
    page.press(NamedKey::Delete);
    page.press(NamedKey::Enter);
    assert_eq!(page.state().width.value(), None);
}

#[test]
fn a_text_that_is_no_number_stays_and_is_marked() {
    let (mut page, field) = open(tens(), width().with_hint("In pixels"));
    page.focus(field);
    page.type_in("x");
    assert_eq!(says(&page, field, "aria-invalid"), None, "still typing");
    page.press(NamedKey::Enter);
    assert_eq!(page.state().width.text.text(), "20x");
    assert_eq!(page.state().width.value(), Some(20.0));
    assert_eq!(says(&page, field, "aria-invalid").as_deref(), Some("true"));
    assert_eq!(page.description(field), "In pixels Enter a number");
    assert_eq!(page.text(page.the("alert")), "Enter a number");

    page.press(NamedKey::Backspace);
    assert_eq!(says(&page, field, "aria-invalid"), None);
    assert!(page.all("alert").is_empty());

    page.runner
        .update(|form| form.spec.error = Some("Too wide".into()));
    page.type_in("x");
    page.press(NamedKey::Enter);
    assert_eq!(page.description(field), "In pixels Too wide");
}

#[test]
fn keys_step_and_leave_the_caret_its_own() {
    use NamedKey::*;
    let (mut page, field) = open(tens(), width());
    page.focus(field);
    for (key, value) in [
        (ArrowUp, 21.0),
        (ArrowDown, 20.0),
        (PageUp, 30.0),
        (PageDown, 20.0),
    ] {
        assert!(page.press(key));
        assert_eq!(page.state().width.value(), Some(value), "{key:?}");
    }
    page.press(Home);
    assert_eq!(page.state().width.text.caret(), 0);
    page.press(ArrowRight);
    assert_eq!(page.state().width.text.caret(), 1);
    page.press(End);
    assert_eq!(page.state().width.text.caret(), 2);
    assert_eq!(page.state().width.value(), Some(20.0));

    page.type_in("0");
    page.press(ArrowDown);
    assert_eq!(page.state().width.value(), Some(100.0), "from 200, fitted");
    page.type_in("x");
    page.press(ArrowDown);
    assert_eq!(
        page.state().width.value(),
        Some(99.0),
        "from the last number"
    );

    page.runner.update(|form| form.width.set(None));
    page.press(ArrowUp);
    assert_eq!(page.state().width.value(), Some(1.0));
}

#[test]
fn digits_that_are_not_shown_are_kept() {
    let short = NumberFormat {
        decimals: Some(1),
        ..NumberFormat::default()
    };
    let any = ValueRange {
        snaps: false,
        ..ValueRange::new(0.0, 10.0)
    };
    let (mut page, field) = open(
        NumberField::new(any, Some(1.25)).with_format(short),
        width(),
    );
    page.focus(field);
    page.press(NamedKey::Enter);
    page.runner.set_focus(None);
    assert_eq!(page.state().width.value(), Some(1.25));
}

#[test]
fn buttons_step_and_stop_at_the_bounds() {
    let (mut page, field) = open(tens(), width());
    let [less, more] = ["Decrease Width", "Increase Width"].map(|name| page.find("button", name));
    page.click(more);
    page.click(more);
    page.click(less);
    assert_eq!(page.state().width.value(), Some(21.0));
    assert_eq!(page.runner.focus(), Some(field));
    assert_eq!(page.runner.tab_stops(), [field], "Tab stops once");

    page.runner.update(|form| form.width.set(Some(100.0)));
    assert_eq!(says(&page, more, "aria-disabled").as_deref(), Some("true"));
    assert_eq!(says(&page, less, "aria-disabled"), None);
    page.click(more);
    assert_eq!(page.state().width.value(), Some(100.0));
}

#[test]
fn requests_count_at_once() {
    let (mut page, field) = open(tens(), width());
    page.runner
        .dispatch_value(field, ValueEvent { value: 30.4 });
    assert_eq!(page.state().width.value(), Some(30.0));
    page.runner.dispatch_operation(field, StepEvent::Increment);
    assert_eq!(page.state().width.value(), Some(31.0));
    page.runner
        .dispatch_edit(field, TextCommand::ReplaceAll("42".into()));
    assert_eq!(page.state().width.value(), Some(42.0));
    page.runner
        .dispatch_edit(field, TextCommand::ReplaceAll("many".into()));
    assert_eq!(page.state().width.value(), Some(42.0));
    assert!(page.state().width.is_refused());
}

#[test]
fn the_wheel_steps_only_where_it_may() {
    let turn = |page: &mut Page<Form>, field, by| {
        let event = WheelEvent::new((0.0, by), (1.0, 1.0), (10.0, 10.0));
        page.runner.dispatch_wheel(field, event);
        page.runner.default_prevented()
    };
    let (mut page, field) = open(tens(), width());
    page.focus(field);
    assert!(!turn(&mut page, field, -120.0), "it is off at first");
    page.runner.update(|form| form.width.wheel = true);
    assert!(turn(&mut page, field, -120.0));
    assert_eq!(page.state().width.value(), Some(21.0));
    assert!(turn(&mut page, field, 25.0) && turn(&mut page, field, 25.0));
    assert_eq!(page.state().width.value(), Some(20.0), "two small turns");
    page.runner.set_focus(None);
    assert!(
        !turn(&mut page, field, -120.0),
        "it scrolls the page instead"
    );
    assert_eq!(page.state().width.value(), Some(20.0));
}

#[test]
fn a_fixed_field_changes_in_no_way() {
    let mut fixed = tens();
    fixed.text.set_read_only(true);
    fixed.wheel = true;
    for (field, spec) in [(fixed, width()), (tens(), width().disabled(true))] {
        let (mut page, field) = open(field, spec);
        page.runner.set_focus(Some(field));
        page.press(NamedKey::ArrowUp);
        page.type_in("5");
        page.click(page.find("button", "Increase Width"));
        let event = WheelEvent::new((0.0, -120.0), (1.0, 1.0), (10.0, 10.0));
        page.runner.dispatch_wheel(field, event);
        assert_eq!(page.state().width.value(), Some(20.0));
        assert_eq!(page.state().width.text.text(), "20");
        let sets = says(&page, field, "data-cambium-set-value");
        assert_eq!(sets.as_deref(), Some("false"));
    }
}

#[test]
fn undo_and_the_clipboard_work_as_in_any_field() {
    let (mut page, field) = open(tens(), width());
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    let clipboard = SharedClipboard::new(crate::MemoryClipboard::default());
    page.focus(field);
    page.type_in("5");
    page.key(KeyEvent::with_mods(Key::Character("z".into()), ctrl));
    assert_eq!(page.state().width.text.text(), "20");
    for letter in ["a", "c", "v", "v"] {
        let event = KeyEvent::with_mods(Key::Character(letter.into()), ctrl);
        page.key(event.with_clipboard(clipboard.clone()));
    }
    assert_eq!(page.state().width.text.text(), "2020");
}
