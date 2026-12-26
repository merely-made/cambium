//! What stays of an interaction, by each way in.
use std::{cell::RefCell, rc::Rc, sync::Arc};

use cambium::history::{HistoryLimits, PRIVATE_ATTRIBUTE, PartRef, Place, TargetRef};
use cambium::{
    AnyView, Clipboard as _, CompositionEvent, FocusScope, GenetCtx, GenetElement, KeyEvent,
    button_with, el, focus_scope, on_pointer,
};

use super::super::focused_text::tests as fields;
use super::*;
use crate::{HostPointer, Modifiers, WheelUnit};
use layout_dom_api::LayoutDom as _;

/// Rows of 200 by 20, one below the other, and a pane that scrolls.
const SHEET: &str = "main > *, [role=option], [role=row] { display: block; width: 200px; \
     height: 20px; padding: 0; border: 0; margin: 0 } [role=listbox], [role=grid] { height: 40px } \
     [role=gridcell] { display: inline-block; width: 50px; height: 20px } \
     #pane { height: 40px; overflow-y: auto } #pane > div { height: 400px } \
     #away { display: none }";

#[derive(Default)]
struct App {
    saved: usize,
    without_gone: bool,
    asks: bool,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Logic = fn(&App) -> Child;
type TestHost = Host<App, Logic, Child>;

fn view(app: &App) -> Child {
    let idle = |label: &str, id: &str| {
        button_with(label.to_owned(), |_: &mut App, _| {}).attr("id", id.to_owned())
    };
    let save = button_with("Save", |app: &mut App, _| app.saved += 1).attr("id", "save");
    let person = |name: &str, key: &str| {
        el("div", name.to_owned())
            .attr("role", "option")
            .attr("data-key", key.to_owned())
    };
    let people = el(
        "div",
        (
            person("Anna Smith", "anna"),
            person("Bo Jensen", "bo@example.org"),
        ),
    );
    let cells = |first: &str| {
        let cell = |text: &str| el("div", text.to_owned()).attr("role", "gridcell");
        el("div", (cell(first), cell("Lodz"))).attr("role", "row")
    };
    let letters = el("section", idle("From Anna", "from-anna")).attr(PRIVATE_ATTRIBUTE, "");
    let slide = el("div", el("i", "")).attr("id", "slide");
    let slide = on_pointer(slide, |_: &mut App, _: PointerEvent| {});
    let ask = app.asks.then(|| {
        focus_scope(
            el("div", idle("Yes", "yes")).attr("role", "dialog"),
            FocusScope::modal(),
        )
    });
    Box::new(el(
        "main",
        (
            save,
            idle("Off", "off").attr("disabled", ""),
            people.attr("role", "listbox").attr("id", "people"),
            el("div", (cells("Oslo"), cells("Rome")))
                .attr("role", "grid")
                .attr("id", "trips"),
            letters.attr("id", "letters"),
            slide,
            el("div", el("div", "")).attr("id", "pane"),
            (!app.without_gone).then(|| idle("Gone", "gone")),
            idle("Away", "away"),
            ask,
        ),
    ))
}

/// Where the rows are.
const SAVE: (f32, f32) = (10.0, 10.0);
const BO: (f32, f32) = (10.0, 70.0);
const SECOND_CELL_OF_ROME: (f32, f32) = (60.0, 110.0);
const FROM_ANNA: (f32, f32) = (10.0, 130.0);
const SLIDE: (f32, f32) = (10.0, 150.0);
const PANE: (f32, f32) = (10.0, 170.0);
const GONE: (f32, f32) = (10.0, 210.0);
const NOWHERE: (f32, f32) = (10.0, 380.0);

fn open_with(limits: HistoryLimits) -> TestHost {
    let mut state: crate::HostState<App, Logic, Child> = crate::HostState::new();
    state.shared.sheet = SHEET.into();
    state.runner = Some(crate::Runner::new(
        Rc::new(RefCell::new(crate::ScriptedDom::new())),
        view as Logic,
        App::default(),
    ));
    let wake = crate::HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let options = crate::HostOptions {
        history: limits,
        ..Default::default()
    };
    let mut host = Host::new(options, None, crate::HostHooks::inert(), state, wake);
    host.relayout(300.0, 400.0);
    host
}

fn open() -> TestHost {
    open_with(HistoryLimits::default())
}

impl TestHost {
    fn click_at(&mut self, (x, y): (f32, f32)) {
        self.pointer_moved(x, y);
        self.press();
        self.release();
    }

    fn change(&mut self, change: impl FnOnce(&mut App)) {
        self.s.runner.as_mut().unwrap().update(change);
        self.relayout(300.0, 400.0);
    }

