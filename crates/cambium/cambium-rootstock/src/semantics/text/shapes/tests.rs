use super::*;

fn character(x: f32, y: f32, width: f32) -> Character {
    let rect = TextRect {
        x,
        y,
        width,
        height: 20.0,
    };
    Character {
        place: Some((rect, false)),
        style: Rc::default(),
    }
}

fn hebrew(x: f32, y: f32, width: f32) -> Character {
    let mut character = character(x, y, width);
    character.place = character.place.map(|(rect, _)| (rect, true));
    character
}

fn nothing() -> Character {
    Character {
        place: None,
        style: Rc::default(),
    }
}

fn summary(characters: &[Character]) -> Vec<(Range<usize>, bool, f32, f32)> {
    let shapes = group(characters);
    let covered: Vec<_> = shapes
        .iter()
        .flat_map(|shape| shape.chars.clone())
        .collect();
    if !shapes.is_empty() {
        assert_eq!(covered, (0..characters.len()).collect::<Vec<_>>());
    }
    shapes
        .iter()
        .map(|shape| {
            assert_eq!(shape.positions.len(), shape.chars.len());
            assert_eq!(shape.widths.len(), shape.chars.len());
            (
                shape.chars.clone(),
                shape.rtl,
                shape.rect.x,
                shape.rect.width,
            )
        })
        .collect()
}

#[test]
fn letters_side_by_side_are_one_shape_and_a_break_belongs_to_it() {
    let shapes = group(&[
        character(10.0, 0.0, 8.0),
        character(18.0, 0.0, 5.0),
        character(23.0, 2.0, 9.0),
        nothing(),
    ]);
    let [shape] = &shapes[..] else {
        panic!("{shapes:?}");
    };
    assert_eq!(shape.chars, 0..4);
    assert_eq!(shape.positions, [0.0, 8.0, 13.0, 22.0]);
    assert_eq!(shape.widths, [8.0, 5.0, 9.0, 0.0]);
    assert_eq!((shape.rect.y, shape.rect.height), (0.0, 22.0));
}

#[test]
fn right_to_left_letters_are_measured_from_the_right() {
    let shapes = group(&[
        hebrew(40.0, 0.0, 10.0),
        hebrew(34.0, 0.0, 6.0),
        hebrew(30.0, 0.0, 4.0),
    ]);
    let [shape] = &shapes[..] else {
        panic!("{shapes:?}");
    };
    assert!(shape.rtl);
    assert_eq!((shape.rect.x, shape.rect.width), (30.0, 20.0));
    assert_eq!(shape.positions, [0.0, 10.0, 16.0]);
    assert_eq!(shape.widths, [10.0, 6.0, 4.0]);
}

#[test]
fn a_new_direction_line_gap_or_style_starts_a_shape() {
    let mixed = [
        character(0.0, 0.0, 10.0),
        character(10.0, 0.0, 10.0),
        hebrew(40.0, 0.0, 10.0),
        hebrew(30.0, 0.0, 10.0),
        hebrew(20.0, 0.0, 10.0),
    ];
    assert_eq!(
        summary(&mixed),
        [(0..2, false, 0.0, 20.0), (2..5, true, 20.0, 30.0)]
    );
    let wrapped = [character(0.0, 0.0, 10.0), character(0.0, 20.0, 10.0)];
    assert_eq!(
        summary(&wrapped),
        [(0..1, false, 0.0, 10.0), (1..2, false, 0.0, 10.0)]
    );
    let apart = [character(0.0, 0.0, 10.0), character(25.0, 0.0, 10.0)];
    assert_eq!(summary(&apart).len(), 2);
    let mut bold = [character(0.0, 0.0, 10.0), character(10.0, 0.0, 10.0)];
    assert_eq!(summary(&bold).len(), 1);
    let mut heavy = TextStyle::default();
    heavy.weight = Some(700.0);
    bold[1].style = Rc::new(heavy);
    assert_eq!(summary(&bold).len(), 2);
    let beside = [character(0.0, 0.0, 10.0), hebrew(10.0, 0.0, 10.0)];
    assert_eq!(
        summary(&beside).len(),
        2,
        "one letter shows no direction by its place"
    );
}

#[test]
fn what_comes_before_the_first_letter_belongs_to_it() {
    let shapes = group(&[nothing(), hebrew(5.0, 0.0, 10.0)]);
    let [shape] = &shapes[..] else {
        panic!("{shapes:?}");
    };
    assert_eq!((shape.chars.clone(), shape.rtl), (0..2, true));
    assert_eq!(
        (&shape.positions[..], &shape.widths[..]),
        (&[0.0, 0.0][..], &[0.0, 10.0][..])
    );
}

#[test]
fn text_that_paints_nothing_has_no_shape() {
    assert_eq!(summary(&[]), []);
    assert_eq!(summary(&[nothing(), nothing()]), []);
}
