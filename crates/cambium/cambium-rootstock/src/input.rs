use cambium::history::{By, Outcome, Route, Step, Stop};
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
mod record;
mod resting;
mod scrollbars;
mod touch;

pub use cadence::PressCadence;
pub(crate) use focused_text::{TextDrag, TextGoal, with_clipboard};
pub(crate) use platform_text::Composing;
pub use platform_text::{FieldUse, FocusedField, TextPurpose, field_use};
pub(crate) use press::Pressed;
pub(crate) use record::{Draft, record_sent_key};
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
        let step = self.step_of_move();
        self.recorded(Route::Pointer, step, |host| host.move_pointer(x, y));
    }

    fn move_pointer(&mut self, x: f32, y: f32) {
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
        if let Some(hit) = self.s.rests_on {
            self.aim(hit);
        }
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
        let step = Step::Press { button, count: 1 };
        self.recorded(Route::Pointer, step, |host| host.press_other(button));
    }

    fn press_other(&mut self, button: PointerButton) {
        self.s.menu_taken = false;
        self.s.touch.clear_inertia();
        self.s.touch.call_off_tap();
        let Some(node) = self.hit_at_cursor() else {
            self.stopped(Stop::NothingThere);
            return;
        };
        self.aim(node);
        if !self.producer_admits_pointer(node) {
            self.stopped(Stop::NotShown);
            return;
        }
        if self.leaf_pressed(node, button) {
            self.handled_by(By::Leaf);
            self.s.menu_taken = true;
            return;
        }
        let target = self
            .s
            .runner
            .as_ref()
            .and_then(|runner| runner.pointer_target(node));
        let Some(event) = self.pointer_event(PointerPhase::Down, target.unwrap_or(node)) else {
            self.stopped(Stop::NotShown);
            return;
        };
        if let Some(runner) = self.s.runner.as_mut() {
            runner.dispatch_pointer_down(node, event.with_button(button));
            self.s.menu_taken = runner.default_prevented();
        }
        self.note_dispatch(node, By::View);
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
        self.aim(target);
        let Some(event) = self.pointer_event(PointerPhase::Move, target) else {
            self.stopped(Stop::NotShown);
            return;
        };
        if let Some(runner) = self.s.runner.as_mut() {
            let button = runner
                .pointer_capture_owner()
                .map_or(PointerButton::Primary, |(_, button)| button);
            runner.dispatch_pointer_move(event.with_button(button));
        }
        self.note_dispatch(target, By::View);
        self.after_dispatch();
    }

    /// Whether the keyboard is with this window, or with the app's part of a page. While it is
    /// elsewhere the app keeps its own focus, and neither a ring nor a caret shows it.
    pub fn set_window_focus(&mut self, focused: bool) {
        if let Some(a11y) = self.s.a11y.as_mut() {
            a11y.set_window_focus(focused);
        }
        if self.s.away != focused {
            return;
        }
        self.s.away = !focused;
        self.s.native_dirty = true;
        self.hover();
        if let Some(window) = self.s.window.as_ref() {
            window.request_redraw();
        }
    }

    pub fn cancel_pointer(&mut self) {
        self.recorded_end(Step::Cancel, |host| {
            let pressed = host.s.pressed.as_ref().map(Pressed::on);
            if let Some(node) = pressed {
                host.aim(node);
            }
            host.let_all_go();
            host.note(Outcome::Cancelled);
        });
    }

    fn let_all_go(&mut self) {
        self.call_off_click();
        self.s.touch.clear_inertia();
        let _ = self.release_scrollbar();
        self.cancel_leaf(sprigging::CancelReason::CaptureLost);
        let capture = self
            .s
            .runner
            .as_ref()
            .and_then(|r| r.pointer_capture().zip(r.pointer_capture_owner()));
        if let Some((target, _)) = capture {
            self.aim(target);
        }
        if let Some((target, (pointer_id, button))) = capture
            && let Some(event) = self.pointer_event(PointerPhase::Cancel, target)
        {
            if let Some(runner) = self.s.runner.as_mut() {
                runner
                    .dispatch_pointer_cancel(event.with_button(button).with_pointer_id(pointer_id));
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
