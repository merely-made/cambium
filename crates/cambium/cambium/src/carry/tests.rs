use super::*;
use CarryStep::{Moved, PutBack, PutDown, TakenUp, Touched};
use PointerPhase::{Cancel, Down, Move, Up};

fn event(phase: PointerPhase, x: f32) -> PointerEvent {
    PointerEvent::new(phase, (x, 5.0), (10.0, 10.0))
}

#[test]
fn a_drag_moves_a_thing_and_so_do_two_presses() {
    type Case<'a> = (&'a str, &'a [(PointerPhase, f32, Option<CarryStep>)], Carry);
    let cases: [Case<'_>; 7] = [
        (
            "a drag",
            &[
                (Down, 5.0, Some(Touched)),
                (Move, 20.0, Some(Moved)),
                (Move, 21.0, Some(Moved)),
                (Up, 21.0, Some(PutDown)),
            ],
            Carry::Free,
        ),
        (
            "a press by a hand that is not quite still",
            &[
                (Down, 5.0, Some(Touched)),
                (Move, 7.0, None),
                (Up, 7.0, Some(TakenUp)),
            ],
            Carry::Carried,
        ),
        (
            "a second press elsewhere",
            &[
                (Down, 5.0, Some(Touched)),
                (Up, 5.0, Some(TakenUp)),
                (Down, 40.0, Some(Moved)),
                (Up, 40.0, Some(PutDown)),
            ],
            Carry::Free,
        ),
        (
            "a second press that goes on",
            &[
                (Down, 5.0, Some(Touched)),
                (Up, 5.0, Some(TakenUp)),
                (Down, 40.0, Some(Moved)),
                (Move, 41.0, Some(Moved)),
                (Up, 41.0, Some(PutDown)),
            ],
            Carry::Free,
        ),
        (
            "a drag that is called off",
            &[
                (Down, 5.0, Some(Touched)),
                (Move, 20.0, Some(Moved)),
                (Cancel, 20.0, Some(PutBack)),
                (Move, 30.0, None),
                (Up, 30.0, None),
            ],
            Carry::Free,
        ),
        (
            "a carry that is called off",
            &[
                (Down, 5.0, Some(Touched)),
                (Up, 5.0, Some(TakenUp)),
                (Cancel, 5.0, Some(PutBack)),
            ],
            Carry::Free,
        ),
        (
            "a pointer that never pressed",
            &[(Move, 5.0, None), (Up, 5.0, None), (Cancel, 5.0, None)],
            Carry::Free,
        ),
    ];
    for (what, events, end) in cases {
        let mut carry = Carry::Free;
        for (phase, x, step) in events {
            assert_eq!(
                carry.pointer(&event(*phase, *x)),
                *step,
                "{what}: {phase:?} {x}"
            );
        }
        assert_eq!(carry, end, "{what}");
    }
}

#[test]
fn only_the_primary_button_takes_a_thing() {
    for button in [PointerButton::Secondary, PointerButton::Auxiliary] {
        let mut carry = Carry::Free;
        assert_eq!(carry.pointer(&event(Down, 5.0).with_button(button)), None);
        assert_eq!(carry, Carry::Free);
        carry = Carry::Carried;
        assert_eq!(carry.pointer(&event(Down, 5.0).with_button(button)), None);
        assert_eq!(carry, Carry::Carried, "a menu elsewhere leaves it in hand");
    }
}

#[test]
fn a_control_inside_a_thing_keeps_its_presses() {
    let mut press = event(Down, 5.0);
    press.on_control = true;
    let mut carry = Carry::Free;
    for event in [press, event(Move, 20.0), event(Up, 20.0)] {
        assert_eq!(carry.pointer(&event), None);
    }
    assert_eq!(carry, Carry::Free);
}

#[test]
fn it_follows_a_pointer_without_a_button_only_while_it_is_carried() {
    let hover = |phase| HoverEvent::new(phase, (5.0, 5.0), (10.0, 10.0));
    for carry in [
        Carry::Free,
        Carry::Pressed { at: (5.0, 5.0) },
        Carry::Dragged,
        Carry::Carried,
    ] {
        let carried = carry == Carry::Carried;
        assert_eq!(carry.follows(&hover(HoverPhase::Move)), carried);
        assert!(!carry.follows(&hover(HoverPhase::Leave)));
        assert_eq!(carry.cover::<(), ()>().is_some(), carried);
    }
}
