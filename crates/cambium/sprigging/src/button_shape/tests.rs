use super::*;
use crate::contour::Sides;
use crate::{PaintCmd, check_splice};

const CONTOURS: [&str; 9] = [
    "rounded", "facets", "flare", "arch", "leaf", "rhombus", "ticket", "ribbon", "brace",
];

fn grey(level: f32) -> ColorF {
    ColorF::new(level, level, level, 1.0)
}

fn paint() -> ButtonPaint {
    ButtonPaint {
        form: ButtonForm {
            contour: Contour::Brace,
            edge: ButtonEdge::Ends,
            fill: ButtonFill::None,
            press: ButtonPress::Contract,
            strength: 0.55,
        },
        towards: None,
        word: 50.0,
        focus_width: 2.0,
        colors: ButtonColors {
            accent: grey(0.1),
            fill: grey(0.2),
            on_fill: grey(0.9),
            tint: grey(0.8),
            disabled: grey(0.5),
            focus: grey(0.4),
        },
        state: ButtonState::default(),
    }
}

fn commands(paint: ButtonPaint) -> Vec<PaintCmd> {
    let margin = 2.0 * ButtonShapeLeaf::MARGIN;
    let mut commands = Vec::new();
    let size = Size {
        width: 90.0 + margin,
        height: 28.0 + margin,
    };
    ButtonShapeLeaf::new(paint).paint(&mut PaintCx::new(&mut commands, size));
    commands
}

fn span(points: &[P], axis: usize) -> (f32, f32) {
    points.iter().fold((f32::MAX, f32::MIN), |(low, high), p| {
        (low.min(p[axis]), high.max(p[axis]))
    })
}

#[test]
fn every_contour_fills_its_box_and_stays_in_it() {
    for name in CONTOURS {
        let contour = Contour::from_name(name).unwrap();
        for strength in [0.0, 0.35, 0.55, 1.0] {
            let points = Sides::all(&sides(contour, 90.0, 28.0, strength));
            for (axis, length) in [(0, 90.0), (1, 28.0)] {
                let (low, high) = span(&points, axis);
                assert!(
                    low > -0.05 && low < 1.0 && high < length + 0.05 && high > length - 1.0,
                    "{name} at {strength}: {low} to {high} of {length}"
                );
            }
        }
    }
    assert_eq!(Contour::from_name("blob"), None);
}

#[test]
fn everything_a_button_draws_can_be_spliced() {
    for contour in CONTOURS {
        for edge in [
            "none",
            "outline",
            "inner",
            "ends",
            "underline",
            "double",
            "top_and_bottom",
        ] {
            for fill in ["none", "tint", "solid"] {
                for press in ["none", "contract", "sink", "flood"] {
                    let look = ButtonPaint {
                        form: ButtonForm {
                            contour: Contour::from_name(contour).unwrap(),
                            edge: ButtonEdge::from_name(edge).unwrap(),
                            fill: ButtonFill::from_name(fill).unwrap(),
                            press: ButtonPress::from_name(press).unwrap(),
                            strength: 0.55,
                        },
                        state: ButtonState {
                            press: 0.5,
                            selected: true,
                            shows_focus: true,
                            ..ButtonState::default()
                        },
                        ..paint()
                    };
                    let commands = commands(look);
                    assert!(!commands.is_empty());
                    assert!(check_splice(&commands).is_ok(), "{look:?}");
                }
            }
        }
    }
}

#[test]
fn the_leaf_paints_again_only_when_something_shows() {
    let mut leaf = ButtonShapeLeaf::new(paint());
    assert!(leaf.paint_dirty());
    let size = Size {
        width: 106.0,
        height: 44.0,
    };
    leaf.paint(&mut PaintCx::new(&mut Vec::new(), size));
    leaf.paint_as(paint());
    assert!(!leaf.paint_dirty());
    let mut hovered = paint();
    hovered.state.hovered = true;
    leaf.paint_as(hovered);
    assert!(leaf.paint_dirty());
}

