use super::*;
use cambium::{AnyView, GenetCtx, GenetElement, button, el};
use cambium_rootstock::{Hook, Host, HostHooks, HostOptions, HostState, HostWake, Runner};
use genet_scripted_dom::ScriptedDom;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
    sync::Arc,
};
use taproot::{ProbeSnapshot, Scenario};

use crate::Lane;

type View = Box<dyn AnyView<(), (), GenetCtx, GenetElement>>;

fn view(_: &()) -> View {
    let press = |words: &str| button(words, |_: &mut (), _| {});
    let faint = press("Later").attr("class", "faint");
    Box::new(el("main", (press("Save"), faint)).attr("lang", "en"))
}

struct Page;

impl Product for Page {
    type State = ();
    type Logic = fn(&()) -> View;
    type View = View;
    const KIND: &'static str = "conform-test";
    const SURFACE: &'static str = "local";
    const LOG_PREFIX: &'static str = "conform-test";
    fn sheet(&self) -> &str {
        "main { display:block; height:200px; background:#fff; color:#000; } \
         button { display:block; width:80px; height:30px; } .faint { color:#aaa; }"
    }
    fn snapshot(&self, _: &Ctx<'_, Self>, _: usize, _: f32) -> ProbeSnapshot {
        ProbeSnapshot::default()
    }
}

fn lane(script: &str) -> Lane<Page> {
    let scenario = Scenario::parse(script).expect("a script");
    Lane::new(Page, Some(scenario), None, None, Rc::new(Cell::new(0)))
}

/// Runs a script to its end and gives back what failed, and the receipt, which has its other form
/// under `text`.
fn run(script: &str) -> (Vec<String>, serde_json::Value) {
    outcome(lane(script))
}

fn outcome(lane: Lane<Page>) -> (Vec<String>, serde_json::Value) {
    let lane = Rc::new(RefCell::new(lane));
    let mut state: HostState<(), fn(&()) -> View, View> = HostState::new();
    state.shared.sheet = Page.sheet().into();
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    state.runner = Some(Runner::new(dom, view as fn(&()) -> View, ()));
    let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let mut hooks = HostHooks::inert();
    let driving = lane.clone();
    hooks.after_frame = Box::new(move |ctx| driving.borrow_mut().after_frame(ctx));
    let mut host = Host::new(HostOptions::default(), None, hooks, state, wake);
    host.set_surface_size(200.0, 200.0);
    host.relayout(200.0, 200.0);
    for _ in 0..12 {
        host.with_ctx(Hook::AfterFrame);
    }
    let lane = lane.borrow();
    assert!(lane.finished(), "the script came to its end");
    let mut receipt = lane.receipt_value(true, &BTreeMap::new());
    receipt["text"] = lane.text_receipt(true).into();
    let failed = receipt["errors"].as_array().expect("errors").iter();
    let logged = receipt["scenario_log"].as_array().expect("a log").iter();
    let said = |line: &serde_json::Value| line.as_str().expect("a line").to_owned();
    let mut failed: Vec<String> = failed.map(said).collect();
    failed.extend(logged.map(said).filter(|line| line.starts_with("FAIL")));
    (failed, receipt)
}

#[test]
fn a_fault_fails_the_script_unless_it_is_excused() {
    let (failed, receipt) = run("conforms\n");
    let [fault] = &failed[..] else {
        panic!("one fault: {failed:?}");
    };
    assert!(
        fault.starts_with("conforms: contrast: Button \"Later\""),
        "{fault}"
    );
    assert_eq!(
        receipt["conformance"][0]["findings"][0],
        fault["conforms: ".len()..]
    );

    let excused = "waive contrast button \"Later\" because the brand wants it\nconforms\n";
    let (failed, receipt) = run(excused);
    assert!(failed.is_empty(), "{failed:?}");
    let waived = receipt["conformance"][0]["waived"][0]
        .as_str()
        .expect("waived");
    assert!(waived.ends_with(": the brand wants it"), "{waived}");

    // It counts for one check.
    let (failed, _) = run(&format!("{excused}conforms\n"));
    assert_eq!(failed.len(), 1, "{failed:?}");
}

#[test]
fn a_part_is_checked_alone() {
    let (failed, receipt) = run("conforms in button \"Save\"\n");
    assert!(failed.is_empty(), "{failed:?}");
    let step = &receipt["conformance"][0]["step"];
    assert_eq!(step, "conforms in button \"Save\"");
    for (line, why) in [
        ("conforms in button \"Later\"", "contrast: Button \"Later\""),
        ("conforms in main", "contrast: Button \"Later\""),
        ("conforms in button \"Open\"", "nothing fits"),
        ("conforms in button \"Save\" today", "\"today\" is too much"),
    ] {
        let (failed, _) = run(line);
        assert!(
            failed.len() == 1
                && failed[0].contains(&format!("{line}: "))
                && failed[0].contains(why),
            "{line}: {failed:?}"
        );
    }
}

/// Has every picture at once.
struct AtOnce;

impl crate::CaptureBackend for AtOnce {
    fn arm(&mut self, _: &mut Option<cambium_rootstock::CaptureFn>) -> crate::Readback {
        Box::new(|| {
            Some(Ok(cambium_rootstock::Frame {
                width: 2,
                height: 1,
                rgba: vec![0, 0, 0, 255, 255, 255, 255, 255],
            }))
        })
    }
    fn writes_files(&self) -> bool {
        false
    }
}

#[test]
fn a_survey_checks_the_window_at_each_picture_and_fails_nothing() {
    for (surveys, wanted) in [
        (true, vec!["capture start", "capture end"]),
        (false, vec![]),
    ] {
        let mut lane = lane("capture start\ncapture end\n").with_capture_backend(AtOnce);
        lane.conformance.surveys = surveys;
        let (failed, receipt) = outcome(lane);
        assert!(failed.is_empty(), "{failed:?}");
        let text = receipt["text"].as_str().expect("a text");
        let told = text.contains("\ncapture end: contrast: Button \"Later\"");
        assert_eq!(told, surveys, "{text}");
        let checks = receipt["conformance"].as_array().into_iter().flatten();
        let steps: Vec<_> = checks
            .inspect(|check| {
                let found = check["findings"][0].as_str().expect("a fault");
                assert!(found.starts_with("contrast: Button \"Later\""), "{found}");
            })
            .map(|check| check["step"].as_str().expect("a step"))
            .collect();
        assert_eq!(steps, wanted);
    }
}

#[test]
fn a_waiver_has_to_excuse_something() {
    let (failed, _) = run("waive name button \"Save\" because it had none\nconforms\n");
    let unused = "waive name: it excuses nothing (it had none)";
    assert!(failed.iter().any(|line| line == unused), "{failed:?}");
}

#[test]
fn a_waiver_names_a_rule_one_control_and_a_reason() {
    for (line, why) in [
        (
            "waive colour button \"Save\" because so",
            "\"colour\" is no rule",
        ),
        ("waive contrast button \"Save\"", "`because` and a reason"),
        (
            "waive contrast button \"Save\" because ",
            "`because` and a reason",
        ),
        ("waive contrast button because so", "2 fit"),
        ("waive contrast button \"Open\" because so", "nothing fits"),
    ] {
        let (failed, _) = run(line);
        assert!(
            failed.len() == 1 && failed[0].contains(why),
            "{line}: {failed:?}"
        );
    }
}
