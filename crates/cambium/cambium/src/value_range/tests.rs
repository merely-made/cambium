use super::*;
use crate::{Key, Modifiers};

fn after(range: ValueRange, from: f64, keys: &[NamedKey]) -> f64 {
    keys.iter().fold(from, |value, key| {
        let event = KeyEvent::new(Key::Named(*key));
        range.go(&event, value).expect("a key that changes values")
    })
}

#[test]
fn keys_step_page_and_go_to_the_bounds() {
    use NamedKey::*;
    let tenths = ValueRange::new(0.0, 1.0).with_steps(0.1, 0.5);
    let twos = ValueRange::new(2.0, 11.0).with_steps(2.0, 4.0);
    let any = ValueRange {
        snaps: false,
        ..tenths
    };
    for (range, from, keys, there) in [
        (tenths, 0.0, &[ArrowRight, ArrowRight, ArrowUp][..], 0.3),
        (tenths, 0.3, &[ArrowLeft, ArrowDown], 0.1),
        (tenths, 0.3, &[PageUp], 0.8),
        (tenths, 0.3, &[PageUp, PageUp], 1.0),
        (tenths, 0.3, &[PageDown], 0.0),
        (tenths, 0.3, &[End], 1.0),
        (tenths, 0.3, &[Home], 0.0),
        // The last step is a short one.
        (twos, 10.0, &[ArrowUp], 11.0),
        (twos, 11.0, &[ArrowDown], 10.0),
        (any, 0.34375, &[ArrowUp], 0.44375),
    ] {
        assert_eq!(after(range, from, keys), there, "{keys:?} from {from}");
    }
    for (key, there) in [(ArrowRight, 0.4), (ArrowLeft, 0.6), (ArrowUp, 0.6)] {
        let event = KeyEvent::new(Key::Named(key));
        event.prop.set_right_to_left(true);
        assert_eq!(tenths.go(&event, 0.5), Some(there), "{key:?}, from the right");
    }
}

#[test]
fn other_keys_and_shortcuts_change_nothing() {
    let range = ValueRange::new(0.0, 10.0);
    for event in [
        KeyEvent::new(Key::Named(NamedKey::Tab)),
        KeyEvent::new(Key::Named(NamedKey::Space)),
        KeyEvent::new(Key::Character("5".into())),
        KeyEvent::with_mods(
            Key::Named(NamedKey::ArrowRight),
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
        ),
    ] {
        assert_eq!(range.go(&event, 5.0), None, "{:?}", event.key);
    }
}

#[test]
fn a_number_goes_to_the_nearest_value() {
    let twos = ValueRange::new(2.0, 11.0).with_steps(2.0, 4.0);
    for (number, value) in [(-4.0, 2.0), (3.1, 4.0), (10.1, 10.0), (99.0, 11.0)] {
        assert_eq!(twos.fit(number), Some(value));
    }
    assert_eq!(
        ValueRange::new(0.0, 1.0).with_steps(0.1, 0.2).fit(0.29),
        Some(0.3)
    );
    let thirds = ValueRange::new(0.0, 1.0).with_steps(1.0 / 3.0, 1.0);
    assert_eq!(thirds.fit(0.6), Some(2.0 / 3.0));
    for number in [f64::NAN, f64::INFINITY] {
        assert_eq!(twos.fit(number), None);
    }
    assert_eq!(ValueRange::new(8.0, 2.0).fit(3.0), None);
    assert!(
        !ValueRange::new(0.0, 1.0)
            .with_steps(f64::NAN, 1.0)
            .is_valid()
    );
    assert!(!ValueRange::new(0.0, 1.0).with_steps(0.1, 0.0).is_valid());
}

#[test]
fn a_place_along_the_way_is_a_value_and_back() {
    let range = ValueRange::new(-10.0, 30.0);
    assert_eq!(range.at(0.26), Some(0.0));
    assert_eq!(range.at(7.0), Some(30.0));
    assert_eq!(range.fraction(0.0), 0.25);
    assert_eq!(ValueRange::new(3.0, 3.0).fraction(3.0), 0.0);
}

#[test]
fn values_are_said_as_people_say_them() {
    let range = ValueRange::new(0.0, 4.0);
    let names = [(1.0, "Low".to_owned()), (3.0, "High".to_owned())];
    for (text, value, said) in [
        (ValueText::Number, 2.5, "2.5"),
        (ValueText::Number, -0.0, "0"),
        (ValueText::Percent, 1.0, "25%"),
        (ValueText::Unit(" px".to_owned()), 3.0, "3 px"),
        (ValueText::Names(names.to_vec()), 0.0, "0"),
        (ValueText::Names(names.to_vec()), 2.0, "Low"),
        (ValueText::Names(names.to_vec()), 4.0, "High"),
    ] {
        assert_eq!(text.say(&range, value), said);
    }
}
