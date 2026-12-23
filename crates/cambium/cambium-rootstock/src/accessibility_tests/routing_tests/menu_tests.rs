use super::*;
use crate::{Key, KeyPress, Modifiers, NamedKey};
use cambium::{ContextMenuEvent, PointerButton, PointerEvent, on_context_menu, on_pointer};

#[derive(Default)]
struct Rows {
    asked: Vec<ContextMenuEvent>,
    presses: u32,
    by_hand: bool,
}

fn rows_view(state: &Rows) -> Built<Rows> {
    let by_hand = state.by_hand;
    let row = |id: &'static str| button("Row", |_: &mut Rows, _| {}).attr("id", id);
    let list = on_context_menu(
        el("section", (row("first"), row("second")))
            .attr("id", "list")
            .attr("style", "width:300px; height:60px;"),
        |s: &mut Rows, event: ContextMenuEvent| s.asked.push(event),
    );
    Box::new(el(
        "main",
        (
            row("outside"),
            on_pointer(list, move |s: &mut Rows, event: PointerEvent| {
                s.presses += u32::from(event.button == PointerButton::Secondary);
                if by_hand {
                    event.prop.prevent_default();
                }
            }),
        ),
    ))
}

fn rows() -> Shown<Rows> {
    host_of(rows_view as Make<Rows>, Rows::default())
}

fn asked(host: &mut Shown<Rows>) -> Vec<ContextMenuEvent> {
    let mut asked = Vec::new();
    let runner = host.s.runner.as_mut().unwrap();
    runner.update(|state| asked = std::mem::take(&mut state.asked));
    asked
}

fn press(key: NamedKey, shift: bool) -> KeyPress {
    KeyPress::new(Key::Named(key)).with_modifiers(Modifiers {
        shift,
        ..Modifiers::NONE
    })
}

#[test]
fn the_pointer_the_menu_key_and_a_reader_reach_the_same_handler() {
    let mut host = rows();
    host.pointer_moved(40.0, 70.0);
    host.secondary_press();
    assert!(host.took_context_menu());
    let [pointer] = asked(&mut host)[..] else {
        panic!("one press asks once");
    };
    assert_eq!((pointer.local, pointer.size), ((40.0, 40.0), (300.0, 60.0)));

    let second = by_id(&host, "second");
    host.s.runner.as_mut().unwrap().set_focus(Some(second));
    for key in [
        press(NamedKey::ContextMenu, false),
        press(NamedKey::F10, true),
    ] {
        host.key(&key);
        assert!(host.took_context_menu());
        let [keyed] = asked(&mut host)[..] else {
            panic!("one key asks once");
        };
        assert_eq!((keyed.local, keyed.size), ((50.0, 45.0), (300.0, 60.0)));
    }

    assert_eq!(ask(&mut host, Do::ShowContextMenu, "first"), D::Handled);
    let [read] = asked(&mut host)[..] else {
        panic!("one request asks once");
    };
    assert_eq!((read.local, read.size), ((50.0, 15.0), (300.0, 60.0)));
}

#[test]
fn no_menu_opens_where_nothing_offers_one() {
    let mut host = rows();
    let outside = by_id(&host, "outside");
    assert!(offered(&host, "first").contains(&Action::ShowContextMenu));
    assert!(!offered(&host, "outside").contains(&Action::ShowContextMenu));
    host.pointer_moved(40.0, 10.0);
    host.secondary_press();
    assert!(!host.took_context_menu());
    host.s.runner.as_mut().unwrap().set_focus(Some(outside));
    host.key(&press(NamedKey::ContextMenu, false));
    assert!(!host.took_context_menu());
    host.key(&press(NamedKey::F10, false));
    host.pointer_moved(40.0, 70.0);
    host.pointer_press(PointerButton::Auxiliary);
    assert!(asked(&mut host).is_empty());
}

#[test]
fn a_press_the_app_handled_itself_opens_no_second_menu() {
    let mut host = rows();
    let runner = host.s.runner.as_mut().unwrap();
    runner.update(|state| state.by_hand = true);
    host.relayout(640.0, 480.0);
    host.pointer_moved(40.0, 70.0);
    host.secondary_press();
    assert!(host.took_context_menu());
    assert!(asked(&mut host).is_empty());
    assert_eq!(host.s.runner.as_ref().unwrap().state().presses, 1);
}