#[test]
fn a_still_press_shades_and_does_not_move() {
    let mut resting = paint();
    resting.form.press = ButtonPress::Sink;
    let mut sunk = resting;
    sunk.state.press = 1.0;
    assert_eq!(sunk.sink(), SINK_DEPTH);
    sunk.state.still = true;
    assert_eq!(sunk.sink(), 0.0);
    assert_ne!(commands(sunk), commands(resting));
}

#[test]
fn a_held_fill_darkens_only_as_far_as_its_label_can_be_read() {
    let of = |r: f32, g: f32, b: f32| ColorF::new(r, g, b, 1.0);
    let blue = ButtonColors {
        fill: of(0.16, 0.33, 0.71),
        on_fill: of(1.0, 1.0, 1.0),
        ..paint().colors
    };
    assert_eq!(blue.most_shade(), 0.28);
    let amber = ButtonColors {
        fill: of(0.83, 0.61, 0.29),
        on_fill: of(0.08, 0.08, 0.1),
        ..blue
    };
    let shade = amber.most_shade();
    assert!(shade > 0.1 && shade < 0.28, "{shade}");
    let held = mixed(amber.fill, of(0.0, 0.0, 0.0), shade);
    assert!(contrast(amber.on_fill, held) >= 4.5);
}

#[test]
fn a_button_with_no_press_looks_the_same_while_held() {
    let mut resting = paint();
    resting.form.press = ButtonPress::None;
    let mut held = resting;
    held.state.press = 1.0;
    assert_eq!(commands(held), commands(resting));
}

#[test]
fn states_change_more_than_the_fill() {
    let resting = commands(paint());
    for change in [
        |state: &mut ButtonState| state.hovered = true,
        |state: &mut ButtonState| state.selected = true,
    ] {
        let mut other = paint();
        change(&mut other.state);
        let other = commands(other);
        assert!(other.len() > resting.len());
        assert_ne!(other.last(), resting.last(), "the edge is stronger");
    }
}

#[test]
fn a_line_around_a_contour_keeps_its_distance() {
    let away = |p: P, points: &[P]| {
        let closest = (0..points.len()).map(|i| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            let along = [b[0] - a[0], b[1] - a[1]];
            let length = (along[0] * along[0] + along[1] * along[1]).max(f32::EPSILON);
            let part = ((p[0] - a[0]) * along[0] + (p[1] - a[1]) * along[1]) / length;
            let part = part.clamp(0.0, 1.0);
            (p[0] - a[0] - along[0] * part).hypot(p[1] - a[1] - along[1] * part)
        });
        closest.fold(f32::MAX, f32::min)
    };
    for name in CONTOURS {
        let points = sides(Contour::from_name(name).unwrap(), 90.0, 28.0, 0.65).all();
        for distance in [4.0, -3.0] {
            let line = offset(&points, distance);
            assert!(line.len() > 5, "{name}");
            for p in &line {
                let away = away(*p, &points);
                assert!((away - distance.abs()).abs() < 0.1, "{name}: {away}");
            }
            let (low, high) = span(&line, 1);
            // Inside, a pointed corner has no room for the line.
            assert!(
                distance < 0.0 || (high - low - 36.0).abs() < 0.9,
                "{name}: {low} to {high}"
            );
        }
    }
}

#[test]
fn a_ring_of_any_width_keeps_its_gap_and_stays_in_the_margin() {
    for name in CONTOURS {
        let contour = sides(Contour::from_name(name).unwrap(), 90.0, 28.0, 0.55).all();
        for asked in [1.0, 2.0, 4.0, 9.0] {
            let (line, width) = ring(&contour, asked).unwrap();
            let (top, _) = span(&line, 1);
            let gap = -top - width / 2.0;
            assert!((gap - RING_GAP).abs() < 0.5, "{name}, {asked}: {gap}");
            assert!(gap + width < ButtonShapeLeaf::MARGIN, "{name}, {asked}");
        }
        assert_eq!(ring(&contour, 0.0), None);
    }
}

