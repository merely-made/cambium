use super::*;
use crate::{A11yAction as Do, A11yDispatch as D, A11yRejection as R};
use accesskit::Action;
use cambium::{ExpandEvent, StepEvent, ValueEvent, on_expand, on_step, on_value};

mod cell_tests;
mod cost_tests;
mod menu_tests;
mod scroll_tests;
mod text_tests;

type Built<S> = Box<dyn AnyView<S, (), GenetCtx, GenetElement>>;
type Make<S> = fn(&S) -> Built<S>;
type Shown<S> = Host<S, Make<S>, Built<S>>;

const SHEET: &str = "main, button, div, section { display:block; } \
    button, div { width:100px; height:30px; } \
    .scroll { width:200px; height:60px; overflow-y:auto; }";

fn host_of<S: 'static>(make: Make<S>, state: S) -> Shown<S> {
    let mut held: HostState<S, Make<S>, Built<S>> = HostState::new();
    held.shared.sheet = SHEET.into();
    held.runner = Some(Runner::new(
        Rc::new(RefCell::new(ScriptedDom::new())),
        make,
        state,
    ));
    let wake = HostWake::new(held.wake_pending.clone(), Arc::new(|| {}));
    let mut host = Host::new(HostOptions::default(), None, HostHooks::inert(), held, wake);
    host.relayout(640.0, 480.0);
    host
}

fn project<S: 'static>(host: &Shown<S>) -> crate::SemanticProjection {
    let runner = host.s.runner.as_ref().unwrap();
    let dom = runner.dom();
    let dom = dom.borrow();
    let view = WindowDom::new(&dom, runner.mount());
    crate::project_semantics(
        &view,
        host.s.layout.as_ref().unwrap(),
        &host.s.shared.leaves,
        &host.s.shared.producers,
        runner.focus().map(|node| view.opaque_id(node)),
    )
}

fn by_id<S: 'static>(host: &Shown<S>, id: &str) -> crate::NodeId {
    let runner = host.s.runner.as_ref().unwrap();
    let dom = runner.dom();
    let dom = dom.borrow();
    let window = WindowDom::new(&dom, runner.mount());
    let name = layout_dom_api::LocalName::from("id");
    let found = window
        .members()
        .map(crate::window_dom::WindowMember::node)
        .find(|node| window.attribute(*node, &Default::default(), &name) == Some(id));
    found.unwrap_or_else(|| panic!("no {id}"))
}

fn published<S: 'static>(host: &Shown<S>, id: &str) -> Option<accesskit::Node> {
    let node = by_id(host, id);
    let runner = host.s.runner.as_ref().unwrap();
    let id = accesskit::NodeId(runner.dom().borrow().opaque_id(node));
    let nodes = project(host).tree.nodes;
    nodes.into_iter().find(|(at, _)| *at == id).map(|(_, n)| n)
}

fn offered<S: 'static>(host: &Shown<S>, id: &str) -> Vec<Action> {
    let Some(node) = published(host, id) else {
        return Vec::new();
    };
    [
        Action::Click,
        Action::Focus,
        Action::Increment,
        Action::Decrement,
        Action::Expand,
        Action::Collapse,
        Action::SetValue,
        Action::ReplaceSelectedText,
        Action::SetTextSelection,
        Action::ScrollIntoView,
        Action::ShowContextMenu,
    ]
    .into_iter()
    .filter(|action| node.supports_action(*action))
    .collect()
}

fn ask<S: 'static>(host: &mut Shown<S>, action: Do, id: &str) -> D {
    let node = by_id(host, id);
    let result = host.apply_a11y_requests(&[A11yRequest::node(action, node)]);
    host.relayout(640.0, 480.0);
    let [result] = result[..] else {
        panic!("one request has one result");
    };
    result
}

#[derive(Default)]
struct Board {
    log: Vec<String>,
    level: f64,
    open: bool,
    panel: bool,
    off: Option<(&'static str, &'static str)>,
}

fn level(state: &Board, id: &str, steps: bool) -> Built<Board> {
    let mut slider = el::<_, Board, ()>("div", ())
        .attr("id", id.to_owned())
        .attr("role", "slider")
        .attr("aria-label", "Level")
        .attr("aria-valuemin", "0")
        .attr("aria-valuemax", "1")
        .attr("aria-valuenow", state.level.to_string())
        .attr("data-cambium-set-value", "true")
        .attr("tabindex", "0");
    if steps {
        slider = slider
            .attr("data-cambium-step", "0.25")
            .attr("data-cambium-page-step", "0.5");
    }
    Box::new(on_value(slider, |s: &mut Board, event: ValueEvent| {
        s.level = event.value;
        s.log.push(format!("value {}", event.value));
    }))
}

fn board_view(state: &Board) -> Built<Board> {
    let mut section = el(
        "section",
        (
            button("Save", |s: &mut Board, _| s.log.push("save".into())).attr("id", "save"),
            el::<_, Board, ()>("div", "Idle")
                .attr("id", "idle")
                .attr("role", "button"),
            level(state, "level", true),
            level(state, "coarse", false),
            on_step(
                el::<_, Board, ()>("div", ())
                    .attr("id", "copies")
                    .attr("role", "spinbutton")
                    .attr("aria-label", "Copies")
                    .attr("aria-valuenow", "2"),
                |s: &mut Board, step: StepEvent| s.log.push(format!("{step:?}")),
            ),
            on_expand(
                el::<_, Board, ()>("div", "Details")
                    .attr("id", "details")
                    .attr("role", "treeitem")
                    .attr("aria-expanded", state.open.to_string()),
                |s: &mut Board, event: ExpandEvent| {
                    s.open = event.expanded;
                    s.log.push(format!("open {}", event.expanded));
                },
            ),
            button("Panel", |s: &mut Board, _| {
                s.panel = !s.panel;
                s.log.push("panel".into());
            })
            .attr("id", "panel")
            .attr("aria-expanded", state.panel.to_string()),
        ),
    );
    if let Some((name, value)) = state.off {
        section = section.attr(name, value);
    }
    Box::new(el(
        "main",
        (
            section,
            el::<_, Board, ()>("div", "Text").attr("id", "text"),
        ),
    ))
}

