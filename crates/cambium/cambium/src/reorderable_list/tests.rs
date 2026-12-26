use std::{cell::RefCell, rc::Rc};

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

use super::*;
use crate::{
    AnyView, DomHandle, GenetAppRunner, HoverPhase, Modifiers, PointerPhase, button, lens,
    map_action,
};

#[derive(Default)]
struct App {
    order: Vec<&'static str>,
    reorder: ReorderState<&'static str>,
    moves: Vec<ReorderMove<&'static str>>,
}

type AppView = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;

fn items(order: &[&'static str]) -> Vec<ReorderItem<&'static str>> {
    order
        .iter()
        .map(|id| {
            let label = match *id {
                "a" => "Alpha",
                "b" => "Bravo",
                _ => "Charlie",
            };
            ReorderItem::new(*id, label)
        })
        .collect()
}

fn app_view(state: &App) -> AppView {
    let items = items(&state.order);
    Box::new(map_action(
        lens(
            move |reorder: &mut ReorderState<&'static str>| reorderable_list(reorder, &items),
            |app: &mut App| &mut app.reorder,
        ),
        |app: &mut App, movement: ReorderMove<&'static str>| {
            let from = app
                .order
                .iter()
                .position(|id| *id == movement.id)
                .expect("move identity remains in application order");
            let item = app.order.remove(from);
            let to = movement.to.min(app.order.len());
            app.order.insert(to, item);
            app.moves.push(movement);
        },
    ))
}

fn runner() -> GenetAppRunner<App, fn(&App) -> AppView, AppView> {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    GenetAppRunner::new(
        dom,
        app_view,
        App {
            order: vec!["a", "b", "c"],
            reorder: ReorderState::new()
                .with_id("test-reorder")
                .with_label("Test order"),
            moves: Vec::new(),
        },
    )
}

fn attr<'a>(dom: &'a ScriptedDom, node: NodeId, name: &str) -> Option<&'a str> {
    dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
}

fn find_attr(dom: &ScriptedDom, node: NodeId, name: &str, value: &str) -> Option<NodeId> {
    if attr(dom, node, name) == Some(value) {
        return Some(node);
    }
    dom.dom_children(node)
        .find_map(|child| find_attr(dom, child, name, value))
}

fn pointer(phase: PointerPhase, y: f32) -> PointerEvent {
    PointerEvent::new(phase, (8.0, y), (180.0, 20.0))
}

#[test]
fn keyboard_cancel_and_drop_preserve_focus_and_emit_one_move() {
    let mut runner = runner();
    let first = find_attr(
        &runner.dom().borrow(),
        runner.root(),
        "id",
        "test-reorder-item-a",
    )
    .expect("first row");
    runner.set_focus(Some(first));

    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Space)));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::End)));
    assert_eq!(runner.state().reorder.destination(), Some(2));
    assert!(
        find_attr(
            &runner.dom().borrow(),
            runner.root(),
            "data-position",
            "after"
        )
        .is_some()
    );
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape)));
    assert_eq!(runner.state().order, ["a", "b", "c"]);
    assert_eq!(runner.state().reorder.destination(), None);

    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Space)));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::End)));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Space)));
    assert_eq!(runner.state().order, ["b", "c", "a"]);
    assert_eq!(
        runner.state().moves,
        [ReorderMove {
            id: "a",
            from: 0,
            to: 2,
        }]
    );
    assert_eq!(runner.focus(), Some(first), "the keyed row keeps focus");
}

#[test]
fn pointer_and_keyboard_emit_the_same_move() {
    let mut pointer_runner = runner();
    let first = find_attr(
        &pointer_runner.dom().borrow(),
        pointer_runner.root(),
        "id",
        "test-reorder-item-a",
    )
    .expect("first row");
    pointer_runner.dispatch_pointer_down(first, pointer(PointerPhase::Down, 10.0));
    assert_eq!(pointer_runner.pointer_capture(), Some(first));
    pointer_runner.dispatch_pointer_move(pointer(PointerPhase::Move, 50.0));
    pointer_runner.dispatch_pointer_up(pointer(PointerPhase::Up, 50.0));
    assert_eq!(pointer_runner.pointer_capture(), None);

    let mut keyboard_runner = runner();
    let first = find_attr(
        &keyboard_runner.dom().borrow(),
        keyboard_runner.root(),
        "id",
        "test-reorder-item-a",
    )
    .expect("first row");
    keyboard_runner.set_focus(Some(first));
    keyboard_runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Space)));
    keyboard_runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::End)));
    keyboard_runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Space)));

    assert_eq!(pointer_runner.state().moves, keyboard_runner.state().moves);
    assert_eq!(pointer_runner.state().order, keyboard_runner.state().order);
}

#[test]
fn alt_arrow_moves_directly_without_entering_drag_mode() {
    let mut runner = runner();
    let first = find_attr(
        &runner.dom().borrow(),
        runner.root(),
        "id",
        "test-reorder-item-a",
    )
    .expect("first row");
    runner.set_focus(Some(first));
    runner.dispatch_key(KeyEvent::with_mods(
        Key::Named(NamedKey::ArrowDown),
        Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    ));

    assert_eq!(runner.state().order, ["b", "a", "c"]);
    assert_eq!(runner.state().reorder.dragged(), None);
    assert_eq!(
        runner.state().moves,
        [ReorderMove {
            id: "a",
            from: 0,
            to: 1,
        }]
    );
    assert_eq!(runner.focus(), Some(first));
}

