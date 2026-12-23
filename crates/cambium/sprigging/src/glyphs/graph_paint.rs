use std::collections::{HashMap, HashSet};

use super::*;
use crate::PathData;

const SMALLEST_MARK: f32 = 2.5;

#[derive(Default)]
struct Dots {
    taken: HashSet<(i32, i32)>,
    path: Path,
}

impl GraphCanvas {
    fn edge_path(&self, size: Size) -> PathData {
        let end = |index: u32| self.node_local_position(index as usize, size);
        let every = self.edges.len().div_ceil(self.most_edges.max(1)).max(1);
        self.edges
            .iter()
            .step_by(every)
            .filter_map(|&(from, to)| Some((end(from)?, end(to)?)))
            .fold(Path::new(), |path, (from, to)| {
                path.move_to(from.0, from.1).line_to(to.0, to.1)
            })
            .build()
    }

    fn node_paths(&self, size: Size) -> Vec<(ColorF, PathData)> {
        let spacing = self.node_spacing.max(0.01);
        let mut colors: HashMap<[u32; 4], usize> = HashMap::new();
        let mut dots: Vec<(ColorF, Dots)> = Vec::new();
        for node in &self.nodes {
            let Some((x, y)) = self.place(node, size) else {
                continue;
            };
            let ColorF { r, g, b, a } = node.color;
            let group = *colors
                .entry([r, g, b, a].map(f32::to_bits))
                .or_insert_with(|| {
                    dots.push((node.color, Dots::default()));
                    dots.len() - 1
                });
            let Dots { taken, path } = &mut dots[group].1;
            if taken.insert(((x / spacing) as i32, (y / spacing) as i32)) {
                *path = std::mem::take(path).add_circle(x, y, self.node_radius);
            }
        }
        dots.into_iter()
            .map(|(color, dots)| (color, dots.path.build()))
            .collect()
    }

    fn paint_emphasis(&self, cx: &mut PaintCx<'_>, size: Size) {
        let at = |index: Option<u32>| {
            let node = self.nodes.get(index? as usize)?;
            Some((node, self.place(node, size)?))
        };
        let radius = self.node_radius.max(SMALLEST_MARK);
        if let Some((node, (x, y))) = at(self.hovered) {
            let mut wash = node.color;
            wash.a *= 0.24;
            cx.fill_path(Path::circle(x, y, radius * 1.9), wash);
        }
        for (index, color, gap, width) in [
            (self.selected, self.selection_color, 2.0, 1.5),
            (self.focus, self.focus_color, 4.0, 1.0),
        ] {
            if let Some((node, (x, y))) = at(index) {
                if radius > self.node_radius {
                    cx.fill_path(Path::circle(x, y, radius), node.color);
                }
                cx.stroke_path(Path::circle(x, y, radius + gap), round_stroke(color, width));
            }
        }
    }
}

impl Leaf for GraphCanvas {
    fn accessibility(&self, node: &mut accesskit::Node) {
        node.set_role(accesskit::Role::GraphicsObject);
        if node.label().is_none() {
            node.set_label(format!(
                "graph: {} nodes, {} links",
                self.nodes.len(),
                self.edges.len() + self.relations.len()
            ));
        }
    }

    fn measure(&mut self, _known: SizeHint, _available: SizeHint) -> Size {
        self.intrinsic
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let s = cx.size();
        cx.push_clip_rect(0.0, 0.0, s.width, s.height);
        let inset = self.node_radius + self.edge_width;
        for polygon in &self.atlas_polygons {
            if polygon.points.len() < 3 {
                continue;
            }
            let mut path = Path::new();
            for (index, &(x, y)) in polygon.points.iter().enumerate() {
                path = if index == 0 {
                    path.move_to(x, y)
                } else {
                    path.line_to(x, y)
                };
            }
            let path = path.close().build();
            cx.fill_path(path.clone(), polygon.fill);
            if let Some(stroke) = polygon.stroke {
                cx.stroke_path(path, round_stroke(stroke, polygon.stroke_width.max(0.1)));
            }
        }
        for compound in &self.atlas_paths {
            let mut path = Path::new();
            let mut meaningful = false;
            for contour in &compound.contours {
                if contour.len() < 3 {
                    continue;
                }
                meaningful = true;
                for (index, &(x, y)) in contour.iter().enumerate() {
                    path = if index == 0 {
                        path.move_to(x, y)
                    } else {
                        path.line_to(x, y)
                    };
                }
                path = path.close();
            }
            if !meaningful {
                continue;
            }
            let path = path.build();
            cx.fill_path(path.clone(), compound.fill);
            if let Some(stroke) = compound.stroke {
                cx.stroke_path(path, round_stroke(stroke, compound.stroke_width.max(0.1)));
            }
        }
        let edges = self.edge_path(s);
        if !edges.commands.is_empty() {
            cx.stroke_path(edges, round_stroke(self.edge_color, self.edge_width));
        }
        for relation in &self.relations {
            if relation.points.len() < 2 {
                continue;
            }
            let points = relation
                .points
                .iter()
                .map(|point| self.viewport.project(*point, s, inset))
                .collect::<Vec<_>>();
            let heavy = relation.emphasized || relation.line == RelationLine::Heavy;
            let contribution = if relation.strength.is_finite() {
                relation.strength.max(1.0).sqrt().min(4.0)
            } else {
                1.0
            };
            let mut stroke = round_stroke(
                if relation.emphasized {
                    self.selection_color
                } else {
                    self.edge_color
                },
                if heavy {
                    self.edge_width * contribution.max(2.0)
                } else {
                    self.edge_width * contribution
                },
            );
            stroke.dash = match relation.line {
                RelationLine::Dashed => Some(vec![6.0, 4.0]),
                RelationLine::Dotted => Some(vec![0.5, 3.5]),
                RelationLine::Solid | RelationLine::Heavy => None,
            }
            .map(|intervals| DashPattern {
                intervals,
                offset: 0.0,
            });
            let mark_stroke = round_stroke(
                if relation.emphasized {
                    self.selection_color
                } else {
                    self.edge_color
                },
                self.edge_width.max(1.5),
            );
            cx.stroke_path(Path::polyline(&points), stroke);
            for mark in relation_mark_paths(
                &points,
                relation.start_arrow,
                relation.end_arrow,
                relation.opposed,
            ) {
                cx.stroke_path(Path::polyline(&mark), mark_stroke.clone());
            }
        }
        for (color, dots) in self.node_paths(s) {
            cx.fill_path(dots, color);
        }
        self.paint_emphasis(cx, s);
        cx.pop_clip();
        self.dirty = false;
    }

    fn paint_dirty(&self) -> bool {
        self.dirty
    }
}
