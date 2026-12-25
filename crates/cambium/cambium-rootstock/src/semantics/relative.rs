use super::SemanticProjection;
use accesskit::{Affine, Node, NodeId as A11yNodeId, Rect, TreeUpdate, Vec2};
use std::collections::HashMap;

pub(crate) fn origin(absolute: Option<Rect>, parent: (f64, f64)) -> (f64, f64) {
    absolute.map_or(parent, |rect| (rect.x0, rect.y0))
}

pub(crate) fn place(node: &mut Node, absolute: Option<Rect>, parent: (f64, f64)) {
    let Some(rect) = absolute else {
        node.clear_transform();
        node.clear_bounds();
        return;
    };
    let offset = (rect.x0 - parent.0, rect.y0 - parent.1);
    if offset == (0.0, 0.0) {
        node.clear_transform();
    } else {
        node.set_transform(Affine::translate(Vec2::new(offset.0, offset.1)));
    }
    node.set_bounds(Rect::new(0.0, 0.0, rect.width(), rect.height()));
}

/// Scrolls what a node holds by moving its own space, so its children can stay where they are.
pub(crate) fn scroll(node: &mut Node, by: (f64, f64)) {
    let Some(bounds) = node.bounds().filter(|_| by != (0.0, 0.0)) else {
        return;
    };
    let by = Vec2::new(by.0, by.1);
    let place = node.transform().copied().unwrap_or_default();
    node.set_transform(place * Affine::translate(-by));
    node.set_bounds(bounds + by);
}

pub(crate) fn translation(node: &Node) -> (f64, f64) {
    node.transform().map_or((0.0, 0.0), |transform| {
        let [_, _, _, _, x, y] = transform.as_coeffs();
        (x, y)
    })
}

pub(crate) fn make_relative(tree: &mut TreeUpdate) {
    let Some(root) = tree.tree.as_ref().map(|info| info.root) else {
        return;
    };
    let index: HashMap<_, _> = tree
        .nodes
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i))
        .collect();
    let mut pending = vec![(root, (0.0, 0.0))];
    while let Some((id, parent)) = pending.pop() {
        let Some(&i) = index.get(&id) else {
            continue;
        };
        let node = &mut tree.nodes[i].1;
        let absolute = node.bounds();
        place(node, absolute, parent);
        let here = origin(absolute, parent);
        pending.extend(node.children().iter().map(|child| (*child, here)));
    }
}

impl SemanticProjection {
    /// Where a node is painted: left, top, width and height in the window.
    pub fn painted_place(&self, id: u64) -> Option<[f32; 4]> {
        let place = self.absolute_bounds(A11yNodeId(id))?;
        let (width, height) = (place.width(), place.height());
        Some([place.x0, place.y0, width, height].map(|side| side as f32))
    }

    pub fn absolute_bounds(&self, id: A11yNodeId) -> Option<Rect> {
        let mut parents = HashMap::new();
        let mut nodes = HashMap::new();
        for (node_id, node) in &self.tree.nodes {
            nodes.insert(*node_id, node);
            for child in node.children() {
                parents.insert(*child, *node_id);
            }
        }
        let bounds = nodes.get(&id)?.bounds()?;
        let (mut x, mut y) = (0.0, 0.0);
        let mut at = Some(id);
        while let Some(node) = at.and_then(|at| nodes.get(&at)) {
            let (dx, dy) = translation(node);
            x += dx;
            y += dy;
            at = at.and_then(|at| parents.get(&at).copied());
        }
        Some(Rect::new(
            bounds.x0 + x,
            bounds.y0 + y,
            bounds.x1 + x,
            bounds.y1 + y,
        ))
    }
}