fn board() -> Shown<Board> {
    host_of(board_view as Make<Board>, Board::default())
}

fn logged(host: &mut Shown<Board>) -> Vec<String> {
    let mut log = Vec::new();
    let runner = host.s.runner.as_mut().unwrap();
    runner.update(|state| log = std::mem::take(&mut state.log));
    log
}

#[test]
fn each_request_reaches_one_handler_and_reports_what_happened() {
    let mut host = board();
    let quiet: &[&str] = &[];
    for (action, id, result, log) in [
        (Do::Focus, "save", D::Handled, quiet),
        (Do::Focus, "save", D::Unchanged, quiet),
        (Do::Click, "save", D::Handled, &["save"][..]),
        (Do::Click, "idle", D::Unhandled, quiet),
        (Do::Increment, "copies", D::Handled, &["Increment"]),
        (Do::Decrement, "copies", D::Handled, &["Decrement"]),
        (Do::SetValue(0.5), "level", D::Handled, &["value 0.5"]),
        (Do::Increment, "level", D::Handled, &["value 0.75"]),
        (Do::Increment, "level", D::Handled, &["value 1"]),
        (Do::Increment, "level", D::Unchanged, quiet),
        (Do::Decrement, "level", D::Handled, &["value 0.75"]),
        (Do::Collapse, "details", D::Unchanged, quiet),
        (Do::Expand, "details", D::Handled, &["open true"]),
        (Do::Expand, "details", D::Unchanged, quiet),
        (Do::Collapse, "details", D::Handled, &["open false"]),
        (Do::Click, "details", D::Handled, &["open true"]),
        (Do::Click, "details", D::Handled, &["open false"]),
        (Do::Expand, "panel", D::Handled, &["panel"]),
        (Do::Expand, "panel", D::Unchanged, quiet),
        (Do::Collapse, "panel", D::Handled, &["panel"]),
    ] {
        let said = ask(&mut host, action.clone(), id);
        assert_eq!(said, result, "{action:?} on {id}");
        assert_eq!(logged(&mut host), log, "{action:?} on {id}");
    }
}

#[test]
fn an_action_is_offered_only_where_it_has_somewhere_to_go() {
    use Action::{Click, Collapse, Decrement, Expand, Focus, Increment, ScrollIntoView, SetValue};
    let mut host = board();
    for (id, actions) in [
        ("save", &[Click, Focus, ScrollIntoView][..]),
        ("text", &[ScrollIntoView]),
        ("details", &[Click, Expand, ScrollIntoView]),
        ("panel", &[Click, Focus, Expand, ScrollIntoView]),
        ("coarse", &[Focus, SetValue, ScrollIntoView]),
        (
            "level",
            &[Focus, Increment, Decrement, SetValue, ScrollIntoView],
        ),
        ("copies", &[Click, Increment, Decrement, ScrollIntoView]),
    ] {
        assert_eq!(offered(&host, id), actions, "{id}");
    }
    for (action, id) in [
        (Do::Click, "text"),
        (Do::Focus, "text"),
        (Do::Increment, "coarse"),
        (Do::Expand, "save"),
        (Do::SetValue(1.0), "save"),
        (Do::SetText("a".into()), "level"),
        (Do::ShowContextMenu, "save"),
    ] {
        let said = ask(&mut host, action.clone(), id);
        assert_eq!(said, D::Rejected(R::Unsupported), "{action:?}");
    }
    assert!(logged(&mut host).is_empty());
    ask(&mut host, Do::Expand, "details");
    assert_eq!(offered(&host, "details"), [Click, Collapse, ScrollIntoView]);
}

#[test]
fn steps_are_published_beside_the_value() {
    let node = published(&board(), "level").unwrap();
    assert_eq!(node.numeric_value_step(), Some(0.25));
    assert_eq!(node.numeric_value_jump(), Some(0.5));
}

#[test]
fn a_blocked_target_is_refused_before_any_handler() {
    for off in [
        ("hidden", ""),
        ("inert", ""),
        ("aria-hidden", "true"),
        ("aria-disabled", "true"),
    ] {
        let mut host = board();
        let runner = host.s.runner.as_mut().unwrap();
        runner.update(|state| state.off = Some(off));
        host.relayout(640.0, 480.0);
        for (action, id) in [
            (Do::Click, "save"),
            (Do::Focus, "save"),
            (Do::Increment, "copies"),
            (Do::Increment, "level"),
            (Do::SetValue(0.5), "level"),
            (Do::Expand, "details"),
            (Do::Expand, "panel"),
        ] {
            let said = ask(&mut host, action.clone(), id);
            assert!(
                matches!(said, D::Rejected(_)),
                "{off:?}: {action:?} on {id} {said:?}"
            );
        }
        assert!(logged(&mut host).is_empty(), "{off:?}");
    }
}
