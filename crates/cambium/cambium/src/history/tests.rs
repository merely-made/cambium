use super::*;
use crate::{CompositionEvent, Key, KeyEvent};

const CLICK: Step = Step::Click {
    button: PointerButton::Primary,
    count: 1,
};
const PRESS: Step = Step::Press {
    button: PointerButton::Primary,
    count: 1,
};

fn at(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn on(key: &str) -> Option<TargetRef> {
    Some(TargetRef {
        part: PartRef {
            role: Some("button"),
            key: Some(key.into()),
        },
        ..Default::default()
    })
}

fn said(at_millis: u64, step: Step, outcome: Outcome) -> InteractionRecord {
    InteractionRecord {
        target: on("save"),
        outcome,
        took: at(1),
        ..InteractionRecord::new(at(at_millis), Route::Pointer, step)
    }
}

fn steps(history: &History) -> Vec<Step> {
    history.records().map(|record| record.step).collect()
}

fn typed(history: &mut History, at_millis: u64, letters: Option<u32>) {
    history.record(said(
        at_millis,
        Step::Typing { letters },
        Outcome::Handled(By::View),
    ));
}

#[test]
fn a_press_belongs_to_its_click_unless_something_answered_it() {
    let mut history = History::new(HistoryLimits::default());
    history.record(said(0, PRESS, Outcome::Handled(By::Focus)));
    history.record(said(90, CLICK, Outcome::Handled(By::View)));
    assert_eq!(steps(&history), [CLICK]);
    let record = history.records().next().unwrap();
    assert_eq!(record.outcome, Outcome::Handled(By::View));
    assert_eq!((record.since_start, record.until), (at(0), at(90)));
    assert_eq!(record.took, at(2));

    history.record(said(200, PRESS, Outcome::Handled(By::View)));
    history.record(said(210, CLICK, Outcome::Handled(By::View)));
    assert_eq!(steps(&history), [CLICK, PRESS, CLICK]);
}

#[test]
fn a_click_that_nothing_took_still_says_that_its_press_moved_the_focus() {
    let mut history = History::new(HistoryLimits::default());
    history.record(said(0, PRESS, Outcome::Handled(By::Focus)));
    history.record(said(90, CLICK, Outcome::Unhandled));
    assert_eq!(steps(&history), [CLICK]);
    let outcome = history.records().next().unwrap().outcome;
    assert_eq!(outcome, Outcome::Handled(By::Focus));
}

#[test]
fn steps_join_only_on_the_same_target_by_the_same_route() {
    let mut history = History::new(HistoryLimits::default());
    let key = Step::Key {
        key: NamedKey::ArrowDown,
        modifiers: Modifiers::default(),
        times: 1,
    };
    let done = Outcome::Handled(By::View);
    history.record(said(0, key, done));
    history.record(said(10, key, done));
    history.record(InteractionRecord {
        target: on("open"),
        ..said(20, key, done)
    });
    history.record(InteractionRecord {
        target: on("open"),
        route: Route::Script,
        ..said(30, key, done)
    });
    let times = steps(&history).into_iter().map(|step| match step {
        Step::Key { times, .. } => times,
        _ => 0,
    });
    assert_eq!(times.collect::<Vec<_>>(), [2, 1, 1]);
}

#[test]
fn a_secret_field_shows_neither_how_much_was_typed_nor_for_how_long() {
    let mut history = History::new(HistoryLimits::default());
    for moment in 0..12 {
        typed(&mut history, moment * 100, None);
    }
    let records: Vec<_> = history.records().collect();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].step, Step::Typing { letters: None });
    assert_eq!((records[0].until, records[0].took), (at(0), at(1)));

    let mut open = History::new(HistoryLimits::default());
    typed(&mut open, 0, Some(3));
    typed(&mut open, 100, Some(4));
    assert_eq!(steps(&open), [Step::Typing { letters: Some(7) }]);
    assert_eq!(open.records().next().unwrap().until, at(100));
}

#[test]
fn what_had_to_go_is_counted() {
    let mut history = History::new(HistoryLimits {
        records: 3,
        seconds: 10,
        ..HistoryLimits::default()
    });
    for turn in 0..5 {
        history.record(InteractionRecord {
            target: on(&format!("row-{turn}")),
            ..said(turn * 1_000, CLICK, Outcome::Unhandled)
        });
    }
    let numbers = |history: &History| -> Vec<u64> {
        history.records().map(|record| record.sequence).collect()
    };
    assert_eq!((numbers(&history), history.evicted()), (vec![2, 3, 4], 2));

    history.expire(at(13_500));
    assert_eq!((numbers(&history), history.evicted()), (vec![4], 4));

    history.leave_out();
    assert_eq!(history.left_out(), 1);
    history.clear();
    assert_eq!(
        (
            history.records().len(),
            history.evicted(),
            history.left_out()
        ),
        (0, 0, 0)
    );
    history.record(said(14_000, CLICK, Outcome::Unhandled));
    assert_eq!(numbers(&history), [5]);
}

#[test]
fn zero_turns_it_off() {
    for limits in [
        HistoryLimits {
            records: 0,
            ..Default::default()
        },
        HistoryLimits {
            seconds: 0,
            ..Default::default()
        },
        HistoryLimits::OFF,
    ] {
        let mut history = History::new(HistoryLimits::default());
        history.record(said(0, CLICK, Outcome::Unhandled));
        history.set_limits(limits);
        assert_eq!(
            (history.is_on(), history.records().len(), history.evicted()),
            (false, 0, 1)
        );
        history.record(said(1, CLICK, Outcome::Unhandled));
        assert_eq!(history.records().len(), 0);
    }
}

