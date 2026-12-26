use super::*;
use crate::{PaintCmd, check_splice};

const CONTOURS: [&str; 9] = [
    "uneven", "facets", "rounded", "flare", "arch", "leaf", "ticket", "ribbon", "brace",
];

fn grey(level: f32) -> ColorF {
    ColorF::new(level, level, level, 1.0)
}

fn paint(contour: &str) -> TabsPaint {
    TabsPaint {
        contour: TabContour::from_name(contour).unwrap(),
        strength: 0.55,
        mirrored: false,
        strip: 28.0,
        seen: [0.75, 299.25],
        raised: Some([100.0, 180.0]),
        touched: Vec::new(),
        focus: None,
        focus_width: 2.0,
        colors: TabsColors {
            line: grey(0.1),
            fill: grey(0.9),
            tint: grey(0.8),
            focus: grey(0.4),
        },
    }
}

fn commands(paint: TabsPaint) -> Vec<PaintCmd> {
    let mut commands = Vec::new();
    let size = Size {
        width: 300.0,
        height: 120.0,
    };
    TabsShapeLeaf::new(paint).paint(&mut PaintCx::new(&mut commands, size));
    commands
}

#[test]
fn every_contour_climbs_from_the_edge_to_the_top_and_back() {
    for name in CONTOURS {
        for strength in [0.0, 0.35, 0.55, 1.0] {
            for mirrored in [false, true] {
                let line = TabsPaint {
                    strength,
                    mirrored,
                    ..paint(name)
                }
                .climb([100.0, 180.0]);
                let (first, last) = (line[0], line[line.len() - 1]);
                assert!((first[1] - 27.25).abs() < 0.01 && (last[1] - 27.25).abs() < 0.01);
                assert!(first[0] <= 100.1 && last[0] >= 179.9, "{name}");
                let top = line.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
                assert!((top - 0.75).abs() < 0.01, "{name}: {top}");
            }
        }
    }
    assert_eq!(TabContour::from_name("rhombus"), None);
}

#[test]
fn an_uneven_contour_is_turned_around_from_right_to_left() {
    for name in ["uneven", "leaf", "ribbon"] {
        let there = paint(name).climb([100.0, 180.0]);
        let back = TabsPaint {
            mirrored: true,
            ..paint(name)
        }
        .climb([100.0, 180.0]);
        assert_ne!(there, back);
        for (p, q) in there.iter().zip(back.iter().rev()) {
            assert!((p[0] + q[0] - 280.0).abs() < 0.001 && p[1] == q[1]);
        }
    }
}

#[test]
fn what_cannot_be_seen_of_the_strip_cuts_the_tab_off() {
    for name in CONTOURS {
        let cut = TabsPaint {
            seen: [120.0, 170.0],
            ..paint(name)
        };
        let line = cut.climb([100.0, 180.0]);
        assert!(line.iter().all(|p| (120.0..=170.0).contains(&p[0])));
        let away = TabsPaint {
            raised: Some([400.0, 480.0]),
            ..paint(name)
        };
        let flat = TabsPaint {
            raised: None,
            ..paint(name)
        };
        let drawn = |paint| format!("{:?}", commands(paint));
        assert_eq!(drawn(away), drawn(flat));
    }
}

#[test]
fn a_narrow_tab_does_not_cross_itself() {
    for name in CONTOURS {
        let paint = TabsPaint {
            strength: 1.0,
            ..paint(name)
        };
        let [left, right] = slopes(paint.contour, [100.0, 122.0], 0.75, 27.25, 1.0);
        let crossed = left[left.len() - 1][0] > right[0][0];
        let line = paint.climb([100.0, 122.0]);
        let top: Vec<f32> = line.iter().filter(|p| p[1] < 0.76).map(|p| p[0]).collect();
        assert!(top.is_sorted(), "{name}, crossed before: {crossed}");
    }
}

#[test]
fn the_ring_keeps_its_distance_inside_the_outline() {
    for name in CONTOURS {
        let paint = paint(name);
        let away = paint.contour.ring() + 1.0;
        let ring = offset(&paint.climb([100.0, 180.0]), -away);
        assert!(ring.len() > 2, "{name}");
        for [x, y] in ring {
            assert!(
                y > 0.75 + away - 0.1 && y < 27.25 - away + 0.1,
                "{name}: {y}"
            );
            assert!((80.0..200.0).contains(&x), "{name}: {x}");
        }
    }
}

