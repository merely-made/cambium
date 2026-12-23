use super::*;
use paint_list_api::PaintCmd;

fn white() -> ColorF {
    ColorF {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    }
}

fn paint_of(leaf: &mut dyn Leaf, w: f32, h: f32) -> Vec<PaintCmd> {
    let mut cmds = Vec::new();
    let mut cx = PaintCx::new(
        &mut cmds,
        Size {
            width: w,
            height: h,
        },
    );
    leaf.paint(&mut cx);
    cmds
}

fn count(cmds: &[PaintCmd], pred: impl Fn(&PaintCmd) -> bool) -> usize {
    cmds.iter().filter(|c| pred(c)).count()
}

fn starts(command: &PaintCmd) -> usize {
    let PaintCmd::DrawPath(item) = command else {
        panic!("a path, not {command:?}")
    };
    let moves = |c: &&_| matches!(c, paint_list_api::items::PathCommand::MoveTo(_));
    item.path.commands.iter().filter(moves).count()
}

fn row_of(count: usize, color: impl Fn(usize) -> ColorF) -> Vec<GraphGlyphNode> {
    (0..count)
        .map(|at| GraphGlyphNode {
            x: at as f32 / (count - 1) as f32,
            y: 0.5,
            color: color(at),
        })
        .collect()
}

#[test]
fn a_crowded_graph_paints_one_path_a_color_and_no_more_than_its_limits() {
    let size = Size {
        width: 102.0,
        height: 20.0,
    };
    let black = ColorF {
        r: 0.0,
        ..white()
    };
    let nodes = row_of(100_001, |at| if at % 2 == 0 { white() } else { black });
    let edges = (0..100_000).map(|at| (at, at + 1)).collect();
    let mut canvas = GraphCanvas::new(nodes, edges, size);
    canvas.node_radius = 1.0;
    canvas.edge_width = 0.0;
    canvas.node_spacing = 1.0;
    canvas.most_edges = 300;
    canvas.set_emphasis(Some(100_000), None, None);
    let cmds = paint_of(&mut canvas, size.width, size.height);
    let [_, edges, whites, blacks, dot, ring, _] = cmds.as_slice() else {
        panic!("{} commands", cmds.len())
    };
    assert_eq!(starts(dot), 1);
    assert_eq!(starts(edges), 300);
    assert_eq!((starts(whites), starts(blacks)), (101, 100));
    let PaintCmd::DrawPath(ring) = ring else {
        panic!("the last of 100,001 nodes keeps its ring")
    };
    assert_eq!(ring.stroke.as_ref().unwrap().color, canvas.selection_color);

    canvas.most_edges = usize::MAX;
    canvas.node_spacing = 0.0;
    let cmds = paint_of(&mut canvas, size.width, size.height);
    assert_eq!(starts(&cmds[1]), 100_000);
}

#[test]
fn the_nearest_node_is_found_within_reach() {
    let size = Size {
        width: 107.0,
        height: 60.0,
    };
    let canvas = GraphCanvas::new(row_of(11, |_| white()), Vec::new(), size);
    let at = |index| canvas.node_local_position(index, size).unwrap();
    assert!((at(3).0 - at(2).0 - 10.0).abs() < 0.01);
    let near = |dx, dy, within| {
        let (x, y) = at(2);
        canvas.nearest_node((x + dx, y + dy), size, within)
    };
    assert_eq!(near(4.0, 2.0, 5.0), Some(2));
    assert_eq!(near(6.0, 0.0, 5.0), Some(3));
    assert_eq!(near(0.0, 5.5, 5.0), None);
}

#[test]
fn a_node_without_a_place_is_left_out_with_its_edges() {
    let size = Size {
        width: 100.0,
        height: 20.0,
    };
    let mut nodes = row_of(4, |_| white());
    nodes[1].x = f32::NAN;
    nodes[2].y = f32::INFINITY;
    let mut canvas = GraphCanvas::new(nodes, vec![(0, 1), (2, 3), (0, 3)], size);
    canvas.set_emphasis(Some(1), Some(2), Some(1));
    let cmds = paint_of(&mut canvas, size.width, size.height);
    let [_, edges, dots, _] = cmds.as_slice() else {
        panic!("{} commands", cmds.len())
    };
    assert_eq!((starts(edges), starts(dots)), (1, 2));
    assert_eq!(canvas.node_local_position(1, size), None);
    assert_eq!(canvas.nearest_node((0.0, 0.0), size, 1.0e6), Some(0));
}

#[test]
fn graph_glyph_paints_edges_under_nodes() {
    let mut g = GraphGlyph::new(
        vec![
            GraphGlyphNode {
                x: 0.0,
                y: 0.0,
                color: white(),
            },
            GraphGlyphNode {
                x: 1.0,
                y: 0.5,
                color: white(),
            },
            GraphGlyphNode {
                x: 0.5,
                y: 1.0,
                color: white(),
            },
        ],
        vec![(0, 1), (1, 2), (7, 0)],
        Size {
            width: 20.0,
            height: 20.0,
        },
    );
    let cmds = paint_of(&mut g, 20.0, 20.0);
    let strokes = count(
        &cmds,
        |c| matches!(c, PaintCmd::DrawPath(p) if p.stroke.is_some()),
    );
    let fills = count(
        &cmds,
        |c| matches!(c, PaintCmd::DrawPath(p) if p.fill.is_some()),
    );
    assert_eq!((strokes, fills), (1, 1), "one path of edges, one of nodes");
    assert_eq!(starts(&cmds[1]), 2, "two in-range edges");
    assert_eq!(starts(&cmds[2]), 3, "three node circles");
    assert!(matches!(&cmds[0], PaintCmd::PushClip(_)));
    assert!(matches!(cmds.last(), Some(PaintCmd::PopClip)));
    assert!(matches!(&cmds[1], PaintCmd::DrawPath(p) if p.stroke.is_some()));
    assert!(!g.paint_dirty());
}

