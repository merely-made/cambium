use super::*;

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub(super) fn open_requested_file(&mut self) {
        let Some(request) = self
            .s
            .runner
            .as_mut()
            .and_then(|runner| runner.take_file_request())
        else {
            return;
        };
        let answer =
            crate::FileAnswer::new(request.node, self.s.file_answers.clone(), self.wake.clone());
        match self.s.files.as_mut() {
            Some(files) => files.open(&request, answer),
            None => answer.send(cambium::FileEvent::default()),
        }
    }

    pub fn deliver_files(&mut self) -> bool {
        let answers = match self.s.file_answers.lock() {
            Ok(mut answers) => std::mem::take(&mut *answers),
            Err(_) => return false,
        };
        if answers.is_empty() {
            return false;
        }
        if let Some(runner) = self.s.runner.as_mut() {
            for (node, event) in answers {
                runner.dispatch_file(node, event);
            }
        }
        self.after_dispatch();
        true
    }
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn a11y_waker(&self) -> impl Fn() + Send + Sync + 'static {
        let notify = self.wake.notification(self.s.a11y_wake.clone());
        move || notify()
    }

    pub fn take_a11y_wake(&self) -> bool {
        self.s.a11y_wake.swap(false, Ordering::AcqRel)
    }

    pub fn idle_policy(&mut self, now: crate::Instant) -> IdlePolicy {
        let next_wake = self.run_wakes(now);
        if self.take_a11y_wake() {
            return IdlePolicy::A11yWake;
        }
        let policy = next_wake.map_or(IdlePolicy::Wait, IdlePolicy::WakeAfter);
        if self.has_touch_inertia() {
            return policy.sooner(IdlePolicy::Animate(std::time::Duration::from_millis(16)));
        }
        if self.s.scrollbar_fade.any_visible(now) {
            return policy.sooner(IdlePolicy::Animate(std::time::Duration::from_millis(33)));
        }
        policy
    }
}

impl<State, Logic, V, T> HostHooks<State, Logic, V, T>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub fn save_window_placement_on_exit(
        mut self,
        mut save: impl FnMut(WindowGeometry) + 'static,
    ) -> Self
    where
        Logic: 'static,
        V: 'static,
        T: 'static,
    {
        let mut close = self.close_request;
        self.close_request = Box::new(move |ctx, request| {
            let disposition = close(ctx, request);
            if disposition == CloseDisposition::Exit
                && let Some(geometry) = ctx.geometry
            {
                save(
                    ctx.window
                        .map_or(geometry, |w| w.placement_on_exit(geometry)),
                );
            }
            disposition
        });
        self
    }

    pub fn inert() -> Self {
        Self {
            frame: Box::new(|_| false),
            after_dispatch: Box::new(|_| {}),
            after_frame: Box::new(|_| {}),
            prepare_presentation: Box::new(|_, _| None),
            after_wake: Box::new(|_| {}),
            close_request: Box::new(|_, _| CloseDisposition::Exit),
            focused_text: Box::new(|_| None),
            key_intercept: Box::new(|_, _| false),
        }
    }
}
