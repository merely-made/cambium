use super::*;
use cambium::RunnerProjection;

impl<State, Logic, V> Host<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub fn with_viewport<R>(
        &mut self,
        viewport: &mut Self,
        projection: &mut RunnerProjection<State, Logic, V>,
        run: impl FnOnce(&mut Self) -> R,
    ) -> Option<R> {
        if viewport.s.runner.is_some() {
            return None;
        }
        let mut runner = self.s.runner.take()?;
        runner.exchange_projection(projection);
        viewport.s.runner = Some(runner);
        std::mem::swap(&mut self.s.shared, &mut viewport.s.shared);
        viewport.s.shared.held_elsewhere = self.s.leaf_keys.iter().copied().collect();
        viewport.options.preferences = self.options.preferences;
        viewport.s.history.set_limits(self.s.history.limits());
        viewport.set_system_preferences(self.s.system_preferences);
        let leased = Lease {
            owner: self,
            viewport,
            projection,
        };
        Some(run(leased.viewport))
    }

    pub fn release_viewport(&mut self) {
        self.s.shared.held_elsewhere.clear();
        if let Some(window) = &self.s.window {
            window.request_redraw();
        }
    }
}

struct Lease<'a, State: 'static, Logic, V>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    owner: &'a mut Host<State, Logic, V>,
    viewport: &'a mut Host<State, Logic, V>,
    projection: &'a mut RunnerProjection<State, Logic, V>,
}

impl<State, Logic, V> Drop for Lease<'_, State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    fn drop(&mut self) {
        let mut runner = self
            .viewport
            .s
            .runner
            .take()
            .expect("leased viewport lost its runner");
        runner.exchange_projection(self.projection);
        self.owner.s.runner = Some(runner);
        std::mem::swap(&mut self.owner.s.shared, &mut self.viewport.s.shared);
        self.owner.s.shared.held_elsewhere = self.viewport.s.leaf_keys.iter().copied().collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScriptedDom;
    use cambium::{AnyView, GenetCtx, GenetElement, el, text};
    use std::{cell::RefCell, rc::Rc};

    type Child = Box<dyn AnyView<String, (), GenetCtx, GenetElement>>;
    type Logic = fn(&String) -> Child;
    type Window = Host<String, Logic, Child>;

    fn owner(draft: &String) -> Child {
        Box::new(el(
            "main",
            (text(draft.clone()), cambium::custom_leaf(2, 30, 20)),
        ))
    }

    fn inspector(draft: &String) -> Child {
        Box::new(el(
            "aside",
            (text(draft.clone()), cambium::custom_leaf(3, 60, 40)),
        ))
    }

    fn window() -> Window {
        let state = HostState::new();
        let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
        Host::new(
            HostOptions::default(),
            None,
            HostHooks::inert(),
            state,
            wake,
        )
    }

    #[test]
    fn viewport_lends_one_state_and_preserves_independent_documents_extents_and_resources() {
        let mut primary = window();
        let mut other = window();
        let first = Rc::new(RefCell::new(ScriptedDom::new()));
        let second = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = Runner::new(first.clone(), owner as Logic, "edited".to_string());
        let mut projection = runner.project(second.clone(), inspector as Logic);
        primary.s.runner = Some(runner);
        primary.relayout(780., 640.);
        assert!(primary.s.layout.is_some());
        primary.s.shared.leaf_fragments.insert(3, (99, 0));
        primary
            .with_viewport(&mut other, &mut projection, |host| {
                let runner = host.s.runner.as_mut().unwrap();
                assert!(Rc::ptr_eq(&runner.dom(), &second));
                runner.update(|draft| draft.push_str(" in a second window"));
                assert_eq!(host.s.shared.leaf_fragments[&3], (99, 0));
                assert!(host.s.shared.held_elsewhere.contains(&2));
                host.relayout(320., 200.);
                assert!(host.s.layout.is_some());
            })
            .unwrap();
        assert_eq!(primary.s.layout_size, (780., 640.));
        assert_eq!(other.s.layout_size, (320., 200.));
        assert!(other.s.runner.is_none());
        let runner = primary.s.runner.as_ref().unwrap();
        assert!(Rc::ptr_eq(&runner.dom(), &first));
        assert_eq!(runner.state(), "edited in a second window");
        assert!(primary.s.shared.held_elsewhere.contains(&3));
        assert_eq!(primary.s.shared.leaf_fragments[&3], (99, 0));
        projection.teardown();
        primary.release_viewport();
        assert!(primary.s.shared.held_elsewhere.is_empty());
    }

    #[test]
    fn viewport_cannot_replace_another_mounted_runner() {
        let mut primary = window();
        let mut other = window();
        let mut runner = Runner::new(
            Rc::new(RefCell::new(ScriptedDom::new())),
            owner as Logic,
            "primary".to_string(),
        );
        let mut projection = runner.project(
            Rc::new(RefCell::new(ScriptedDom::new())),
            inspector as Logic,
        );
        primary.s.runner = Some(runner);
        other.s.runner = Some(Runner::new(
            Rc::new(RefCell::new(ScriptedDom::new())),
            owner as Logic,
            "unrelated".to_string(),
        ));
        let result = primary.with_viewport(&mut other, &mut projection, |_| true);
        assert_eq!(result, None);
        assert_eq!(other.s.runner.as_ref().unwrap().state(), "unrelated");
        assert_eq!(primary.s.runner.as_ref().unwrap().state(), "primary");
        projection.teardown();
    }
}
