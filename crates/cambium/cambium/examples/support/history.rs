//! What was done to a window, as a person reads it.
use std::time::Duration;

use cambium::history::{
    By, History, HistoryLimits, HistoryWords, InteractionRecord, Outcome, PartRef, Place, Request,
    Route, Step, Stop, TargetRef, history_view,
};
use cambium::{GenetCtx, GenetElement, NamedKey, PointerButton, View, el};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom as _;

use super::{CatalogRunner, assert_attr, attr, find_id, find_where, node_text};

pub struct Shown {
    history: History,
}

fn part(role: &'static str, key: Option<&str>) -> PartRef {
    PartRef {
        role: Some(role),
        key: key.map(str::to_owned),
    }
}

impl Default for Shown {
    fn default() -> Self {
        let mut history = History::new(HistoryLimits {
            records: 4,
            ..HistoryLimits::default()
        });
        let click = Step::Click {
            button: PointerButton::Primary,
            count: 1,
        };
        let tab = Step::Key {
            key: NamedKey::Tab,
            modifiers: Default::default(),
            times: 2,
        };
        let on = |role, key| TargetRef {
            part: part(role, Some(key)),
            ..TargetRef::default()
        };
        let third = TargetRef {
            part: part("option", None),
            at: Some(Place {
                item: 3,
                column: None,
            }),
            within: Some(part("listbox", Some("shelves"))),
        };
        let view = Outcome::Handled(By::View);
        let disabled = Outcome::Rejected(Stop::Disabled);
        let letters = Some(12);
        let done = [
            (400, Route::Pointer, click, on("button", "open"), view),
            (
                1_250,
                Route::Keyboard,
                tab,
                on("textbox", "title"),
                Outcome::Handled(By::Focus),
            ),
            (
                2_100,
                Route::Keyboard,
                Step::Typing { letters },
                on("textbox", "title"),
                view,
            ),
            (
                4_800,
                Route::Assistive,
                Step::Ask(Request::Click),
                on("button", "send"),
                disabled,
            ),
            (6_020, Route::Script, click, third, view),
        ];
        for (frame, (at, route, step, target, outcome)) in (1..).zip(done) {
            let mut record = InteractionRecord::new(Duration::from_millis(at), route, step);
            record.took = Duration::from_micros(800);
            record.target = Some(target);
            record.outcome = outcome;
            history.record(record);
            history.presented(frame);
        }
        Self { history }
    }
}

pub fn view(state: &mut Shown) -> impl View<Shown, (), GenetCtx, Element = GenetElement> + use<> {
    let shown = history_view(
        &state.history,
        &HistoryWords::default(),
        |state: &mut Shown, act| {
            state.history.act(act);
        },
    );
    el("div", shown)
        .attr("id", "history-section")
        .attr("class", "catalog-section")
}

fn within(dom: &ScriptedDom, root: NodeId, is: &dyn Fn(&ScriptedDom, NodeId) -> bool) -> NodeId {
    let section = find_id(dom, root, "history-section");
    find_where(dom, section, &is).expect("a part of the history")
}

fn saying(dom: &ScriptedDom, root: NodeId, words: &str) -> NodeId {
    within(dom, root, &|dom, node| node_text(dom, node) == words)
}

/// All the words in a part, one after another.
fn words_in(dom: &ScriptedDom, node: NodeId) -> String {
    let own = dom.text(node).unwrap_or_default().to_owned();
    let inner = dom.dom_children(node).map(|child| words_in(dom, child));
    inner.fold(own, |words, more| words + &more)
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    let title = saying(dom, root, "Interaction history");
    let title = attr(dom, title, "id").expect("an id").to_owned();
    let records = within(dom, root, &|dom, node| {
        attr(dom, node, "role") == Some("group")
    });
    assert_attr(dom, records, cambium::FOCUSABLE_ATTRIBUTE, "true");
    assert_attr(dom, records, "aria-labelledby", &title);
    let said = words_in(dom, records);
    for words in [
        "assistiveask for clickbutton #sendstopped, disabled4",
        "option 3 of listbox #shelves",
        "type 12 letters",
    ] {
        assert!(said.contains(words), "{words} in {said}");
    }
    saying(
        dom,
        root,
        "1 older step is gone. 0 moves and keys were left out.",
    );
}

pub fn run_interactions(runner: &mut CatalogRunner, state: fn(&CatalogRunner) -> &Shown) {
    let root = runner.root();
    let press = |runner: &mut CatalogRunner, words: &str| {
        let button = saying(&runner.dom().borrow(), root, words);
        runner.set_focus(Some(button));
        runner.dispatch_key(cambium::KeyEvent::new(cambium::Key::Named(NamedKey::Enter)));
    };
    let status = |runner: &CatalogRunner| {
        let dom = runner.dom();
        let dom = dom.borrow();
        let is_status = |dom: &ScriptedDom, node| attr(dom, node, "role") == Some("status");
        words_in(&dom, within(&dom, root, &is_status))
    };
    press(runner, "Keep details");
    assert!(state(runner).history.is_armed());
    assert!(status(runner).starts_with("Details are being kept"));
    press(runner, "Stop keeping details");
    assert_eq!(status(runner), "");
    press(runner, "Clear");
    assert_eq!(state(runner).history.records().len(), 0);
    saying(&runner.dom().borrow(), root, "Nothing yet.");
}
