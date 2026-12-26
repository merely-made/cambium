use genet_scripted_dom::NodeId;

use crate::Host;
use crate::meristem_bounds::RootView;
use crate::{Box2, Direction, score};

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    fn focusable_boxes(&self) -> (Option<NodeId>, Vec<(NodeId, Box2)>) {
        let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_ref()) else {
            return (None, Vec::new());
        };
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        let boxes = runner
            .focusables()
            .into_iter()
            .filter_map(|node| {
                let (x, y, w, h) = layout.painted_rect(&view, node)?;
                (w > 0.0 && h > 0.0).then_some((node, Box2 { x, y, w, h }))
            })
            .collect();
        (runner.focus(), boxes)
    }

    pub fn focus_spatial(&mut self, dir: Direction) -> bool {
        let (focused, boxes) = self.focusable_boxes();
        if boxes.is_empty() {
            return false;
        }
        let target = match focused.and_then(|f| boxes.iter().find(|(n, _)| *n == f)) {
            Some(&(_, from)) => boxes
                .iter()
                .filter(|(node, _)| Some(*node) != focused)
                .filter_map(|&(node, b)| score(from, b, dir).map(|s| (node, s)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(node, _)| node),
            None => boxes
                .iter()
                .min_by(|a, b| {
                    let (ax, ay) = a.1.centre();
                    let (bx, by) = b.1.centre();
                    (ay, ax)
                        .partial_cmp(&(by, bx))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(node, _)| *node),
        };
        let Some(target) = target else {
            return false;
        };
        if Some(target) == focused {
            return false;
        }
        if let Some(runner) = self.s.runner.as_mut() {
            runner.show_focus();
            runner.set_focus(Some(target));
        }
        self.hover();
        self.after_dispatch();
        true
    }
}
