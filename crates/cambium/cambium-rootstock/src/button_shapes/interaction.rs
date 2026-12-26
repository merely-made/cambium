//! Where button shapes learn what the pointer and the keyboard are doing.
//!
//! This is the only place that does. `OwnedLayout` knows hover and focus, but not yet what is
//! pressed or whether the focus should show, so the press is noted here until it does. Then
//! `Host::button_interaction` reads all four from the layout, and `held` and `pointed` go away with
//! their callers in `input.rs` and `input/keyboard.rs`.
use crate::meristem_bounds::RootView;
use crate::{Host, NodeId};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Interaction {
    pub(crate) hovered: Option<NodeId>,
    pub(crate) pressed: Option<NodeId>,
    pub(crate) focused: Option<NodeId>,
    pub(crate) focus_shows: bool,
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub(crate) fn button_interaction(&self) -> Interaction {
        Interaction {
            hovered: self.s.layout.as_ref().and_then(crate::OwnedLayout::hovered),
            pressed: self.s.button_shapes.held,
            focused: self.s.runner.as_ref().and_then(|runner| runner.focus()),
            focus_shows: !self.s.button_shapes.pointed,
        }
    }

    /// Presses move by this time instead of the real one, for a test or a capture of one moment.
    pub fn set_press_clock(&mut self, now_ms: f64) {
        self.s.button_shapes.clock_ms = Some(now_ms);
    }

    pub(crate) fn hold_button(&mut self, node: NodeId) {
        self.s.button_shapes.held = Some(node);
        self.s.button_shapes.pointed = true;
        self.redraw_buttons();
    }

    /// The focus shows once a key is used, and not after a press alone.
    pub(crate) fn show_button_focus(&mut self) {
        if std::mem::take(&mut self.s.button_shapes.pointed) {
            self.redraw_buttons();
        }
    }

    pub(crate) fn let_go_of_button(&mut self) {
        if self.s.button_shapes.held.take().is_some() {
            self.redraw_buttons();
        }
    }

    /// A shape shows hover and presses with no style rule for them, so no restyle asks for this.
    pub(crate) fn redraw_buttons(&self) {
        if !self.s.button_shapes.is_empty()
            && let Some(window) = self.s.window.as_ref()
        {
            window.request_redraw();
        }
    }
}
