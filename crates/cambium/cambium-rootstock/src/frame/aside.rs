//! What hangs off something and opens over the rest stays between the sides of the window.
use super::*;

/// What decides where an open layer goes: the widths of the window and of the layer, and where its
/// styles put it. Scrolling doesn't change any of it.
type Placing = (i32, i32, i32);

/// A menu may open another one, which its own move takes along.
const PASSES: usize = 3;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// Moves an open layer back in where it sticks out at a side, and lays out once more.
    pub(super) fn keep_layers_inside(&mut self, muts: &mut Vec<DomMutation<NodeId>>) {
        let retain = !self.options.force_full_dom_layout;
        let (Some(runner), Some(layout)) = (self.s.runner.as_mut(), self.s.layout.as_mut()) else {
            return;
        };
        let (width, height) = self.s.layout_size;
        for _ in 0..PASSES {
            let layers = runner.open_layers();
            let placed = &mut self.s.placed_layers;
            placed.retain(|node, _| layers.iter().any(|(layer, _)| layer == node));
            let mut moves = Vec::new();
            {
                let dom = runner.dom();
                let dom = dom.borrow();
                let view = crate::WindowDom::new(&dom, runner.mount());
                for (node, moved) in layers {
                    let value = |property| layout.computed_value(node, property);
                    if value("position").as_deref() != Some("absolute") {
                        continue;
                    }
                    let (Some((start, across)), Some(shown)) =
                        (layout.start_and_width(node), layout.painted_rect(&view, node))
                    else {
                        continue;
                    };
                    let placing: Placing = (
                        width.round() as i32,
                        across.round() as i32,
                        (start - moved).round() as i32,
                    );
                    if placed.insert(node, placing) == Some(placing) {
                        continue;
                    }
                    let from = shown.0 - moved;
                    let by = from.min(width - across).max(0.0) - from;
                    if (by - moved).abs() > 0.5 {
                        let margin = |property| {
                            let value = value(property)?;
                            value.strip_suffix("px")?.parse().ok()
                        };
                        let margin = |property| margin(property).unwrap_or(0.0);
                        moves.push((node, by, (margin("margin-left"), margin("margin-right"))));
                    }
                }
            }
            if moves.is_empty() {
                return;
            }
            for (node, by, margins) in moves {
                runner.move_layer(node, by, margins);
            }
            let mut moved = Vec::new();
            runner.drain_mutations(&mut moved);
            let dom = runner.dom();
            let dom = dom.borrow();
            let view = crate::WindowDom::new(&dom, runner.mount());
            layout.rebuild(&view, width, height, &moved, retain);
            muts.extend(moved);
        }
    }
}
