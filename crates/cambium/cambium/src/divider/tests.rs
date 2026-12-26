use std::{cell::RefCell, rc::Rc};

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;

use super::*;
use crate::{
    AnyView, DomHandle, GenetAppRunner, HoverPhase, Key, Modifiers, PointerPhase, part, with_ids,
};

struct Panes {
    line: Divider,
    heard: Vec<f32>,
}

type PanesView = Box<dyn AnyView<Panes, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<Panes, fn(&Panes) -> PanesView, PanesView, ()>;

fn line() -> Divider {
    Divider {
        orientation: Orientation::Vertical,
        share: 0.5,
        least: 0.05,
        steps: (0.01, 0.1),
        between: Between::ALONE,
        label: "Notes".into(),
        controls: part("first"),
        class: "line",
        attrs: vec![("data-line", "0".into())],
    }
}

fn mounted(line: Divider) -> (Runner, NodeId) {
    fn view(panes: &Panes) -> PanesView {
        let first = el("div", ()).attr("id", part("first"));
        let line = divider(panes.line.clone(), |panes: &mut Panes, Share(share)| {
            panes.line.share = share;
            panes.heard.push(share);
        });
        Box::new(with_ids(el("div", (first, line, el("div", ())))))
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let heard = Vec::new();
    let runner = Runner::new(dom, view, Panes { line, heard });
    let line = runner
        .dom()
        .borrow()
        .first_with_class(runner.root(), "line");
    (runner, line.expect("a line"))
}

fn says(runner: &Runner, node: NodeId, name: &str) -> Option<String> {
    let dom = runner.dom();
    let dom = dom.borrow();
    let says = dom.attribute(node, &Default::default(), &name.into());
    says.map(str::to_owned)
}

/// The pointer at a place of a split that is 1010 long, over a line that is 10 thick.
fn pointer(phase: PointerPhase, along: f32, on_line: f32) -> PointerEvent {
    let area = PointerArea {
        local: (along, 50.0),
        size: (1010.0, 100.0),
    };
    PointerEvent::new(phase, (on_line, 50.0), (10.0, 100.0)).with_area(Some(area))
}

fn hover(along: f32) -> HoverEvent {
    let area = PointerArea {
        local: (along, 50.0),
        size: (1010.0, 100.0),
    };
    HoverEvent::new(HoverPhase::Move, (0.0, 0.0), (10.0, 100.0)).with_area(Some(area))
}

fn press(runner: &mut Runner, line: NodeId, along: f32, on_line: f32) {
    runner.dispatch_pointer_down(line, pointer(PointerPhase::Down, along, on_line));
    runner.dispatch_pointer_up(pointer(PointerPhase::Up, along, on_line));
}

#[test]
fn keys_do_what_the_window_splitter_pattern_says() {
    use NamedKey::*;
    let upright = line();
    let level = Divider {
        orientation: Orientation::Horizontal,
        ..line()
    };
    let folded = Divider {
        share: 0.05,
        ..line()
    };
    let shifted = |key| {
        (
            key,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        )
    };
    let plain = |key| (key, Modifiers::default());
    let table: [(&Divider, Vec<(NamedKey, Modifiers)>, f32); 11] = [
        (&upright, vec![plain(ArrowRight), plain(ArrowRight)], 0.52),
        (&upright, vec![plain(ArrowLeft)], 0.49),
        (&upright, vec![shifted(ArrowLeft)], 0.4),
        (
            &upright,
            vec![shifted(ArrowRight), shifted(ArrowRight)],
            0.7,
        ),
        (&upright, vec![plain(Home)], 0.05),
        (&upright, vec![plain(End), plain(ArrowRight)], 0.95),
        (&upright, vec![plain(Enter)], 0.05),
        (
            &upright,
            vec![plain(ArrowRight), plain(Enter), plain(Enter)],
            0.51,
        ),
        (&folded, vec![plain(Enter)], 0.5),
        (&level, vec![plain(ArrowDown)], 0.51),
        (&level, vec![plain(ArrowUp), shifted(ArrowUp)], 0.39),
    ];
    for (line, keys, share) in table {
        let (mut runner, node) = mounted(line.clone());
        runner.set_focus(Some(node));
        for (key, mods) in &keys {
            let event = KeyEvent::with_mods(Key::Named(*key), *mods);
            runner.dispatch_key(event.clone());
            assert!(event.prop.default_prevented(), "{key:?} is the line's");
        }
        assert_eq!(runner.state().line.share, share, "{keys:?}");
    }
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    for (line, key, mods) in [
        (&upright, ArrowUp, Modifiers::default()),
        (&upright, Escape, Modifiers::default()),
        (&upright, Tab, Modifiers::default()),
        (&upright, ArrowLeft, ctrl),
        (&level, ArrowRight, Modifiers::default()),
    ] {
        let (mut runner, node) = mounted(line.clone());
        runner.set_focus(Some(node));
        let event = KeyEvent::with_mods(Key::Named(key), mods);
        runner.dispatch_key(event.clone());
        assert!(!event.prop.default_prevented(), "{key:?} is not the line's");
        assert_eq!(runner.state().heard, [0.0; 0], "{key:?}");
    }
}

#[test]
fn it_says_what_the_window_splitter_pattern_asks_for() {
    let (runner, node) = mounted(Divider {
        share: 0.354,
        ..line()
    });
    let first = runner.dom().borrow().dom_children(runner.root()).next();
    let first = says(&runner, first.expect("the first pane"), "id");
    assert!(first.is_some());
    for (name, value) in [
        ("role", "separator"),
        ("aria-orientation", "vertical"),
        ("aria-label", "Notes"),
        ("aria-valuemin", "5"),
        ("aria-valuemax", "95"),
        ("aria-valuenow", "35"),
        ("aria-valuetext", "35%"),
        ("tabindex", "0"),
        ("data-line", "0"),
    ] {
        assert_eq!(says(&runner, node, name).as_deref(), Some(value), "{name}");
    }
    assert_eq!(says(&runner, node, "aria-controls"), first);
}

#[test]
fn assistive_technology_sets_its_value_in_percent() {
    let (mut runner, node) = mounted(line());
    for (value, share) in [(30.0, 0.3), (0.0, 0.05), (400.0, 0.95)] {
        runner.dispatch_value(node, ValueEvent { value });
        assert!(runner.outcome().was_taken());
        assert_eq!(runner.state().line.share, share);
    }
}

#[test]
fn a_drag_keeps_the_line_under_the_pointer() {
    let (mut runner, node) = mounted(line());
    // The line starts at 500 and is taken 4 further on.
    runner.dispatch_pointer_down(node, pointer(PointerPhase::Down, 504.0, 4.0));
    assert_eq!(runner.state().heard, [0.0; 0], "a press moves nothing");
    // The place on the line says nothing: it is only as new as the last frame.
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, 604.0, 104.0));
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, 654.0, 154.0));
    assert!(says(&runner, node, "data-cambium-held").is_some());
    runner.dispatch_pointer_up(pointer(PointerPhase::Up, 654.0, 4.0));
    assert_eq!(runner.state().heard, [0.6, 0.65]);
    assert_eq!(says(&runner, node, "data-cambium-held"), None);
    runner.dispatch_hover(node, hover(900.0));
    assert_eq!(
        runner.state().heard,
        [0.6, 0.65],
        "nothing holds it any more"
    );
}

