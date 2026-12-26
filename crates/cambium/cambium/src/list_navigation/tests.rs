use super::*;
use crate::Modifiers;

fn named(key: NamedKey) -> KeyEvent {
    KeyEvent::new(Key::Named(key))
}

/// Ten items. The first, the last, the fifth and the sixth are out of use.
fn usable(index: usize) -> bool {
    ![0, 4, 5, 9].contains(&index)
}

#[test]
fn each_key_leads_to_the_nearest_item_in_use() {
    use NamedKey::*;
    let plain = ListNavigation::new(10).with_page(3);
    let round = plain.wrapping();
    let across = round.with_axis(ListAxis::Horizontal);
    let both = round.with_axis(ListAxis::Both);
    for (way, key, from, to) in [
        (plain, ArrowDown, Some(1), Some(2)),
        (plain, ArrowDown, Some(3), Some(6)),
        (plain, ArrowDown, Some(8), Some(8)),
        (plain, ArrowDown, None, Some(1)),
        (plain, ArrowUp, Some(6), Some(3)),
        (plain, ArrowUp, Some(1), Some(1)),
        (plain, ArrowUp, None, Some(8)),
        (plain, Home, Some(6), Some(1)),
        (plain, End, Some(6), Some(8)),
        (plain, PageDown, Some(3), Some(6)),
        (plain, PageDown, Some(2), Some(3)),
        (plain, PageDown, Some(7), Some(8)),
        (plain, PageUp, Some(8), Some(6)),
        (plain, PageUp, Some(7), Some(6)),
        (plain, PageUp, Some(6), Some(3)),
        (plain, PageUp, Some(2), Some(1)),
        (plain, ArrowRight, Some(1), None),
        (plain, Enter, Some(1), None),
        (round, ArrowDown, Some(8), Some(1)),
        (round, ArrowUp, Some(1), Some(8)),
        (across, ArrowRight, Some(8), Some(1)),
        (across, ArrowLeft, Some(2), Some(1)),
        (across, ArrowDown, Some(2), None),
        (both, ArrowRight, Some(2), Some(3)),
        (both, ArrowDown, Some(2), Some(3)),
        (both, ArrowUp, Some(2), Some(1)),
    ] {
        let went = way.go(&named(key), from, usable);
        assert_eq!(went, to, "{key:?} from {from:?} with {way:?}");
    }
    for (key, to) in [(ArrowRight, 1), (ArrowLeft, 3)] {
        let event = named(key);
        event.prop.set_right_to_left(true);
        let went = across.go(&event, Some(2), usable);
        assert_eq!(went, Some(to), "{key:?}, from the right");
    }
}

#[test]
fn a_list_without_pages_or_items_leaves_the_keys_alone() {
    let way = ListNavigation::new(10);
    assert_eq!(way.go(&named(NamedKey::PageDown), Some(1), usable), None);
    let empty = ListNavigation::new(0).with_page(3);
    for key in [NamedKey::ArrowDown, NamedKey::End, NamedKey::PageUp] {
        assert_eq!(empty.go(&named(key), Some(2), usable), None);
    }
    let chord = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let chord = KeyEvent::with_mods(Key::Named(NamedKey::ArrowDown), chord);
    assert_eq!(
        way.go(&chord, Some(1), usable),
        None,
        "that one opens a list"
    );
}

const PLACES: [&str; 6] = ["Bern", "Berlin", "New Haven", "New York", "Basel", "Århus"];

/// Types these letters, each this long after the one before, and says where that leads.
fn typed(from: Option<usize>, letters: &[(&str, u64)]) -> Vec<Option<usize>> {
    let mut ahead = TypeAhead::default();
    let mut now = Duration::from_secs(20);
    let mut at = from;
    let mut went = Vec::new();
    for (letter, after) in letters {
        now += Duration::from_millis(*after);
        let key = if *letter == " " {
            Key::Named(NamedKey::Space)
        } else {
            Key::Character((*letter).into())
        };
        let found = ahead
            .take(&KeyEvent::new(key).with_time(now))
            .then(|| ahead.find(at, PLACES.len(), |index| Some(PLACES[index])))
            .flatten();
        at = found.or(at);
        went.push(found);
    }
    went
}

#[test]
fn letters_find_the_item_that_begins_with_them() {
    let near = 200;
    type Case<'a> = (Option<usize>, &'a [(&'a str, u64)], &'a [Option<usize>]);
    let cases: [Case; 7] = [
        (None, &[("b", 0)], &[Some(0)]),
        (
            Some(0),
            &[("b", 0), ("b", near), ("B", near)],
            &[Some(1), Some(4), Some(0)],
        ),
        (
            Some(4),
            &[("b", 0), ("e", near), ("r", near), ("l", near)],
            &[Some(0), Some(0), Some(0), Some(1)],
        ),
        (
            Some(0),
            &[("n", 0), ("e", near), ("w", near), (" ", near), ("y", near)],
            &[Some(2), Some(2), Some(2), Some(2), Some(3)],
        ),
        (Some(0), &[("n", 0), ("b", 1000)], &[Some(2), Some(4)]),
        (Some(0), &[(" ", 0), ("å", near)], &[None, Some(5)]),
        (Some(0), &[("x", 0)], &[None]),
    ];
    for (from, letters, expected) in cases {
        assert_eq!(typed(from, letters), expected, "{letters:?} from {from:?}");
    }
}

#[test]
fn without_a_time_each_letter_begins_anew() {
    let mut ahead = TypeAhead::default();
    let mut find = |letter: &str| {
        ahead.take(&KeyEvent::new(Key::Character(letter.into())));
        ahead.find(Some(0), PLACES.len(), |index| Some(PLACES[index]))
    };
    assert_eq!([find("n"), find("b")], [Some(2), Some(1)]);
}
