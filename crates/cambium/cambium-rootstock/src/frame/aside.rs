//! What hangs off something and opens over the rest stays in view.
use cambium::{OpenOver, Shift};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::TextDirection;

use super::*;
use crate::OwnedLayout;
use crate::owned_layout::Room;
use placing::{Open, Span};

#[path = "aside/placing.rs"]
mod placing;

/// How an open layer was last placed.
#[derive(Clone, Debug)]
pub(crate) struct Placed {
    /// What gives it room, where its styles put it, and what it opened from. Scrolling changes
    /// none of that, so that it stays where it is.
    by: Vec<i32>,
    /// How tall it is without a limit, and the limit.
    full: f32,
    limit: Option<f32>,
}

/// A menu may open another one, which its own move takes along.
const PASSES: usize = 3;

const MARGINS: [&str; 4] = ["margin-left", "margin-right", "margin-top", "margin-bottom"];
const AROUND: [&str; 4] = [
    "padding-top",
    "padding-bottom",
    "border-top-width",
    "border-bottom-width",
];

/// What decides where an open layer goes, unless it lies in the flow.
fn measure(
    layout: &OwnedLayout,
    dom: &ScriptedDom,
    view: &crate::WindowDom<'_>,
    layer: &OpenOver,
    (all, was): (&[OpenOver], Option<&Placed>),
) -> Option<(Vec<i32>, Open)> {
    let node = layer.node;
    if layout.computed_value(node, "position").as_deref() != Some("absolute") {
        return None;
    }
    let parent = dom.parent(node)?;
    let (x, y, width, tall) = layout.painted_rect(view, node)?;
    let from = layout.painted_rect(view, parent)?;
    let (by_x, by_y) = layer.shift.by;
    let at = [Span(x - by_x, width), Span(y - by_y, tall)];
    let from = [Span(from.0, from.2), Span(from.1, from.3)];
    let begins = if at[1].hangs_from(from[1]) {
        from[1]
    } else {
        Span(at[1].0, 1.0)
    };
    let near = [from[0], begins].map(|span| (span.0, span.1));
    let Room { seen: room, by } = layout.room_around(view, node, near);
    let full = match was.and_then(|was| Some((was.full, was.limit?))) {
        Some((full, limit)) if layer.shift.height.is_some() && tall > limit - 1.0 => full.max(tall),
        _ => tall,
    };
    // One that hasn't been moved goes on to the side that the one it opened from has gone to.
    let mut around = std::iter::successors(Some(node), |at| dom.parent(*at));
    let led = around.find_map(|at| {
        let other = all.iter().find(|other| other.node == at)?;
        Some(other.shift.by.0).filter(|by| *by != 0.0)
    });
    let (across_page, from_page) = (layout.page_rect(node)?, layout.page_rect(parent)?);
    let mut by: Vec<_> = by.iter().flat_map(|by| [by.0, by.1, by.2, by.3]).collect();
    by.extend([
        across_page.0 - by_x,
        across_page.1 - by_y,
        width,
        full,
        from_page.0,
        from_page.1,
        from[0].1,
        from[1].1,
    ]);
    let open = Open {
        at,
        full,
        from,
        room: [Span(room.0, room.2), Span(room.1, room.3)],
        led: (led.unwrap_or(0.0), by_y),
        reads_from_right: TextDirection::of(dom, node) == TextDirection::Rtl,
    };
    Some((by.iter().map(|px| px.round() as i32).collect(), open))
}

fn differs(one: Shift, other: Shift) -> bool {
    let apart = |one: f32, other: f32| (one - other).abs() > 0.5;
    apart(one.by.0, other.by.0)
        || apart(one.by.1, other.by.1)
        || match (one.height, other.height) {
            (Some(one), Some(other)) => apart(one, other),
            (one, other) => one != other,
        }
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// Moves an open layer back in where it sticks out, and lays out once more.
    pub(super) fn keep_layers_in_view(&mut self, muts: &mut Vec<DomMutation<NodeId>>) {
        let retain = !self.options.force_full_dom_layout;
        let (Some(runner), Some(layout)) = (self.s.runner.as_mut(), self.s.layout.as_mut()) else {
            return;
        };
        let (width, height) = self.s.layout_size;
        for _ in 0..PASSES {
            let layers = runner.open_layers();
            let placed = &mut self.s.placed_layers;
            placed.retain(|node, _| layers.iter().any(|layer| layer.node == *node));
            let mut moves = Vec::new();
            {
                let dom = runner.dom();
                let dom = dom.borrow();
                let view = crate::WindowDom::new(&dom, runner.mount());
                for layer in &layers {
                    let node = layer.node;
                    let was = placed.get(&node);
                    let measured = measure(layout, &dom, &view, layer, (&layers, was));
                    let Some((by, open)) = measured else {
                        continue;
                    };
                    if was.is_some_and(|was| was.by == by) {
                        continue;
                    }
                    let mut shift = if layer.pops_up {
                        open.shift()
                    } else {
                        open.slide()
                    };
                    let (full, limit) = (open.full, shift.height);
                    placed.insert(node, Placed { by, full, limit });
                    let px = |property| layout.computed_px(node, property);
                    if layout.computed_value(node, "box-sizing").as_deref() != Some("border-box") {
                        let around: f32 = AROUND.map(px).iter().sum();
                        shift.height = limit.map(|limit| (limit - around).max(0.0));
                    }
                    if differs(shift, layer.shift) {
                        moves.push((node, shift, MARGINS.map(px)));
                    }
                }
            }
            if moves.is_empty() {
                return;
            }
            for (node, shift, margins) in moves {
                runner.move_layer(node, shift, margins);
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
