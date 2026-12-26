//! Goes through all that is in a window, also what is out of view.
use layout_dom_api::LayoutDom as _;

use super::Painted;
use super::reach::Targets;
use super::seen::Contrasts;
use super::states::States;
use super::window::{ROUNDING, Window};
use super::words::Crossings;
use crate::meristem_bounds::RootView;
use crate::owned_layout::ScrollAlign;
use crate::{Host, HostTree, OwnedLayout};

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// Looks at the window as it is, and then scrolls to what is out of view, in a layout that
    /// nobody sees.
    pub(super) fn look_around(
        &self,
        window: &Window<'_>,
        painted: &Painted,
        layout: &mut OwnedLayout,
        tree: &T,
    ) -> Option<(Contrasts, States, Targets, Crossings)> {
        let mut contrasts = Contrasts::default();
        let mut states = States::of(window);
        let mut targets = Targets::of(window, tree);
        let mut crossings = Crossings::default();
        crossings.look(window, painted);
        contrasts.look(window, painted);
        states.look(window, painted);
        targets.look(window, 0);
        let mut views = 1;
        let order = window.order.iter().copied();
        for node in order.filter(|node| window.asks_for(*node)) {
            let is_done = !contrasts.lacks(window, node)
                && !states.lacks(node)
                && !targets.lacks(window, node);
            if is_done {
                continue;
            }
            let element = match window.is_text(node) {
                true => window.dom.parent(node).unwrap_or(node),
                false => node,
            };
            let Some(out) = window.through(layout).out_of_view(element) else {
                continue;
            };
            // What follows it comes into view with it.
            let align = match out[1] > ROUNDING {
                true => ScrollAlign::Start,
                false => ScrollAlign::Nearest,
            };
            let moved = layout.scroll_into_view(window.dom, element, align);
            if moved.is_empty() {
                continue;
            }
            let drawn = self.drawn_buttons(window, layout);
            let painted = self.painted_with(layout, &drawn)?;
            let through = window.through(layout);
            crossings.look(&through, &painted);
            contrasts.look(&through, &painted);
            states.look(&through, &painted);
            targets.look(&through, views);
            views += 1;
        }
        Some((contrasts, states, targets, crossings))
    }
}
