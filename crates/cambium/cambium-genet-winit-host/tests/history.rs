//! An app that shows a person what was done to its own window.
use cambium::history::{By, History, HistoryAct, HistoryWords, Outcome, Route, history_view};
use cambium::{AnyView, GenetCtx, GenetElement};
use cambium_genet_winit_host::{Harness, HostHooks, Init, inert_hooks};
use taproot::Selector;

#[derive(Default)]
struct App {
    shown: History,
    asked: Option<HistoryAct>,
    copies: usize,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Logic = fn(&App) -> Child;

fn view(app: &App) -> Child {
    let words = HistoryWords::default();
    Box::new(history_view(&app.shown, &words, |app: &mut App, act| {
        app.asked = Some(act);
    }))
}

fn harness() -> Harness<App, Logic, Child> {
    let hooks: HostHooks<App, Logic, Child> = HostHooks {
        after_frame: Box::new(|ctx| {
            if let Some(act) = ctx.runner.state().asked {
                ctx.history.act(act);
                ctx.runner.update(|app| app.asked = None);
            }
            if ctx.history.revision() != ctx.runner.state().shown.revision() {
                let shown = ctx.history.clone();
                ctx.runner.update(|app| {
                    app.shown = shown;
                    app.copies += 1;
                });
            }
        }),
        ..inert_hooks()
    };
    let init = Init {
        state: App::default(),
        logic: view as Logic,
        sheet: cambium::CONTROLS_CSS.into(),
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let mut harness = Harness::with_hooks(init, hooks);
    harness.layout_at(900.0, 600.0);
    harness
}

fn frame(harness: &mut Harness<App, Logic, Child>) {
    harness.relayout();
    harness.after_frame();
    harness.relayout();
}

fn click(harness: &mut Harness<App, Logic, Child>, name: &str) {
    assert!(
        harness.click_on(&Selector::role("button").containing(name)),
        "{name}"
    );
}

#[test]
fn a_window_shows_its_own_history_and_comes_to_rest() {
    let mut harness = harness();
    frame(&mut harness);
    click(&mut harness, "Keep details");
    frame(&mut harness);
    let shown = &harness.state().shown;
    assert!(shown.is_armed());
    let record = shown.records().next_back().expect("the click");
    assert_eq!(record.route, Route::Pointer);
    assert_eq!(record.outcome, Outcome::Handled(By::View));

    let copies = harness.state().copies;
    for _ in 0..3 {
        frame(&mut harness);
    }
    assert_eq!(harness.state().copies, copies, "a copy is not a change");

    click(&mut harness, "Clear");
    frame(&mut harness);
    let left: Vec<_> = harness
        .history()
        .records()
        .map(ToString::to_string)
        .collect();
    assert_eq!(left, [""; 0], "it is cleared once the click has its record");
}
