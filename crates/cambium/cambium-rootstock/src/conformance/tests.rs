use std::sync::Arc;

use cambium::{
    AnyView, El, Focusable, GenetCtx, GenetElement, OnClick, PointerClick, TextInput, button, el,
    focusable, text_field_typed,
};

use super::*;
use crate::{HostHooks, HostOptions, HostState, HostWake, Runner, ScriptedDom};

type Built = Box<dyn AnyView<TextInput, (), GenetCtx, GenetElement>>;
type Make = fn(&TextInput) -> Built;
type Shown = Host<TextInput, Make, Built>;

const SHEET: &str = "main { display:block; background:#fff; color:#000; height:400px; } \
    button, div, [role=textbox] { display:block; width:100px; height:30px; } \
    [role=textbox] { border:1px solid #333; } \
    .faint { color:#999; } .small { width:12px; height:12px; font-size:8px; } \
    .bare { border:0; } .gone { display:none; } \
    .lid { position:absolute; left:0; top:0; width:300px; height:200px; } \
    .shut { background:#eee; } .box { border:2px solid #333; } \
    .picture { background:linear-gradient(#fff, #eee); }";

fn host_of(make: Make) -> Shown {
    let mut held: HostState<TextInput, Make, Built> = HostState::new();
    held.shared.sheet = SHEET.into();
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    held.runner = Some(Runner::new(dom, make, TextInput::new("Ada")));
    let wake = HostWake::new(held.wake_pending.clone(), Arc::new(|| {}));
    Host::new(HostOptions::default(), None, HostHooks::inert(), held, wake)
}

fn report(make: Make, waivers: &[Waiver]) -> Report {
    let mut host = host_of(make);
    assert!(host.conformance(&[]).is_none(), "nothing is laid out yet");
    host.relayout(640.0, 480.0);
    host.conformance(waivers).expect("laid out")
}

fn found(make: Make) -> Vec<String> {
    let findings = report(make, &[]).findings;
    findings.iter().map(ToString::to_string).collect()
}

fn page(holds: impl meristem::ViewSequence<TextInput, (), GenetCtx, GenetElement>) -> Built {
    Box::new(el("main", holds).attr("lang", "en"))
}

type Pressed = fn(&mut TextInput, PointerClick);

fn press(words: &str) -> Focusable<OnClick<El<String, TextInput, ()>, TextInput, (), Pressed>> {
    button(words, (|_, _| {}) as Pressed)
}

#[test]
fn a_window_in_order_has_no_findings() {
    let report = report(
        |_| {
            page((
                press("Save"),
                el::<_, TextInput, ()>("h1", "Notes"),
                text_field_typed(&TextInput::new("Ada")).attr("aria-label", "Name"),
            ))
        },
        &[],
    );
    assert_eq!(
        report.to_string(),
        "not checked, or only in part: focus-visible\n"
    );
}

#[test]
fn each_fact_is_found_where_it_is() {
    let cases: [(Make, &[&str]); 10] = [
        (
            |_| page(press("Save").attr("class", "faint")),
            &["contrast"],
        ),
        (
            |_| {
                page((
                    press("A").attr("class", "small"),
                    press("B").attr("class", "small"),
                ))
            },
            &["target-size", "target-size"],
        ),
        (
            |_| {
                page((
                    press("Save"),
                    el::<_, TextInput, ()>("div", ()).attr("class", "lid shut"),
                ))
            },
            &["focus-covered"],
        ),
        // It can be seen through.
        (
            |_| {
                page((
                    press("Save"),
                    el::<_, TextInput, ()>("div", ()).attr("class", "lid"),
                ))
            },
            &[],
        ),
        (
            |_| {
                page(focusable(
                    el::<_, TextInput, ()>("div", "Save").attr("role", "button"),
                ))
            },
            &["route"],
        ),
        (
            |_| page(press("Save").attr("aria-controls", "nothing")),
            &["reference"],
        ),
        (
            |_| page(press("Done").attr("aria-label", "Close")),
            &["label-in-name"],
        ),
        (
            |_| {
                let field = text_field_typed(&TextInput::new(""));
                page(field.attr("aria-label", "Name").attr("class", "bare"))
            },
            &["contrast"],
        ),
        (|_| page(press("Save").attr("class", "gone")), &["focus"]),
        (
            |_| {
                let toggle = el::<_, TextInput, ()>("div", "On").attr("role", "checkbox");
                page(focusable(toggle.attr("class", "box")))
            },
            &["required-state", "route"],
        ),
    ];
    let mut wrong = Vec::new();
    for (at, (make, wanted)) in cases.into_iter().enumerate() {
        let found = found(make);
        let rules: Vec<&str> = found
            .iter()
            .filter_map(|line| line.split(':').next())
            .collect();
        if !wanted.iter().all(|rule| rules.contains(rule)) || rules.len() != wanted.len() {
            wrong.push(format!("{at}: wanted {wanted:?}, found {found:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn words_over_a_picture_are_named_as_unmeasured() {
    let report = report(|_| page(press("Save").attr("class", "picture")), &[]);
    assert!(report.findings.is_empty(), "{report}");
    assert!(report.unchecked.contains(&Rule::Contrast));
}

#[test]
fn a_check_that_was_asked_for_waits_for_the_first_layout() {
    let mut host = host_of(|_| page(press("Save")));
    let receipt = ConformanceReceipt::default();
    host.s.pending_checks.push(QueuedCheck {
        waivers: Vec::new(),
        receipt: receipt.clone(),
    });
    host.drain_pointer();
    assert!(receipt.take().is_none());
    host.relayout(640.0, 480.0);
    host.drain_pointer();
    assert!(receipt.take().is_some());
    assert!(receipt.take().is_none());
}
