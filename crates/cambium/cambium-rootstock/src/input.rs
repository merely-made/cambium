use cambium::{
    CaretPosition, CaretSelection, PointerButton, PointerClick, PointerEvent, PointerPhase,
    TextCommand, WheelEvent,
};
use cambium_winit::wheel_axes;
use genet_render::{VisualAffinity, VisualCaret, VisualSelection};
use genet_scripted_dom::NodeId;

use crate::meristem_bounds::RootView;
use crate::owned_layout::PressUnit;
use crate::{Host, Key, KeyPress, NamedKey};

mod cadence;
mod focused_text;
mod leaf;
mod platform_text;
mod presented;
mod press;
mod resting;
mod scrollbars;
mod touch;
mod trace;

pub use cadence::PressCadence;
pub(crate) use focused_text::{TextDrag, TextGoal, with_clipboard};
pub(crate) use platform_text::Composing;
pub use platform_text::{FocusedField, TextPurpose};
pub(crate) use press::Pressed;
pub(crate) use resting::PointerPlace;
pub(crate) use scrollbars::ScrollbarDrag;
pub(crate) use touch::TouchState;

pub(crate) fn to_visual_caret(caret: CaretPosition) -> VisualCaret {
    VisualCaret {
        byte: caret.byte,
        affinity: match caret.affinity {
            cambium::CaretAffinity::Downstream => VisualAffinity::Downstream,
            cambium::CaretAffinity::Upstream => VisualAffinity::Upstream,
        },
    }
}

pub(crate) fn from_visual_caret(caret: VisualCaret) -> CaretPosition {
    CaretPosition {
        byte: caret.byte,
        affinity: match caret.affinity {
            VisualAffinity::Downstream => cambium::CaretAffinity::Downstream,
            VisualAffinity::Upstream => cambium::CaretAffinity::Upstream,
        },
    }
}

fn to_visual_selection(selection: CaretSelection) -> VisualSelection {
    VisualSelection {
        anchor: to_visual_caret(selection.anchor),
        focus: to_visual_caret(selection.focus),
    }
}

fn from_visual_selection(selection: VisualSelection) -> CaretSelection {
    CaretSelection {
        anchor: from_visual_caret(selection.anchor),
        focus: from_visual_caret(selection.focus),
    }
}

fn key_trace() -> bool {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("CAMBIUM_HOST_KEY_TRACE").is_ok_and(|v| v != "0" && !v.is_empty())
    })
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    /// What the pointer is on. One that has left the window is on nothing.
    pub fn hit_at_cursor(&self) -> Option<NodeId> {
        let (x, y) = self.s.cursor;
        self.hit_at(x, y)
            .filter(|_| self.s.pointer != PointerPlace::Outside)
    }

    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        let _trace = trace::InputSpan::start("pointer-move");
        if self.drag_scrollbar(x, y) {
            return;
        }
        self.s.cursor = (x, y);
        self.s.pointer = PointerPlace::Inside;
        self.follow_press();
        if self.leaf_moved() {
            return;
        }
        self.follow_pointer();
        let captured = self
            .s
            .runner
            .as_ref()
            .is_some_and(|runner| runner.pointer_capture().is_some());
        if !captured && self.s.leaf_gesture.is_none() {
            self.hover_scrollbars(x, y);
        }
        self.pointer_move();
        self.drag_text_selection();
    }

    pub fn cursor(&self) -> (f32, f32) {
        self.s.cursor
    }

    pub fn secondary_press(&mut self) {
        self.pointer_press(PointerButton::Secondary);
    }

    pub fn took_context_menu(&self) -> bool {
        self.s.menu_taken
    }

    pub fn pointer_press(&mut self, button: PointerButton) {
        self.s.menu_taken = false;
        self.s.touch.clear_inertia();
        self.s.touch.call_off_tap();
        let Some(node) = self.hit_at_cursor() else {
            return;
        };
        if !self.producer_admits_pointer(node) {
            return;
        }
        if self.leaf_pressed(node, button) {
            self.s.menu_taken = true;
            return;
        }
        let target = self
            .s
            .runner
            .as_ref()
            .and_then(|runner| runner.pointer_target(node));
        let Some((local, size)) = self.input_local(target.unwrap_or(node)) else {
            return;
        };
        if let Some(runner) = self.s.runner.as_mut() {
            runner.dispatch_pointer_down(
                node,
                PointerEvent::new(PointerPhase::Down, local, size)
                    .with_button(button)
                    .with_pointer_id(self.s.pointer_id)
                    .with_modifiers(self.s.modifiers.into()),
            );
            self.s.menu_taken = runner.default_prevented();
        }
        if button == PointerButton::Secondary && !self.s.menu_taken {
            self.s.menu_taken = self.context_menu(node, true).was_taken();
        }
        self.after_dispatch();
    }

    pub fn pointer_move(&mut self) {
        let Some(target) = self
            .s
            .runner
            .as_ref()
            .and_then(|runner| runner.pointer_capture())
        else {
            return;
        };
        let Some((local, size)) = self.input_local(target) else {
            return;
        };
        if let Some(runner) = self.s.runner.as_mut() {
            let button = runner
                .pointer_capture_owner()
                .map_or(PointerButton::Primary, |(_, button)| button);
            runner.dispatch_pointer_move(
                PointerEvent::new(PointerPhase::Move, local, size)
                    .with_button(button)
                    .with_pointer_id(self.s.pointer_id)
                    .with_modifiers(self.s.modifiers.into()),
            );
        }
        self.after_dispatch();
    }

    pub fn cancel_pointer(&mut self) {
        self.call_off_click();
        self.s.touch.clear_inertia();
        let _ = self.release_scrollbar();
        self.cancel_leaf(sprigging::CancelReason::CaptureLost);
        let capture = self
            .s
            .runner
            .as_ref()
            .and_then(|r| r.pointer_capture().zip(r.pointer_capture_owner()));
        if let Some((target, (pointer_id, button))) = capture
            && let Some((local, size)) = self.input_local(target)
        {
            if let Some(runner) = self.s.runner.as_mut() {
                runner.dispatch_pointer_cancel(
                    PointerEvent::new(PointerPhase::Cancel, local, size)
                        .with_button(button)
                        .with_pointer_id(pointer_id)
                        .with_modifiers(self.s.modifiers.into()),
                );
            }
            self.after_dispatch();
        }
        self.s.text_drag = None;
    }
}

#[cfg(test)]
#[path = "input/key_layout_regression.rs"]
mod key_layout_regression;

#[path = "input/keyboard.rs"]
mod keyboard;
