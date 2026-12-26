//! The dividers between the panes of a split.
use super::*;
use crate::divider::{Between, Divider, Share, divider};
use crate::{Orientation, POINTER_AREA_ATTRIBUTE};
use workbench::TileBranch;

/// What a pane keeps of the room that it shares with its neighbour.
const LEAST: f32 = 0.05;
/// A hundredth of that room, or a tenth with Shift.
const STEPS: (f32, f32) = (0.01, 0.1);

/// The room that a pane has along its split.
#[derive(Clone, Copy, Debug)]
pub(in super::super) enum Room {
    /// A part of what the others leave.
    Part(f32),
    /// A length that stays, as that of a rail.
    Fixed(f32),
}

impl Room {
    fn part(self) -> f32 {
        match self {
            Self::Part(part) => part.max(0.0),
            Self::Fixed(_) => 0.0,
        }
    }

    fn fixed(self) -> f32 {
        match self {
            Self::Part(_) => 0.0,
            Self::Fixed(length) => length,
        }
    }
}

/// The panes of a split with the dividers between them.
pub(in super::super) fn split_of<State, AppAction, Ev>(
    axis: SplitAxis,
    path: &[usize],
    children: &[TileBranch],
    panes: Vec<(Room, El<PaneView<State, AppAction>, State, AppAction>)>,
    on_event: &Ev,
) -> PaneView<State, AppAction>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
{
    let rooms: Vec<Room> = panes.iter().map(|(room, _)| *room).collect();
    let mut items: Vec<PaneView<State, AppAction>> = Vec::new();
    for (index, (_, pane)) in panes.into_iter().enumerate() {
        let is_last = index + 1 == children.len();
        if is_last {
            items.push(Box::new(pane));
            break;
        }
        items.push(Box::new(pane.attr("id", part(pane_part(index)))));
        items.push(divider_after(index, axis, path, children, &rooms, on_event));
    }
    let direction = match axis {
        SplitAxis::Row => "row",
        SplitAxis::Column => "column",
    };
    Box::new(with_ids(
        el::<_, State, AppAction>("div", items)
            .attr("class", "frisket-split")
            .attr(POINTER_AREA_ATTRIBUTE, "")
            .attr(
                "style",
                format!("display: flex; flex-direction: {direction};"),
            ),
    ))
}

fn pane_part(index: usize) -> String {
    format!("pane-{index}")
}

fn divider_after<State, AppAction, Ev>(
    index: usize,
    axis: SplitAxis,
    path: &[usize],
    children: &[TileBranch],
    rooms: &[Room],
    on_event: &Ev,
) -> PaneView<State, AppAction>
where
    State: 'static,
    AppAction: 'static,
    Ev: Fn(&mut State, TileEvent) + Clone + 'static,
{
    let orientation = match axis {
        SplitAxis::Row => Orientation::Vertical,
        SplitAxis::Column => Orientation::Horizontal,
    };
    let place = vec![
        (ATTR_DIVIDER, encode_pane_path(path)),
        (ATTR_DINDEX, index.to_string()),
    ];
    let two = rooms[index].part() + rooms[index + 1].part();
    let is_fixed = |room: &Room| matches!(room, Room::Fixed(_));
    if two <= 0.0 || rooms[index..index + 2].iter().any(is_fixed) {
        // A rail keeps its width, so this line has nowhere to go.
        let line = el::<_, State, AppAction>("div", ())
            .attr("class", "frisket-divider")
            .attr("role", "separator")
            .attr("aria-orientation", orientation.as_str());
        let line = place
            .into_iter()
            .fold(line, |line, (name, value)| line.attr(name, value));
        return Box::new(line);
    }
    let sum = |rooms: &[Room], of: fn(Room) -> f32| rooms.iter().map(|room| of(*room)).sum();
    let front = &rooms[..index];
    let model = Divider {
        orientation,
        share: rooms[index].part() / two,
        least: LEAST,
        steps: STEPS,
        between: Between {
            fixed: (sum(front, Room::fixed), sum(rooms, Room::fixed)),
            lines: (index, children.len() - 1),
            parts: (sum(front, Room::part), two, sum(rooms, Room::part)),
        },
        label: name_of(&children[index].tree),
        controls: part(pane_part(index)),
        class: "frisket-divider",
        attrs: place,
    };
    let split = TilePath(path.to_vec());
    let kept: Vec<f32> = children.iter().map(|branch| branch.fraction).collect();
    let on_event = on_event.clone();
    Box::new(divider(model, move |state: &mut State, Share(share)| {
        // What is shown can differ from what is kept, so the two keep what they had together.
        let mut fractions = kept.clone();
        let two = fractions[index] + fractions[index + 1];
        fractions[index] = two * share;
        fractions[index + 1] = two - fractions[index];
        let split = split.clone();
        on_event(state, TileEvent::DividerMoved { split, fractions });
    }))
}

/// What the pane in front of a divider is called: its open tab, or that of the first in it.
fn name_of(tree: &TileTree) -> String {
    match tree {
        TileTree::Stack(stack) => {
            let open = stack.tabs.get(stack.active);
            open.map_or_else(|| "Pane".into(), |tile| tile.title.clone())
        },
        TileTree::Split { children, .. } => children
            .first()
            .map_or_else(|| "Pane".into(), |branch| name_of(&branch.tree)),
    }
}

#[cfg(test)]
#[path = "dividers/tests.rs"]
mod tests;
