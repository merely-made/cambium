//! What shows that something has the focus.
use std::collections::HashMap;
use std::ops::Range;

use cambium::preferences::{Motion, Preferences};
use paint_list_api::PaintCmd;
use sprigging::RenderedLeaves;
use uxtree::conformance::{Contrast, Seen};
use uxtree::envelope::TreeAddress;

use super::Painted;
use super::reach::{is_field, is_hidden, over};
use super::seen::{ENOUGH, SEEN, look_over, ratio};
use super::window::Window;
use crate::button_shapes::is_drawn;
use crate::meristem_bounds::RootView;
use crate::owned_layout::{ScrollAlign, custom_leaf_key};
use crate::{Host, HostTree, Interaction, NodeId, OwnedLayout};

#[derive(Default)]
pub(super) struct Marks {
    /// What is altogether under something else, and under what.
    pub(super) covered: Vec<(TreeAddress, String)>,
    /// What looks the same with the focus and without.
    pub(super) unmarked: Vec<TreeAddress>,
    pub(super) contrasts: Vec<(TreeAddress, Contrast)>,
    /// Whether some lie over a picture, or something else that the commands don't tell.
    pub(super) in_part: bool,
}

/// How far everything in a layout is scrolled.
struct Place {
    elements: HashMap<NodeId, (f32, f32)>,
    window: (f32, f32),
}

impl Place {
    fn of(layout: &OwnedLayout) -> Self {
        Self {
            elements: layout.element_scroll().clone(),
            window: layout.viewport_scroll(),
        }
    }

    fn go(self, window: &Window<'_>, layout: &mut OwnedLayout) {
        layout.set_element_scroll(window.dom, self.elements);
        layout.set_viewport_scroll(self.window);
    }
}

/// A view in which nothing has the focus.
struct Resting {
    painted: Painted,
    /// The buttons that are drawn as leaves.
    drawn: RenderedLeaves,
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// Gives each stop of the Tab key the focus as a key does, and looks at what that changes, in
    /// a layout that nobody sees. In a field the caret is a mark.
    pub(super) fn focus_marks(
        &self,
        window: &Window<'_>,
        layout: &mut OwnedLayout,
        stops: &[NodeId],
    ) -> Option<Marks> {
        let mut marks = Marks::default();
        let mut open = Vec::new();
        Place::of(window.layout).go(window, layout);
        for stop in stops {
            layout.focus_into_view(window.dom, *stop);
            match self.cover_of(window, layout, *stop)? {
                Some(by) => marks.covered.push((window.address(*stop), by)),
                None if window.said(*stop).is_none_or(is_field) => {},
                None => open.push((*stop, Place::of(layout))),
            }
        }
        // As many as fit share a view, which is painted once without the focus.
        let mut shared: Option<Resting> = None;
        for (stop, place) in open {
            if !window.through(layout).is_whole(stop) {
                let moved = layout.scroll_into_view(window.dom, stop, ScrollAlign::Start);
                shared = shared.filter(|_| moved.is_empty());
            }
            let before = match shared.take() {
                Some(before) => before,
                None => self.without_focus(window, layout)?,
            };
            let mut mark = self.mark_of(window, layout, &before, stop)?;
            shared = Some(before);
            if mark.is_none_or(|mark| mark <= SEEN) {
                // Another view than a key would bring may hide it.
                place.go(window, layout);
                let before = self.without_focus(window, layout)?;
                mark = self.mark_of(window, layout, &before, stop)?;
                shared = Some(before);
            }
            let address = window.address(stop);
            match mark {
                Some(ratio) if ratio > SEEN => {
                    let of = Seen::FocusMark;
                    marks.contrasts.push((address, Contrast { of, ratio }));
                },
                // What paints itself may mark itself.
                Some(_) if custom_leaf_key(window.dom, stop).is_none() => {
                    marks.unmarked.push(address);
                },
                _ => marks.in_part = true,
            }
        }
        Some(marks)
    }

    /// Under what a stop lies altogether, if it does. What can be seen through covers nothing.
    fn cover_of(
        &self,
        window: &Window<'_>,
        layout: &mut OwnedLayout,
        stop: NodeId,
    ) -> Option<Option<String>> {
        let Some(cover) = over(&window.through(layout), stop) else {
            return Some(None);
        };
        let painted = self.painted_with(layout, &RenderedLeaves::new())?;
        Some(is_hidden(&window.through(layout), &painted, stop).then_some(cover))
    }

    fn without_focus(&self, window: &Window<'_>, layout: &mut OwnedLayout) -> Option<Resting> {
        layout.set_interaction(window.dom, Interaction::default());
        let drawn = self.drawn_buttons(window, layout);
        let painted = self.painted_with(layout, &drawn)?;
        Some(Resting { painted, drawn })
    }

    pub(super) fn drawn_buttons(
        &self,
        window: &Window<'_>,
        layout: &mut OwnedLayout,
    ) -> RenderedLeaves {
        let leaves = self.s.leaf_presence.nodes();
        self.s.button_shapes.still(window.dom, layout, leaves)
    }

    /// How far a stop with the focus stands out from the same without. None when nobody can tell.
    fn mark_of(
        &self,
        window: &Window<'_>,
        layout: &mut OwnedLayout,
        before: &Resting,
        stop: NodeId,
    ) -> Option<Option<f64>> {
        let focus = Interaction {
            focused: Some(stop),
            focus_shows: true,
            ..Interaction::default()
        };
        layout.set_interaction(window.dom, focus);
        let own = is_drawn(window.dom, stop).then(|| self.drawn_buttons(window, layout));
        let after = self.painted_with(layout, own.as_ref().unwrap_or(&before.drawn))?;
        Some(mark(&before.painted, &after))
    }

    /// Another layout of the window, in which nothing moves by itself.
    pub(super) fn still_layout(&self, window: &Window<'_>) -> OwnedLayout {
        let still = Preferences {
            motion: Motion::Reduced,
            ..self.s.preferences
        };
        self.fresh_layout(window.dom, still, self.s.layout_size)
    }
}

/// How far one painting is from the other, where it is so the most.
fn mark(before: &Painted, after: &Painted) -> Option<f64> {
    let [gone, new] = changed(&before.commands, &after.commands);
    let places = before.canvas.places(gone).chain(after.canvas.places(new));
    let (mut most, mut is_known) = (1.0_f64, true);
    for bounds in places {
        let parts = [&before.canvas, &after.canvas].map(|canvas| (canvas, canvas.part(bounds)));
        let [left, top, right, bottom] = bounds;
        look_over((left, top, right - left, bottom - top), |at| {
            let colors = parts
                .each_ref()
                .map(|(canvas, part)| canvas.before(part, usize::MAX, at));
            match colors {
                [Some(before), Some(after)] => most = most.max(ratio(before, after)),
                _ => is_known = false,
            }
        });
        if most >= ENOUGH {
            return Some(most);
        }
    }
    is_known.then_some(most)
}

/// The commands between which two lists differ.
fn changed(one: &[PaintCmd], other: &[PaintCmd]) -> [Range<usize>; 2] {
    let is_same = |(one, other): &(&PaintCmd, &PaintCmd)| one == other;
    let ahead = one.iter().zip(other).take_while(is_same).count();
    let rest = one[ahead..].iter().rev().zip(other[ahead..].iter().rev());
    let behind = rest.take_while(is_same).count();
    [one, other].map(|list| ahead..list.len() - behind)
}