    fn find(&self, id: &str) -> NodeId {
        let runner = self.s.runner.as_ref().unwrap();
        let dom = runner.dom();
        let dom = dom.borrow();
        let window = WindowDom::new(&dom, runner.mount());
        let mut nodes = window.members().map(crate::window_dom::WindowMember::node);
        nodes
            .find(|node| window.attribute(*node, &Default::default(), &"id".into()) == Some(id))
            .unwrap()
    }

    fn ask(&mut self, action: A11yAction, id: &str) -> A11yDispatch {
        let request = A11yRequest::node(action, self.find(id));
        self.apply_a11y_requests(&[request])[0]
    }

    /// What was noted since the last time.
    fn noted(&mut self) -> Vec<InteractionRecord> {
        let noted = self.history().records().cloned().collect();
        self.history_mut().clear();
        noted
    }

    fn last_outcome(&mut self) -> Outcome {
        self.noted().pop().expect("a record").outcome
    }
}

fn part(role: &'static str, key: &str) -> PartRef {
    PartRef {
        role: Some(role),
        key: (!key.is_empty()).then(|| key.to_owned()),
    }
}

const CLICK: Step = Step::Click {
    button: PointerButton::Primary,
    count: 1,
};

#[test]
fn one_control_by_four_routes_leaves_four_records_that_differ_in_route() {
    let mut host = open();
    host.click_at(SAVE);
    host.key(&KeyPress::named(crate::NamedKey::Enter));
    assert_eq!(host.ask(A11yAction::Click, "save"), A11yDispatch::Handled);
    let (x, y) = SAVE;
    let click = [HostPointer::Press(x, y), HostPointer::Release(x, y)];
    host.s.pending_pointer.extend(click);
    host.drain_pointer();
    assert_eq!(host.s.runner.as_ref().unwrap().state().saved, 4);

    let noted = host.noted();
    let routes: Vec<_> = noted.iter().map(|record| record.route).collect();
    use Route::{Assistive, Keyboard, Pointer, Script};
    assert_eq!(routes, [Pointer, Keyboard, Assistive, Script]);
    for record in &noted {
        assert_eq!(record.outcome, Outcome::Handled(By::View), "{record}");
        assert_eq!(
            record.target,
            Some(TargetRef {
                part: part("button", "save"),
                ..Default::default()
            })
        );
        assert_eq!(record.detail, None);
    }
    assert_eq!(noted[0].step, CLICK);
    assert_eq!(noted[2].step, Step::Ask(Request::Click));
    assert_eq!(noted[3].step, CLICK);
    assert_eq!(
        noted[0].to_string(),
        "pointer: click on button #save, handled by the view"
    );
}

#[test]
fn a_script_that_sends_a_key_is_told_apart_from_a_person() {
    let mut host = open();
    host.click_at(SAVE);
    host.noted();
    let since = host.s.anim_base;
    let runner = host.s.runner.as_mut().unwrap();
    let enter = KeyEvent::new(cambium::Key::Named(cambium::NamedKey::Enter));
    record_sent_key(runner, &mut host.s.history, since, enter);
    let [record] = &host.noted()[..] else {
        panic!("one key is one record");
    };
    assert_eq!(record.route, Route::Script);
    assert_eq!(record.outcome, Outcome::Handled(By::View));
}

/// Everything that a history says, in its own form and in words.
fn all_of(history: &History) -> String {
    let said = history
        .records()
        .map(|record| format!("{record:?}\n{record}\n"));
    said.collect()
}

/// Brings a text into the focused field by every way there is.
fn type_by_every_way(host: &mut fields::TestHost, text: &str) {
    for letter in text.chars() {
        host.key(&KeyPress::character(letter.to_string()));
    }
    host.ime(CompositionEvent::Preedit {
        text: text.into(),
        selection: None,
    });
    host.ime(CompositionEvent::Commit(text.into()));
    host.replace_in_focused_field(0..0, text);
    let mut clipboard = host.s.shared.clipboard.clone().unwrap();
    clipboard.write_text(text).unwrap();
    host.use_clipboard(cambium::ClipboardCommand::Paste, &clipboard);
    let focus = host.s.runner.as_ref().unwrap().focus().unwrap();
    for action in [
        A11yAction::ReplaceSelectedText(text.into()),
        A11yAction::SetText(text.into()),
    ] {
        host.apply_a11y_requests(&[A11yRequest::node(action, focus)]);
    }
    let since = host.s.anim_base;
    let runner = host.s.runner.as_mut().unwrap();
    let key = KeyEvent::new(cambium::Key::Character(text.into()));
    record_sent_key(runner, &mut host.s.history, since, key);
}

#[test]
fn nothing_that_is_typed_is_in_the_history_even_when_it_is_detailed() {
    let mut host = fields::open("");
    host.history_mut().arm();
    for (row, text) in [(110.0, "quixotic"), (210.0, "zyzzyva")] {
        fields::press_at(&mut host, 15.0, row, 1);
        type_by_every_way(&mut host, text);
        let field = if row < 200.0 {
            &fields::app(&host).query
        } else {
            &fields::app(&host).hidden
        };
        assert!(field.text().contains(text), "it did arrive");
    }
    let said = all_of(host.history());
    for typed in ["quixotic", "zyzzyva", "hunter2", "\"q\"", "\"z\""] {
        assert!(!said.contains(typed), "{typed} in\n{said}");
    }
    let ways: std::collections::HashSet<_> = host
        .history()
        .records()
        .map(|record| record.route)
        .collect();
    assert_eq!(ways.len(), 5, "every way in has left a record:\n{said}");
    let letters = |record: &InteractionRecord| match record.step {
        Step::Typing { letters } | Step::Composing { letters } => Some(letters),
        _ => None,
    };
    let counts: Vec<_> = host.history().records().filter_map(letters).collect();
    assert_eq!(counts[0], Some(8), "eight keys are one record");
    let hidden = counts
        .iter()
        .position(Option::is_none)
        .expect("the hidden field");
    assert!(counts[hidden..].iter().all(Option::is_none), "{said}");
}

#[test]
fn a_name_that_a_person_reads_is_not_in_the_history() {
    let mut host = open();
    host.history_mut().arm();
    host.click_at(BO);
    host.click_at(SECOND_CELL_OF_ROME);
    host.click_at(FROM_ANNA);
    let said = all_of(host.history());
    for private in ["Anna", "anna", "Bo", "example.org", "Rome", "Lodz"] {
        assert!(!said.contains(private), "{private} in\n{said}");
    }
    let noted = host.noted();
    let targets: Vec<_> = noted
        .iter()
        .filter(|record| matches!(record.step, Step::Click { .. }))
        .map(|record| record.target.clone().expect("a target"))
        .collect();
    let item = |role, item, column, within| TargetRef {
        part: part(role, ""),
        at: Some(Place { item, column }),
        within: Some(within),
    };
    assert_eq!(
        targets,
        [
            item("option", 2, None, part("listbox", "people")),
            item("gridcell", 2, Some(2), part("grid", "trips")),
            TargetRef {
                part: part("button", ""),
                ..Default::default()
            },
        ]
    );
}

#[test]
fn what_stopped_it_is_said() {
    let mut host = open();
    host.click_at(NOWHERE);
    assert_eq!(host.last_outcome(), Outcome::Rejected(Stop::NothingThere));

    host.pointer_moved(SAVE.0, SAVE.1);
    host.press();
    host.pointer_moved(SLIDE.0, SLIDE.1);
    host.release();
    let let_go = host.noted().pop().unwrap();
    assert_eq!(
        let_go.to_string(),
        "pointer: release on button #save, stopped, let go elsewhere"
    );

    host.pointer_moved(GONE.0, GONE.1);
    host.press();
    host.change(|app| app.without_gone = true);
    host.release();
    assert_eq!(host.last_outcome(), Outcome::Rejected(Stop::Gone));

    for (id, why) in [("off", Stop::Disabled), ("away", Stop::Hidden)] {
        let said = host.ask(A11yAction::Click, id);
        assert!(matches!(said, A11yDispatch::Rejected(_)), "{id}: {said:?}");
        assert_eq!(host.last_outcome(), Outcome::Rejected(why), "{id}");
    }
    host.ask(A11yAction::Expand, "save");
    assert_eq!(host.last_outcome(), Outcome::Rejected(Stop::Unsupported));

    host.change(|app| app.asks = true);
    host.noted();
    host.click_at(SAVE);
    let noted = host.noted();
    assert_eq!(
        noted[0].outcome,
        Outcome::Rejected(Stop::Behind),
        "{}",
        noted[0]
    );
    host.ask(A11yAction::Click, "save");
    assert_eq!(host.last_outcome(), Outcome::Rejected(Stop::Behind));
    assert_eq!(host.s.runner.as_ref().unwrap().state().saved, 0);
}

#[test]
fn a_request_that_is_too_late_says_so() {
    let mut host = open();
    let request = A11yRequest::node(A11yAction::Click, host.find("save"));
    host.refuse_a11y_request(&request, A11yRejection::StaleTarget);
    host.refuse_a11y_request(&request, A11yRejection::Cancelled);
    let outcomes: Vec<_> = host.noted().iter().map(|record| record.outcome).collect();
    assert_eq!(
        outcomes,
        [Outcome::Rejected(Stop::Stale), Outcome::Cancelled]
    );
}

#[test]
fn what_had_to_go_is_counted_and_numbers_go_on() {
    let mut host = open_with(HistoryLimits {
        records: 2,
        ..Default::default()
    });
    for at in [SAVE, NOWHERE, SAVE, NOWHERE] {
        host.click_at(at);
    }
    let numbers: Vec<_> = host
        .history()
        .records()
        .map(|record| record.sequence)
        .collect();
    assert_eq!(numbers, [2, 3]);
    assert_eq!(host.history().evicted(), 2);
}

#[test]
fn a_history_that_is_off_keeps_and_counts_nothing() {
    let mut host = open_with(HistoryLimits::OFF);
    host.click_at(SAVE);
    host.key(&KeyPress::named(crate::NamedKey::Enter));
    assert_eq!(host.s.runner.as_ref().unwrap().state().saved, 2);
    assert_eq!(host.history().records().len(), 0);
    assert_eq!(
        (host.history().evicted(), host.history().left_out()),
        (0, 0)
    );
}

#[test]
fn moves_and_the_letters_of_shortcuts_are_there_only_when_asked_for() {
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    let find = KeyPress::character("f").with_modifiers(ctrl);
    let mut host = open();
    host.pointer_moved(10.0, 10.0);
    host.pointer_moved(12.0, 10.0);
    host.key(&find);
    assert_eq!(host.history().left_out(), 2);
    let noted = host.noted();
    assert_eq!(noted.len(), 1);
    assert_eq!(noted[0].detail, None);
    assert!(!format!("{:?}", noted[0]).contains("\"f\""));

    host.history_mut().arm();
    host.pointer_moved(10.0, 10.0);
    host.pointer_moved(14.0, 10.0);
    host.key(&find);
    host.key(&KeyPress::character("x"));
    let noted = host.noted();
    assert_eq!(noted[0].step, Step::Move { moves: 2 });
    assert_eq!(noted[0].detail.as_ref().unwrap().at, Some((14.0, 10.0)));
    assert_eq!(
        noted[1].detail.as_ref().unwrap().letter.as_deref(),
        Some("f")
    );
    assert_eq!(noted[2].detail, None, "typing keeps its letter to itself");
}

#[test]
fn a_drag_and_a_turn_of_the_wheel_are_one_record_each() {
    let mut host = open();
    host.pointer_moved(SLIDE.0, SLIDE.1);
    host.press();
    for x in 0..5 {
        host.pointer_moved(SLIDE.0 + x as f32, SLIDE.1);
    }
    host.release();
    let steps: Vec<_> = host.noted().iter().map(|record| record.step).collect();
    let primary = PointerButton::Primary;
    assert_eq!(
        steps,
        [
            Step::Press {
                button: primary,
                count: 1
            },
            Step::Drag { moves: 5 },
            Step::Release(primary),
        ]
    );

    let (x, y) = PANE;
    for _ in 0..3 {
        host.s.pending_pointer.push(HostPointer::Wheel {
            x,
            y,
            dx: 0.0,
            dy: 1.0,
            unit: WheelUnit::Lines,
            modifiers: Modifiers::NONE,
        });
    }
    host.drain_pointer();
    let [wheel] = &host.noted()[..] else {
        panic!("three turns are one record");
    };
    assert_eq!(wheel.step, Step::Wheel { turns: 3 });
    assert_eq!(wheel.outcome, Outcome::Handled(By::Scrolling));
    assert_eq!(
        wheel.target.as_ref().unwrap().part.key.as_deref(),
        Some("pane")
    );
}

#[test]
fn a_pointer_that_is_taken_away_leaves_a_record_only_if_it_held_something() {
    let mut host = open();
    host.pointer_moved(SAVE.0, SAVE.1);
    host.cancel_pointer();
    assert_eq!(host.noted().len(), 0);
    host.press();
    host.noted();
    host.cancel_pointer();
    let [record] = &host.noted()[..] else {
        panic!("one record");
    };
    assert_eq!(
        (record.step, record.outcome),
        (Step::Cancel, Outcome::Cancelled)
    );
    assert_eq!(record.target.as_ref().unwrap().part, part("button", "save"));
    host.release();
    assert_eq!(host.noted().len(), 0, "nothing is held any more");
}