#[test]
fn removing_the_captured_item_clears_drag_capture_and_indicator() {
    let mut runner = runner();
    let first = find_attr(
        &runner.dom().borrow(),
        runner.root(),
        "id",
        "test-reorder-item-a",
    )
    .expect("first row");
    runner.dispatch_pointer_down(first, pointer(PointerPhase::Down, 10.0));
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, 30.0));
    assert!(runner.state().reorder.dragged().is_some());
    assert!(runner.pointer_capture().is_some());

    runner.update(|app| {
        app.order.remove(0);
    });

    assert_eq!(runner.pointer_capture(), None);
    assert_eq!(runner.state().reorder.dragged(), None);
    assert!(
        find_attr(
            &runner.dom().borrow(),
            runner.root(),
            "class",
            "reorder-drop-indicator"
        )
        .is_none()
    );
}

/// The row of an item, by the letter it goes by.
fn row(runner: &GenetAppRunner<App, fn(&App) -> AppView, AppView>, id: &str) -> NodeId {
    let id = format!("test-reorder-item-{id}");
    find_attr(&runner.dom().borrow(), runner.root(), "id", &id).expect("a row")
}

fn hover(y: f32) -> HoverEvent {
    HoverEvent::new(HoverPhase::Move, (8.0, y), (180.0, 20.0))
}

#[test]
fn two_presses_move_an_item_as_a_drag_does() {
    let mut runner = runner();
    let first = row(&runner, "a");
    runner.set_focus(Some(first));
    runner.dispatch_pointer_down(first, pointer(PointerPhase::Down, 15.0));
    assert_eq!(
        runner.state().reorder.dragged(),
        None,
        "not before it moves"
    );
    runner.dispatch_pointer_up(pointer(PointerPhase::Up, 15.0));
    assert_eq!(runner.state().reorder.dragged(), Some(&"a"));
    assert_eq!(
        runner.state().reorder.announcement(),
        "Picked up Alpha, position 1"
    );
    let cover = runner.dom().borrow().first_with_class(first, "carry-cover");
    let cover = cover.expect("the next press comes to the item wherever it is made");

    // The pointer keeps the place in the row at which it took the item.
    for (y, to) in [(24.0, 0), (26.0, 1), (-200.0, 0), (900.0, 2)] {
        runner.dispatch_hover(first, hover(y));
        assert_eq!(runner.state().reorder.destination(), Some(to), "at {y}");
    }
    runner.dispatch_pointer_down(cover, pointer(PointerPhase::Down, 35.0));
    runner.dispatch_pointer_up(pointer(PointerPhase::Up, 35.0));
    assert_eq!(runner.state().order, ["b", "a", "c"]);
    assert_eq!(
        runner.dom().borrow().first_with_class(first, "carry-cover"),
        None
    );
    assert_eq!(runner.focus(), Some(first));
}

#[test]
fn escape_and_leaving_give_a_carried_item_back() {
    for leaves in [false, true] {
        let mut runner = runner();
        let first = row(&runner, "a");
        runner.set_focus(Some(first));
        runner.dispatch_pointer_down(first, pointer(PointerPhase::Down, 10.0));
        runner.dispatch_pointer_up(pointer(PointerPhase::Up, 10.0));
        runner.dispatch_hover(first, hover(50.0));
        assert_eq!(runner.state().reorder.destination(), Some(2));
        if leaves {
            runner.set_focus(None);
            assert_eq!(runner.focus(), None, "and the item does not call it back");
        } else {
            runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape)));
            assert_eq!(runner.focus(), Some(first));
        }
        assert_eq!(runner.state().reorder.dragged(), None);
        assert_eq!(runner.state().order, ["a", "b", "c"]);
        assert_eq!(runner.state().moves, []);
    }
}

#[test]
fn a_pointer_at_rest_does_not_move_what_the_keys_hold() {
    let mut runner = runner();
    let first = row(&runner, "a");
    runner.set_focus(Some(first));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    runner.dispatch_hover(first, hover(50.0));
    assert_eq!(runner.state().reorder.destination(), Some(1));
    assert_eq!(
        runner.dom().borrow().first_with_class(first, "carry-cover"),
        None
    );
    runner.set_focus(Some(row(&runner, "c")));
    assert_eq!(
        runner.state().reorder.dragged(),
        None,
        "nobody holds it from elsewhere"
    );
    assert_eq!(runner.state().order, ["a", "b", "c"]);
}

#[test]
fn a_control_in_an_item_keeps_what_is_pressed_on_it() {
    fn view(state: &App) -> AppView {
        let items = items(&state.order);
        Box::new(map_action(
            lens(
                move |reorder: &mut ReorderState<&'static str>| {
                    reorderable_list_with(reorder, &items, |item| {
                        let open = button("Open", |reorder: &mut ReorderState<_>, _| {
                            reorder.label = "Opened".into();
                        });
                        (el("span", item.label.clone()), open.attr("class", "open"))
                    })
                },
                |app: &mut App| &mut app.reorder,
            ),
            |app: &mut App, movement: ReorderMove<&'static str>| app.moves.push(movement),
        ))
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let state = App {
        order: vec!["a", "b", "c"],
        ..App::default()
    };
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), view, state);
    let open = dom
        .borrow()
        .first_with_class(runner.root(), "open")
        .expect("a button");
    runner.dispatch_pointer_down(open, pointer(PointerPhase::Down, 10.0));
    runner.dispatch_pointer_move(pointer(PointerPhase::Move, 50.0));
    runner.dispatch_pointer_up(pointer(PointerPhase::Up, 50.0));
    assert_eq!(runner.state().reorder.dragged(), None);
    assert_eq!(runner.state().moves, []);
}
