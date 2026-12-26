use super::*;
use livery::media::{
    ColorScheme, ContrastPreference, Device, ForcedColors, NormalScheme, ReducedMotion,
};

/// How a style sheet sees the window. What an app never styled stays light, as in a browser.
pub(crate) fn device_with(preferences: Preferences, width: f32, height: f32) -> Device {
    let mut device = Device::screen(width, height);
    device.set_normal_scheme(NormalScheme::Light);
    if preferences.scheme == Some(Scheme::Dark) {
        device.set_preferred_color_scheme(ColorScheme::Dark);
    }
    if preferences.motion == Motion::Reduced {
        device.reduced_motion = ReducedMotion::Reduce;
    }
    if preferences.contrast.is_high() {
        device.contrast = ContrastPreference::More;
    }
    if preferences.contrast == Contrast::Forced {
        device.forced_colors = ForcedColors::Active;
    }
    device
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub fn preferences(&self) -> Preferences {
        self.s.preferences
    }

    /// Whether that is news for the app.
    pub fn set_system_preferences(&mut self, system: Preferences) -> bool {
        let before = std::mem::replace(&mut self.s.system_preferences, system);
        self.settle_preferences() || system != before
    }

    /// Chooses for every window of the app.
    pub fn set_preference_choices(&mut self, choices: PreferenceChoices) -> bool {
        self.s.shared.preference_choices = Some(choices);
        self.settle_preferences()
    }

    /// To be called when the system's preferences may have changed, from any thread.
    pub fn preference_notice(&self) -> Arc<dyn Fn() + Send + Sync> {
        self.wake.notification(self.s.preferences_stale.clone())
    }

    pub fn ask_for_preferences(&mut self) -> bool {
        let window = self.s.window.as_ref();
        let system = window.and_then(|window| window.system_preferences());
        system.is_some_and(|system| self.set_system_preferences(system))
    }

    /// Asks again if there was a notice.
    pub fn catch_up_with_preferences(&mut self) -> bool {
        self.s.preferences_stale.swap(false, Ordering::AcqRel) && self.ask_for_preferences()
    }

    fn preferences_under(&self, shared: &AppShared) -> Preferences {
        let choices = shared
            .preference_choices
            .unwrap_or(self.options.preferences);
        let mut now = choices.over(self.s.system_preferences);
        // A design that is made to fit the window takes its size from there.
        if self.options.fit_design.is_some() && choices.text_scale.is_none() {
            now.text_scale = 1.0;
        }
        now
    }

    pub(crate) fn settle_preferences(&mut self) -> bool {
        let now = self.preferences_under(&self.s.shared);
        if now == self.s.preferences {
            return false;
        }
        self.s.preferences = now;
        if now.motion == Motion::Reduced {
            self.s.touch.clear_inertia();
        }
        self.lay_out_anew();
        true
    }

    /// Whether another window of the app has changed what this one is drawn with.
    pub(crate) fn is_behind_on_looks(&self, shared: &AppShared) -> bool {
        self.s.layout_sheet_generation != shared.sheet_generation
            || self.s.preferences != self.preferences_under(shared)
    }

    pub(super) fn lay_out_anew(&mut self) {
        self.s.layout_size = (0.0, 0.0);
        if let Some(window) = self.s.window.as_ref() {
            window.request_redraw();
        }
    }
}

impl<State, Logic, V, T> AppCtx<'_, State, Logic, V, T>
where
    T: HostTree<State>,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    /// Tells the app what the system says and the host what was chosen for the app. For `frame` and
    /// `after_dispatch`.
    pub fn follow_preferences(
        &mut self,
        held: impl Fn(&State) -> AppPreferences,
        hear: impl FnOnce(&mut State, Preferences),
    ) {
        let system = self.system_preferences;
        if held(self.runner.state()).system != system {
            self.runner.update(|state| hear(state, system));
        }
        *self.set_preferences = Some(held(self.runner.state()).choices);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScriptedDom;
    use cambium::{AnyView, GenetCtx, GenetElement, el};
    use std::cell::{Cell, RefCell};

    type Child = Box<dyn AnyView<(), (), GenetCtx, GenetElement>>;
    type Logic = fn(&()) -> Child;

    struct Window(Rc<Cell<Preferences>>);

    impl HostWindow for Window {
        fn request_redraw(&self) {}
        fn inner_size(&self) -> (u32, u32) {
            (100, 100)
        }
        fn scale_factor(&self) -> f64 {
            1.0
        }
        fn set_text_input(&self, _: Option<crate::TextPurpose>) {}
        fn set_ime_cursor_area(&self, _: f64, _: f64, _: f64, _: f64) {}
        fn system_preferences(&self) -> Option<Preferences> {
            Some(self.0.get())
        }
    }

    #[test]
    fn a_notice_from_another_thread_gives_the_app_a_turn() {
        let system: Rc<Cell<Preferences>> = Rc::default();
        let told: Rc<RefCell<Vec<Preferences>>> = Rc::default();
        let mut hooks: HostHooks<(), Logic, Child> = HostHooks::inert();
        hooks.after_wake = Box::new({
            let told = told.clone();
            move |ctx| {
                assert!(ctx.preferences_changed);
                told.borrow_mut().push(ctx.preferences);
            }
        });
        let mut state = HostState::new();
        state.window = Some(Box::new(Window(system.clone())));
        let root: Logic = |_| Box::new(el("main", ()));
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        state.runner = Some(Runner::new(dom, root, ()));
        let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
        let mut host = Host::new(HostOptions::default(), None, hooks, state, wake);

        let notice = host.preference_notice();
        let gives_notice = || {
            let notice = notice.clone();
            std::thread::spawn(move || notice()).join().unwrap();
        };
        let calm = Preferences {
            motion: Motion::Reduced,
            ..Preferences::default()
        };
        system.set(calm);
        assert!(!host.process_wake(), "nobody has said anything yet");
        gives_notice();
        assert!(host.process_wake());
        gives_notice();
        assert!(!host.process_wake(), "nothing is new");
        assert_eq!(*told.borrow(), [calm]);
    }
}