#[test]
fn graph_canvas_camera_and_emphasis_share_one_paint_path() {
    let mut canvas = GraphCanvas::new(
        vec![GraphGlyphNode {
            x: 0.25,
            y: 0.5,
            color: white(),
        }],
        Vec::new(),
        Size {
            width: 100.0,
            height: 60.0,
        },
    );
    canvas.set_viewport(GraphViewport {
        pan: (0.1, 0.0),
        zoom: 2.0,
    });
    canvas.set_emphasis(Some(0), Some(0), Some(0));
    let local = canvas
        .node_local_position(
            0,
            Size {
                width: 100.0,
                height: 60.0,
            },
        )
        .expect("projected node");
    assert!(local.0 < 50.0, "zoom and pan project through the camera");

    let cmds = paint_of(&mut canvas, 100.0, 60.0);
    assert_eq!(
        count(&cmds, |cmd| matches!(cmd, PaintCmd::DrawPath(_))),
        4,
        "node + hover wash + selection ring + focus ring"
    );
}

#[test]
fn graph_canvas_paints_authored_and_fanned_routes_as_polylines() {
    let mut canvas = GraphCanvas::new(
        Vec::new(),
        Vec::new(),
        Size {
            width: 100.0,
            height: 60.0,
        },
    );
    canvas.set_relations(vec![
        GraphGlyphRelation {
            start_arrow: false,
            end_arrow: false,
            opposed: false,
            strength: 1.0,
            points: vec![(0.1, 0.5), (0.5, 0.25), (0.9, 0.5)],
            emphasized: false,
            line: RelationLine::Dashed,
        },
        GraphGlyphRelation {
            start_arrow: false,
            end_arrow: false,
            opposed: false,
            strength: 1.0,
            points: vec![(0.1, 0.5), (0.5, 0.75), (0.9, 0.5)],
            emphasized: true,
            line: RelationLine::Solid,
        },
    ]);

    let cmds = paint_of(&mut canvas, 100.0, 60.0);
    assert_eq!(
        count(
            &cmds,
            |cmd| matches!(cmd, PaintCmd::DrawPath(path) if path.stroke.is_some())
        ),
        2,
        "each relation remains a separately painted route"
    );
    let dashes: Vec<bool> = cmds
        .iter()
        .filter_map(|cmd| match cmd {
            PaintCmd::DrawPath(path) => path.stroke.as_ref().map(|s| s.dash.is_some()),
            _ => None,
        })
        .collect();
    assert_eq!(dashes, [true, false]);
}

#[test]
fn meter_paints_track_fill_peak_and_gates_on_change() {
    let mut m = Meter::new(
        true,
        Size {
            width: 8.0,
            height: 40.0,
        },
    );
    m.set_level(0.5, Some(0.8));
    let cmds = paint_of(&mut m, 8.0, 40.0);
    assert_eq!(
        count(&cmds, |c| matches!(c, PaintCmd::DrawRect(_))),
        3,
        "track + fill + peak"
    );
    assert!(!m.paint_dirty());
    m.set_level(0.5, Some(0.8));
    assert!(!m.paint_dirty(), "same level does not dirty");
    m.set_level(0.6, Some(0.8));
    assert!(m.paint_dirty(), "changed level dirties");
}

#[test]
fn meter_at_zero_paints_track_only() {
    let mut m = Meter::new(
        false,
        Size {
            width: 40.0,
            height: 8.0,
        },
    );
    m.set_level(0.0, None);
    let cmds = paint_of(&mut m, 40.0, 8.0);
    assert_eq!(count(&cmds, |c| matches!(c, PaintCmd::DrawRect(_))), 1);
}

#[test]
fn knob_paints_track_value_needle_and_clamps() {
    let mut k = Knob::new(Size {
        width: 24.0,
        height: 24.0,
    });
    k.set_value(1.7);
    assert_eq!(k.value(), 1.0, "clamped");
    let cmds = paint_of(&mut k, 24.0, 24.0);
    let strokes = count(
        &cmds,
        |c| matches!(c, PaintCmd::DrawPath(p) if p.stroke.is_some()),
    );
    assert_eq!(strokes, 3, "track arc + value arc + needle");

    let mut k0 = Knob::new(Size {
        width: 24.0,
        height: 24.0,
    });
    let cmds0 = paint_of(&mut k0, 24.0, 24.0);
    let strokes0 = count(
        &cmds0,
        |c| matches!(c, PaintCmd::DrawPath(p) if p.stroke.is_some()),
    );
    assert_eq!(strokes0, 2, "track + needle only");
}
