//! Goes through all that is in a window, also what is out of view.
use layout_dom_api::LayoutDom as _;
use sprigging::RenderedLeaves;

use super::Painted;
use super::reach::Targets;
use super::seen::Contrasts;
use super::window::{ROUNDING, Window};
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
    ) -> Option<(Contrasts, Targets)> {
        let mut contrasts = Contrasts::default();
        let mut targets = Targets::of(window, tree);
        contrasts.look(window, painted);
        targets.look(window, 0);
        let mut views = 1;
        let order = window.order.iter().copied();
        for node in order.filter(|node| window.asks_for(*node)) {
            if !contrasts.lacks(window, node) && !targets.lacks(window, node) {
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
            let painted = self.painted_with(layout, &RenderedLeaves::new())?;
            let through = window.through(layout);
            contrasts.look(&through, &painted);
            targets.look(&through, views);
            views += 1;
        }
        Some((contrasts, targets))
    }
}