/// Beside the raised tab, at either side and in both directions.
#[test]
fn the_ring_of_another_tab_is_whole_and_keeps_clear_of_the_raised_one() {
    for name in CONTOURS {
        for strength in [0.0, 0.35, 0.55, 1.0] {
            for strip in [24.0, 28.0] {
                for (mirrored, focus) in [
                    (false, [16.0, 96.0]),
                    (true, [16.0, 96.0]),
                    (false, [104.0, 184.0]),
                    (true, [104.0, 184.0]),
                ] {
                    let raised = [120.0 - focus[0], 200.0 - focus[0]].map(|x: f32| x.round());
                    let paint = TabsPaint {
                        strength,
                        strip,
                        mirrored,
                        raised: Some(raised),
                        focus: Some(focus),
                        ..paint(name)
                    };
                    let what = format!("{name} {strength} {strip} {mirrored} {focus:?}");
                    let ring = paint.ring().expect("a ring");
                    let edge = offset(&paint.climb(raised), APART + 0.9);
                    for [x, y] in &ring {
                        let [left, right] = row(&edge, *y).unwrap();
                        assert!(*x < left || *x > right, "{what}: {x} {y}");
                    }
                    let [left, right] = width(&ring);
                    assert!(right - left > 55.0, "{what}: {left} {right}");
                    let (top, foot) = ring
                        .iter()
                        .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
                    assert!(foot - top > strip - 11.0, "{what}: {top} {foot}");
                    let drawn = commands(paint);
                    let PaintCmd::DrawPath(last) = &drawn[drawn.len() - 1] else {
                        panic!("{what}");
                    };
                    let line = last.stroke.as_ref().map(|stroke| stroke.color);
                    assert_eq!(line, Some(grey(0.4)), "{what}: it is on top");
                }
            }
        }
    }
}

#[test]
fn a_wider_ring_starts_at_the_same_place_and_none_is_drawn_without_a_width() {
    let ring = |focus_width| {
        let focus = Some([100.0, 180.0]);
        let paint = TabsPaint {
            focus,
            focus_width,
            ..paint("facets")
        };
        paint.ring()
    };
    let top = |width: f32| {
        let ring = ring(width).unwrap();
        ring.iter().fold(f32::MAX, |top, p| top.min(p[1])) - width / 2.0
    };
    assert!((top(1.0) - top(3.0)).abs() < 0.1);
    assert_eq!(ring(9.0), ring(MOST_RING_WIDTH));
    assert_eq!(ring(0.0), None);
}

#[test]
fn a_ring_that_the_raised_part_slides_over_stays_whole() {
    let still = TabsPaint {
        raised: None,
        focus: Some([100.0, 180.0]),
        ..paint("arch")
    };
    let sliding = TabsPaint {
        raised: Some([90.0, 170.0]),
        ..still.clone()
    };
    assert_eq!(sliding.ring(), still.ring());
}

#[test]
fn the_brace_leaves_room_for_the_word() {
    for strip in [24.0, 28.0, 34.0] {
        for strength in [0.0, 0.55, 1.0] {
            let paint = TabsPaint {
                strip,
                strength,
                ..paint("brace")
            };
            let line = paint.climb([100.0, 180.0]);
            // Its first slope ends at the shoulder.
            let shoulder = line[18][1];
            assert!(
                strip / 2.0 - shoulder > 9.9,
                "{strip} {strength}: {shoulder}"
            );
            assert!(shoulder > 1.5, "it still has its point");
        }
    }
}

fn fade(sides: [f32; 2], tabs: TabsPaint) -> Vec<PaintCmd> {
    let mut leaf = TabsFadeLeaf::default();
    leaf.paint_as(Some(TabsFade {
        tabs,
        ground: grey(1.0),
        sides,
    }));
    let mut commands = Vec::new();
    let size = Size {
        width: 300.0,
        height: 28.0,
    };
    leaf.paint(&mut PaintCx::new(&mut commands, size));
    assert!(check_splice(&commands).is_ok());
    commands
}

#[test]
fn a_fade_starts_at_its_side_and_ends_above_the_panels_edge() {
    let gradients = |sides| -> Vec<_> {
        let drawn = fade(sides, paint("leaf")).into_iter();
        drawn
            .filter_map(|command| match command {
                PaintCmd::DrawLinearGradient(item) => Some(item),
                _ => None,
            })
            .collect()
    };
    assert!(gradients([0.0, 0.0]).is_empty());
    let (left, right) = (gradients([0.5, 0.0]), gradients([0.0, 1.0]));
    assert_eq!((left.len(), right.len()), (1, 1));
    let (left, right) = (&left[0], &right[0]);
    assert_eq!(left.gradient.start_point.x, 0.0);
    assert_eq!(right.gradient.start_point.x, 300.0);
    for (item, part) in [(left, 0.5), (right, 1.0)] {
        assert_eq!(item.placement.bounds.max.y, 26.5);
        let alphas: Vec<f32> = item
            .gradient
            .stops
            .iter()
            .map(|stop| stop.color.a)
            .collect();
        assert_eq!(alphas, [part, 0.0]);
    }
}

#[test]
fn everything_drawn_can_be_spliced_and_only_a_change_paints_again() {
    for name in CONTOURS {
        let busy = TabsPaint {
            touched: vec![TabTouch {
                span: [20.0, 100.0],
                press: 0.5,
            }],
            focus: Some([100.0, 180.0]),
            ..paint(name)
        };
        let drawn = commands(busy);
        assert_eq!(drawn.len(), 5, "{name}");
        assert!(check_splice(&drawn).is_ok());
    }
    let mut leaf = TabsShapeLeaf::new(paint("leaf"));
    assert!(leaf.paint_dirty());
    let size = Size {
        width: 300.0,
        height: 120.0,
    };
    leaf.paint(&mut PaintCx::new(&mut Vec::new(), size));
    leaf.paint_as(paint("leaf"));
    assert!(!leaf.paint_dirty());
    leaf.paint_as(TabsPaint {
        raised: Some([101.0, 181.0]),
        ..paint("leaf")
    });
    assert!(leaf.paint_dirty());
}