#[test]
fn two_presses_move_it_as_a_drag_does() {
    let (mut runner, node) = mounted(line());
    press(&mut runner, node, 504.0, 4.0);
    assert!(says(&runner, node, "data-cambium-held").is_some());
    let cover = runner.dom().borrow().first_with_class(node, "carry-cover");
    let cover = cover.expect("the next press comes to the line wherever it is made");
    runner.dispatch_hover(node, hover(554.0));
    assert_eq!(runner.state().heard, [0.55]);
    press(&mut runner, cover, 304.0, 0.0);
    assert_eq!(runner.state().heard, [0.55, 0.3]);
    let dom = runner.dom();
    assert_eq!(dom.borrow().first_with_class(node, "carry-cover"), None);
}

#[test]
fn it_goes_back_when_the_move_is_called_off() {
    let escape = || KeyEvent::new(Key::Named(NamedKey::Escape));
    let (mut runner, node) = mounted(line());
    runner.set_focus(Some(node));
    runner.dispatch_pointer_down(node, pointer(PointerPhase::Down, 504.0, 4.0));
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, 604.0, 104.0));
    runner.dispatch_pointer_cancel(pointer(PointerPhase::Cancel, 604.0, 104.0));
    assert_eq!(runner.state().heard, [0.6, 0.5]);

    runner.dispatch_pointer_down(node, pointer(PointerPhase::Down, 504.0, 4.0));
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, 704.0, 204.0));
    runner.dispatch_key(escape());
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, 804.0, 304.0));
    runner.dispatch_pointer_up(pointer(PointerPhase::Up, 804.0, 304.0));
    assert_eq!(runner.state().heard, [0.6, 0.5, 0.7, 0.5]);

    press(&mut runner, node, 504.0, 4.0);
    runner.dispatch_hover(node, hover(804.0));
    runner.dispatch_key(escape());
    runner.dispatch_hover(node, hover(904.0));
    assert_eq!(runner.state().line.share, 0.5);
}

#[test]
fn it_stays_where_it_is_when_the_focus_leaves() {
    let (mut runner, node) = mounted(line());
    runner.set_focus(Some(node));
    press(&mut runner, node, 504.0, 4.0);
    runner.dispatch_hover(node, hover(554.0));
    runner.set_focus(None);
    runner.dispatch_hover(node, hover(904.0));
    assert_eq!(runner.state().heard, [0.55]);
    assert_eq!(says(&runner, node, "data-cambium-held"), None);
}

#[test]
fn a_line_among_others_counts_only_the_room_of_its_two() {
    // A rail of 40 and three panes on 1060, with lines of 10 between them. This is the line
    // between the first two panes, which have half of the room.
    let between = Between {
        fixed: (40.0, 40.0),
        lines: (1, 3),
        parts: (0.0, 0.5, 1.0),
    };
    let room = 1060.0 - 40.0 - 30.0;
    let start = 40.0 + 10.0;
    for (place, share) in [
        (start, 0.0),
        (start + room * 0.25, 0.5),
        (start + room * 0.5, 1.0),
    ] {
        let found = between.share_at(place, 10.0, 1060.0).expect("a share");
        assert!((found - share).abs() < 1e-5, "{place}: {found} for {share}");
    }
    // Parts that make half a whole take only half of the room.
    let between = Between {
        parts: (0.0, 0.5, 0.5),
        ..Between::ALONE
    };
    assert_eq!(between.share_at(125.0, 10.0, 510.0), Some(0.5));
    assert_eq!(
        Between {
            parts: (0.0, 0.0, 1.0),
            ..Between::ALONE
        }
        .share_at(5.0, 0.0, 0.0),
        None
    );
}