#[test]
fn a_frame_belongs_to_what_was_done_since_the_last_one() {
    let mut history = History::new(HistoryLimits::default());
    history.record(said(0, PRESS, Outcome::Handled(By::View)));
    history.presented(7);
    history.record(said(10, CLICK, Outcome::Handled(By::View)));
    history.record(said(20, Step::Cancel, Outcome::Cancelled));
    let frames = |history: &History| -> Vec<Option<u64>> {
        history.records().map(|record| record.frame).collect()
    };
    assert_eq!(frames(&history), [Some(7), None, None]);
    history.presented(9);
    assert_eq!(frames(&history), [Some(7), Some(9), Some(9)]);
}

#[test]
fn a_key_is_typing_or_a_command_by_what_it_goes_into() {
    let key = |key, held: &str| {
        let has = |name| held.contains(name);
        KeyEvent::with_mods(
            key,
            Modifiers {
                shift: has("shift"),
                ctrl: has("ctrl"),
                alt: has("alt"),
                meta: has("meta"),
            },
        )
    };
    let letter = |text: &str| Key::Character(text.into());
    let kind = |event: &KeyEvent, into| match Step::of_key(event, into) {
        Some(Step::Typing { letters }) => format!("type {letters:?}"),
        Some(Step::Key { key, .. }) => format!("{key:?}"),
        Some(Step::Shortcut { .. }) => "shortcut".into(),
        Some(Step::Clipboard(command)) => format!("{command:?}"),
        other => format!("{other:?}"),
    };
    let nothing = TypedInto::Nothing;
    let field = TypedInto::Field;
    let secret = TypedInto::Secret;
    let space = Key::Named(NamedKey::Space);
    let enter = Key::Named(NamedKey::Enter);
    let back = Key::Named(NamedKey::Backspace);
    for (event, into, expected) in [
        (key(letter("a"), ""), field, "type Some(1)"),
        (key(letter("a"), ""), secret, "type None"),
        (key(letter("a"), ""), nothing, "type Some(1)"),
        (key(letter("k"), "ctrl"), field, "shortcut"),
        (key(letter("k"), "ctrl"), secret, "shortcut"),
        (key(letter("k"), "alt"), nothing, "shortcut"),
        (key(letter("å"), "alt"), field, "type Some(1)"),
        (key(letter("€"), "ctrl alt"), field, "type Some(1)"),
        (key(letter("€"), "ctrl alt"), secret, "type None"),
        (key(space.clone(), ""), field, "type Some(1)"),
        (key(space.clone(), ""), secret, "type None"),
        (key(space, ""), nothing, "Space"),
        (key(enter.clone(), ""), field, "Enter"),
        (key(enter, ""), secret, "Enter"),
        (key(back.clone(), ""), field, "Backspace"),
        (key(back, ""), secret, "type None"),
        (key(letter("v"), "ctrl"), field, "Paste"),
        (key(letter("v"), "ctrl"), nothing, "shortcut"),
        (key(Key::Named(NamedKey::Other), ""), nothing, "None"),
    ] {
        assert_eq!(kind(&event, into), expected, "{event:?} into {into:?}");
    }
    let command = key(letter("k"), "ctrl");
    assert_eq!(Step::letter_of(&command, field).as_deref(), Some("k"));
    assert_eq!(Step::letter_of(&key(letter("k"), ""), field), None);
}

#[test]
fn an_input_method_counts_letters_and_never_says_them() {
    let composed = |text: &str| CompositionEvent::Preedit {
        text: text.into(),
        selection: None,
    };
    let mut history = History::new(HistoryLimits::default());
    for (moment, said_now) in [
        composed("n"),
        composed("に"),
        composed("にほ"),
        CompositionEvent::Commit("日本".into()),
        composed("g"),
        CompositionEvent::Commit("語".into()),
    ]
    .iter()
    .enumerate()
    {
        let step = Step::of_composition(said_now, TypedInto::Field).unwrap();
        history.record(InteractionRecord {
            route: Route::Composition,
            ..said(moment as u64, step, Outcome::Handled(By::View))
        });
    }
    assert_eq!(steps(&history), [Step::Typing { letters: Some(3) }]);
    let text = format!("{history:?}");
    assert!(!text.contains('日') && !text.contains('に'), "{text}");
    let hidden = Step::of_composition(&composed("geheim"), TypedInto::Secret);
    assert_eq!(hidden, Some(Step::Composing { letters: None }));
    assert_eq!(
        Step::of_composition(&CompositionEvent::Enabled, TypedInto::Field),
        None
    );
}

#[test]
fn a_record_reads_as_one_line() {
    let option = TargetRef {
        part: PartRef {
            role: Some("option"),
            key: None,
        },
        at: Some(Place {
            item: 3,
            column: None,
        }),
        within: Some(PartRef {
            role: Some("listbox"),
            key: Some("fonts".into()),
        }),
    };
    let key = Step::Key {
        key: NamedKey::ArrowDown,
        modifiers: Modifiers {
            shift: true,
            ..Default::default()
        },
        times: 4,
    };
    for (record, expected) in [
        (
            said(0, CLICK, Outcome::Handled(By::View)),
            "pointer: click on button #save, handled by the view",
        ),
        (
            InteractionRecord {
                route: Route::Keyboard,
                target: Some(option),
                ..said(0, key, Outcome::Unchanged)
            },
            "keyboard: Shift+ArrowDown x4 on option 3 of listbox #fonts, nothing changed",
        ),
        (
            InteractionRecord {
                route: Route::Assistive,
                ..said(
                    0,
                    Step::Ask(Request::Click),
                    Outcome::Rejected(Stop::Disabled),
                )
            },
            "assistive: ask for click on button #save, stopped, disabled",
        ),
    ] {
        assert_eq!(record.to_string(), expected);
    }
}
