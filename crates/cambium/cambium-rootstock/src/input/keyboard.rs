use super::focused_text::with_clipboard;
use super::*;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn key_released(&mut self, key: &Key) {
        if matches!(key, Key::Named(NamedKey::Tab)) {
            self.s.tab_held = false;
        }
    }

    pub fn key(&mut self, press: &KeyPress) {
        self.recorded_key(press, |host| host.press_key(press));
    }

    fn press_key(&mut self, press: &KeyPress) {
        if self.options.spatial_focus {
            if let Key::Named(NamedKey::Tab) = press.key {
                if press.repeat {
                    return;
                }
                self.s.tab_held = true;
            } else if self.s.tab_held
                && let Some(dir) = press.direction()
            {
                if self.input_layout_is_displayed() && self.focus_spatial(dir) {
                    self.handled_by(By::Focus);
                }
                return;
            }
        }
        {
            let Some(runner) = self.s.runner.as_mut() else {
                return;
            };
            if (self.hooks.key_intercept)(runner, press) {
                self.handled_by(By::App);
                self.after_dispatch();
                return;
            }
        }
        if self.zoom_chord(press) {
            self.handled_by(By::Zoom);
            return;
        }
        let Some(kev) = press.to_runner_key() else {
            return;
        };
        let kev = match self.s.runner.as_ref() {
            Some(runner) => with_clipboard(kev, self.s.shared.clipboard.as_ref(), runner),
            None => return,
        };
        if self.leaf_keyed(&kev) {
            self.handled_by(By::Leaf);
            self.after_key();
            return;
        }
        let plan = self.plan_caret(press);
        let prevented = {
            let Some(runner) = self.s.runner.as_mut() else {
                return;
            };
            let before = runner.focus();
            runner.dispatch_key(kev);
            let is_tab = press.key == Key::Named(NamedKey::Tab);
            let by = if is_tab && runner.focus() != before {
                By::Focus
            } else {
                By::View
            };
            let heard_by = before.unwrap_or_else(|| runner.root());
            let prevented = runner.default_prevented();
            self.note_dispatch(heard_by, by);
            prevented
        };
        if press.opens_context_menu() {
            self.s.menu_taken = prevented || self.key_context_menu();
        } else if !prevented {
            if let Some(plan) = plan {
                self.follow_plan(plan);
            } else if self.focused_text_selection().is_none() {
                self.try_keyboard_scroll(press);
            }
        }
        self.after_dispatch();
        self.after_key();
    }

    pub(super) fn after_key(&mut self) {
        let (width, height) = self.s.layout_size;
        self.relayout(width, height);
        self.hover();
    }

    fn key_context_menu(&mut self) -> bool {
        let Some(runner) = self.s.runner.as_ref() else {
            return false;
        };
        let node = runner.focus().unwrap_or_else(|| runner.root());
        self.context_menu(node, false).was_taken()
    }

    fn try_keyboard_scroll(&mut self, press: &KeyPress) {
        use crate::owned_layout::scrollbars::KeyboardScrollAction;
        if press.modifiers.ctrl || press.modifiers.alt || press.modifiers.meta {
            return;
        }
        let action = match press.key {
            Key::Named(NamedKey::PageDown) => KeyboardScrollAction::PageDown,
            Key::Named(NamedKey::PageUp) => KeyboardScrollAction::PageUp,
            Key::Named(NamedKey::Home) => KeyboardScrollAction::Start,
            Key::Named(NamedKey::End) => KeyboardScrollAction::End,
            Key::Named(NamedKey::ArrowDown) => KeyboardScrollAction::LineDown,
            Key::Named(NamedKey::ArrowUp) => KeyboardScrollAction::LineUp,
            Key::Named(NamedKey::ArrowRight) => KeyboardScrollAction::LineRight,
            Key::Named(NamedKey::ArrowLeft) => KeyboardScrollAction::LineLeft,
            Key::Named(NamedKey::Space) => {
                if self.focused_is_space_interactive() {
                    return;
                }
                if press.modifiers.shift {
                    KeyboardScrollAction::PageUp
                } else {
                    KeyboardScrollAction::PageDown
                }
            },
            _ => return,
        };
        if !self.input_layout_is_displayed() {
            return;
        }
        let cursor = self.s.cursor;
        let scrolled = if let (Some(runner), Some(layout)) =
            (self.s.runner.as_ref(), self.s.layout.as_mut())
        {
            let focused = runner.focus();
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            let view = crate::WindowDom::new(&dom_ref, runner.mount());
            layout.scroll_by_keyboard(&view, focused, cursor, action)
        } else {
            None
        };
        if let Some(target) = scrolled {
            self.aim_at_scrolled(target);
            self.handled_by(By::Scrolling);
            self.s.touch.clear_inertia();
            self.s.scrollbar_fade.note(target, crate::Instant::now());
            if let Some(window) = self.s.window.as_ref() {
                window.request_redraw();
            }
        }
    }

    fn focused_is_space_interactive(&self) -> bool {
        use layout_dom_api::{LayoutDom as _, LocalName, Namespace};
        let Some(runner) = self.s.runner.as_ref() else {
            return false;
        };
        let Some(focused) = runner.focus() else {
            return false;
        };
        let dom = runner.dom();
        let dom_ref = dom.borrow();
        let view = crate::WindowDom::new(&dom_ref, runner.mount());
        if let Some(name) = view.element_name(focused)
            && matches!(
                name.local.as_ref(),
                "button" | "input" | "select" | "textarea" | "a" | "summary"
            )
        {
            return true;
        }
        view.attribute(focused, &Namespace::from(""), &LocalName::from("role"))
            .is_some_and(|role| {
                matches!(
                    role,
                    "button"
                        | "checkbox"
                        | "radio"
                        | "switch"
                        | "menuitem"
                        | "menuitemcheckbox"
                        | "menuitemradio"
                        | "tab"
                        | "combobox"
                        | "listbox"
                        | "option"
                        | "slider"
                        | "spinbutton"
                        | "textbox"
                        | "searchbox"
                        | "link"
                )
            })
    }

    pub(super) fn zoom_chord(&mut self, press: &KeyPress) -> bool {
        if !press.modifiers.ctrl || press.modifiers.alt || press.modifiers.meta {
            return false;
        }
        let Key::Character(character) = &press.key else {
            return false;
        };
        let stepped = match character.as_str() {
            "+" | "=" => self.step_ui_zoom(true),
            "-" | "_" => self.step_ui_zoom(false),
            "0" => self.reset_ui_zoom(),
            _ => return false,
        };
        let _ = stepped;
        self.after_dispatch();
        true
    }
}
