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
        let line = paint(name).climb([100.0, 180.0]);
        let ring = offset(&line, -RING);
        assert!(ring.len() > 2, "{name}");
        for [x, y] in ring {
            assert!(
                y > 0.75 + RING - 0.1 && y < 27.25 - RING + 0.1,
                "{name}: {y}"
            );
            assert!((80.0..200.0).contains(&x), "{name}: {x}");
        }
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