#[test]
fn a_flood_leaves_the_label_its_contrast() {
    let mut colors = paint().colors;
    // Merely in the dark: vermilion on its tint, flooded with its deep red.
    let hex = |rgb: [u8; 3]| {
        let [r, g, b] = rgb.map(|part| f32::from(part) / 255.0);
        ColorF::new(r, g, b, 1.0)
    };
    colors.accent = hex([0xE7, 0x62, 0x4B]);
    colors.tint = hex([0x28, 0x24, 0x19]);
    colors.fill = hex([0x6E, 0x16, 0x12]);
    assert!(colors.most_flood() > 0.1, "{}", colors.most_flood());
    colors.fill = colors.accent;
    assert!(
        colors.most_flood() < 0.1,
        "a flood of the label's own colour hides it"
    );
}

#[test]
fn lines_are_as_wide_as_the_word_and_stay_clear_of_it() {
    for h in [24.0_f32, 28.0, 34.0] {
        // The lifts are those of a theme, and the tails of 13px letters end this far below.
        for (edge, lift) in [
            (ButtonEdge::Underline, 3.0),
            (ButtonEdge::Double, 8.0),
            (ButtonEdge::TopAndBottom, 0.0),
        ] {
            let tails = (h - lift) / 2.0 + 8.5;
            let lines = edge.lines(h);
            let below = lines.iter().find(|y| **y > h / 2.0).unwrap();
            assert!(below - 1.0 > tails + 0.4, "{edge:?} at {h}: {lines:?}");
            assert!(lines.iter().all(|y| *y >= 1.0 && *y <= h - 1.0));
        }
    }
    let lines = |press| {
        let mut paint = paint();
        paint.form.edge = ButtonEdge::TopAndBottom;
        paint.state.press = press;
        let drawn = commands(paint);
        let widths = drawn.iter().filter_map(|command| match command {
            PaintCmd::DrawRect(line) => Some(line.placement.bounds.width()),
            _ => None,
        });
        widths.collect::<Vec<_>>()
    };
    assert_eq!(lines(0.0), [56.0, 56.0]);
    let held = lines(1.0);
    assert!(held[0] < 50.0 && held[0] == held[1], "{held:?}");
}

#[test]
fn one_contour_turns_into_another_without_leaving_the_box() {
    for from in CONTOURS {
        for to in CONTOURS {
            let of = |name| sides(Contour::from_name(name).unwrap(), 90.0, 28.0, 0.55);
            for part in [0.25, 0.5, 0.75] {
                let points = of(from).towards(&of(to), part).all();
                assert_eq!(points.len(), 4 * 29);
                for (axis, length) in [(0, 90.0), (1, 28.0)] {
                    let (low, high) = span(&points, axis);
                    assert!(low > -0.05 && high < length + 0.05, "{from} to {to}");
                    // Between two that are widest at different heights it is a little narrower.
                    let less = [7.0, 1.0][axis];
                    assert!(low < less && high > length - less, "{from} to {to}: {low}");
                }
            }
        }
    }
}

#[test]
fn a_look_on_its_way_can_be_spliced_and_is_pressed_as_the_clearer() {
    let main = ButtonForm {
        contour: Contour::Rhombus,
        edge: ButtonEdge::Inner,
        fill: ButtonFill::Solid,
        press: ButtonPress::Sink,
        strength: 0.55,
    };
    let at = |part| ButtonPaint {
        towards: Some((main, part)),
        ..paint()
    };
    for part in [0.1, 0.5, 0.9] {
        let mut paint = at(part);
        paint.state.press = 0.5;
        paint.state.shows_focus = true;
        assert!(check_splice(&commands(paint)).is_ok());
    }
    let mut held = at(0.6);
    held.state.press = 1.0;
    assert_eq!(held.sink(), SINK_DEPTH, "a press goes by the clearer look");
}
