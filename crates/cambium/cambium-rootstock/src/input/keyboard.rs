use super::focused_text::{focus_is_secret, with_clipboard};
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
        let trace = key_trace();
        let secret = trace && self.s.runner.as_ref().is_some_and(focus_is_secret);
        if trace {
            let focus = self.s.runner.as_ref().and_then(|r| r.focus());
            let mods = press.modifiers;
            if secret {
                eprintln!("[cambium-host] key in a secret field mods={mods:?} focus={focus:?}");
            } else {
                eprintln!(
                    "[cambium-host] key {:?} text={:?} mods={mods:?} focus={focus:?}",
                    press.key, press.text,
                );
            }
        }
        if self.options.spatial_focus {
            if let Key::Named(NamedKey::Tab) = press.key {
                if press.repeat {
                    return;
                }
                if trace {
                    eprintln!("[cambium-host]   Tab down: spatial focus armed");
                }
                self.s.tab_held = true;
            } else if self.s.tab_held
                && let Some(dir) = press.direction()
            {
                let moved = self.input_layout_is_displayed() && self.focus_spatial(dir);
                if trace {
                    eprintln!("[cambium-host]   spatial {dir:?} moved={moved}");
                }
                return;
            }
        }
        {
            let Some(runner) = self.s.runner.as_mut() else {
                return;
            };
            if (self.hooks.key_intercept)(runner, press) {
                if trace {
                    eprintln!("[cambium-host]   consumed by key_intercept");
                }
                self.after_dispatch();
                return;
            }
        }
        if self.zoom_chord(press) {
            if trace {
                eprintln!(
                    "[cambium-host]   zoom chord: ui_zoom now {}",
                    self.ui_zoom()
                );
            }
            return;
        }
        let Some(kev) = press.to_runner_key() else {
            if trace {
                eprintln!("[cambium-host]   dropped: no Cambium key and no text");
            }
            return;
        };
        let kev = match self.s.runner.as_ref() {
            Some(runner) => with_clipboard(kev, self.s.shared.clipboard.as_ref(), runner),
            None => return,
        };
        if self.leaf_keyed(&kev) {
            if trace {
                eprintln!("[cambium-host]   taken by a leaf");
            }
            self.after_key();
            return;
        }
        if trace && !secret {
            eprintln!("[cambium-host]   dispatching {:?}", kev.key);
        }
        let plan = self.plan_caret(press);
        let prevented = {
            let Some(runner) = self.s.runner.as_mut() else {
                return;
            };
            runner.dispatch_key(kev);
            runner.default_prevented()
        };
        if press.opens_context_menu() {
            self.s.menu_taken = prevented || self.key_context_menu();
        } else if !prevented && let Some(plan) = plan {
            self.follow_plan(plan);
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
        self.context_menu(node, false) != cambium::DispatchOutcome::Unhandled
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
