use super::*;

pub struct RunnerSurfaceSession<State, Logic, V, Action, ViewportSync, ActionEffects>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
    ViewportSync: FnMut(&mut State, SurfaceViewport),
    ActionEffects: FnMut(Action) -> Vec<SurfaceEffect>,
{
    descriptor: SurfaceDescriptor,
    runner: GenetAppRunner<State, Logic, V, Action>,
    availability: Box<dyn Fn(&State) -> SurfaceAvailability>,
    viewport: Option<SurfaceViewport>,
    viewport_sync: ViewportSync,
    action_effects: ActionEffects,
    leaves: Option<LeafRegistry<u64>>,
    record: Option<Box<dyn Fn(&State) -> Option<SurfaceRecord>>>,
    poll: Option<RunnerPoll<State>>,
    focus_source: Option<fn(&State) -> Option<MereFocus>>,
    actions: Option<RunnerActions<State>>,
    refresh: Option<
        Box<dyn FnMut(&mut GenetAppRunner<State, Logic, V, Action>, SurfaceViewport) -> bool>,
    >,
    after_dispatch: Option<Box<dyn FnMut(&mut State)>>,
    paint: Option<fn(&State, &mut LeafRegistry<u64>)>,
    paint_pending: bool,
}

struct RunnerActions<State> {
    offers: fn(&State) -> Option<SurfaceActions>,
    submit: fn(&mut State, SurfaceActionSubmission) -> Result<(), String>,
}

struct RunnerPoll<State> {
    ready: fn(&State) -> bool,
    run: fn(&mut State),
}

impl<State, Logic, V, Action, ViewportSync, ActionEffects>
    RunnerSurfaceSession<State, Logic, V, Action, ViewportSync, ActionEffects>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
    ViewportSync: FnMut(&mut State, SurfaceViewport),
    ActionEffects: FnMut(Action) -> Vec<SurfaceEffect>,
{
    pub fn new(
        descriptor: SurfaceDescriptor,
        runner: GenetAppRunner<State, Logic, V, Action>,
        availability: impl Fn(&State) -> SurfaceAvailability + 'static,
        viewport_sync: ViewportSync,
        action_effects: ActionEffects,
    ) -> Self {
        Self {
            descriptor,
            runner,
            availability: Box::new(availability),
            viewport: None,
            viewport_sync,
            action_effects,
            leaves: None,
            record: None,
            poll: None,
            focus_source: None,
            actions: None,
            refresh: None,
            after_dispatch: None,
            paint: None,
            paint_pending: false,
        }
    }

    pub fn with_mere_focus(mut self, focus: fn(&State) -> Option<MereFocus>) -> Self {
        self.focus_source = Some(focus);
        self
    }

    pub fn with_actions(
        mut self,
        offers: fn(&State) -> Option<SurfaceActions>,
        submit: fn(&mut State, SurfaceActionSubmission) -> Result<(), String>,
    ) -> Self {
        self.actions = Some(RunnerActions { offers, submit });
        self
    }

    pub fn with_refresh(
        mut self,
        refresh: impl FnMut(&mut GenetAppRunner<State, Logic, V, Action>, SurfaceViewport) -> bool
        + 'static,
    ) -> Self {
        self.refresh = Some(Box::new(refresh));
        self
    }

    pub fn after_dispatch(mut self, update: impl FnMut(&mut State) + 'static) -> Self {
        self.after_dispatch = Some(Box::new(update));
        self
    }

    pub fn with_leaf_painter(
        mut self,
        leaves: LeafRegistry<u64>,
        paint: fn(&State, &mut LeafRegistry<u64>),
    ) -> Self {
        self.paint = Some(paint);
        self.paint_pending = true;
        self.with_leaves(leaves)
    }

    pub fn with_leaves(mut self, leaves: LeafRegistry<u64>) -> Self {
        self.leaves = Some(leaves);
        self
    }

    pub fn with_record(
        mut self,
        record: impl Fn(&State) -> Option<SurfaceRecord> + 'static,
    ) -> Self {
        self.record = Some(Box::new(record));
        self
    }

    pub fn with_poll(mut self, ready: fn(&State) -> bool, run: fn(&mut State)) -> Self {
        self.poll = Some(RunnerPoll { ready, run });
        self
    }

    fn effects(&mut self, actions: Vec<Action>) -> Vec<SurfaceEffect> {
        let mut effects = Vec::with_capacity(actions.len() + 2);
        effects.push(SurfaceEffect::Redraw);
        for action in actions {
            effects.extend((self.action_effects)(action));
        }
        if let Some(exit) = self.runner.take_focus_exit() {
            effects.push(SurfaceEffect::FocusExit(exit));
        }
        effects
    }
}

impl<State, Logic, V, Action, ViewportSync, ActionEffects> RetainedSurfaceSession
    for RunnerSurfaceSession<State, Logic, V, Action, ViewportSync, ActionEffects>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
    ViewportSync: FnMut(&mut State, SurfaceViewport),
    ActionEffects: FnMut(Action) -> Vec<SurfaceEffect>,
{
    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }

    fn availability(&self) -> SurfaceAvailability {
        (self.availability)(self.runner.state())
    }

    fn dom(&self) -> DomHandle {
        self.runner.dom()
    }

    fn root(&self) -> NodeId {
        self.runner.root()
    }

    fn focus(&self) -> Option<NodeId> {
        self.runner.focus()
    }

    fn set_focus(&mut self, node: Option<NodeId>) -> Vec<SurfaceEffect> {
        self.runner.set_focus(node);
        vec![SurfaceEffect::Redraw]
    }

    fn focus_traverse(&mut self, forward: bool) -> Vec<SurfaceEffect> {
        self.runner.focus_traverse(forward);
        self.effects(Vec::new())
    }

    fn focusables(&self) -> Vec<NodeId> {
        self.runner.focusables()
    }

    fn pointer_capture(&self) -> Option<NodeId> {
        self.runner.pointer_capture()
    }

    fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.pointer_target(hit)
    }

    fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.hover_target(hit)
    }

    fn wheel_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.wheel_target(hit)
    }

    fn sync_viewport(&mut self, viewport: SurfaceViewport) -> Vec<SurfaceEffect> {
        let resized = self.viewport != Some(viewport);
        if resized {
            self.viewport = Some(viewport);
            let viewport_sync = &mut self.viewport_sync;
            self.runner.update(|state| viewport_sync(state, viewport));
        }
        let refreshed = self
            .refresh
            .as_mut()
            .is_some_and(|refresh| refresh(&mut self.runner, viewport));
        if !resized && !refreshed {
            return Vec::new();
        }
        self.paint_pending = true;
        self.effects(Vec::new())
    }

    fn poll(&mut self) -> Vec<SurfaceEffect> {
        if let Some(poll) = &self.poll
            && (poll.ready)(self.runner.state())
        {
            self.runner.update(poll.run);
            self.paint_pending = true;
            return vec![SurfaceEffect::Redraw];
        }
        Vec::new()
    }

    fn dispatch(&mut self, event: ResolvedSurfaceEvent) -> Vec<SurfaceEffect> {
        let actions = match event {
            ResolvedSurfaceEvent::Click { target, event } => {
                self.runner.dispatch_click(target, event)
            },
            ResolvedSurfaceEvent::Key(event) => self.runner.dispatch_key(event),
            ResolvedSurfaceEvent::PointerDown { target, event } => {
                self.runner.dispatch_pointer_down(target, event)
            },
            ResolvedSurfaceEvent::PointerMove(event) => self.runner.dispatch_pointer_move(event),
            ResolvedSurfaceEvent::PointerUp(event) => self.runner.dispatch_pointer_up(event),
            ResolvedSurfaceEvent::Hover { target, event } => {
                self.runner.dispatch_hover(target, event)
            },
            ResolvedSurfaceEvent::Wheel { target, event } => {
                self.runner.dispatch_wheel(target, event)
            },
        };
        if let Some(update) = &mut self.after_dispatch {
            self.runner.update(update);
        }
        self.paint_pending = true;
        self.effects(actions)
    }

    fn set_focus_exits(&mut self, exits: bool) -> bool {
        self.runner.set_focus_exits(exits);
        true
    }

    fn leaves(&mut self) -> Option<&mut LeafRegistry<u64>> {
        let leaves = self.leaves.as_mut()?;
        if std::mem::take(&mut self.paint_pending)
            && let Some(paint) = self.paint
        {
            paint(self.runner.state(), leaves);
        }
        Some(leaves)
    }

    fn mere_focus(&self) -> Option<MereFocus> {
        self.focus_source?(self.runner.state())
    }

    fn published_actions(&self) -> Option<SurfaceActions> {
        (self.actions.as_ref()?.offers)(self.runner.state())
    }

    fn submit_action(&mut self, submission: SurfaceActionSubmission) -> Result<(), String> {
        let Some(actions) = &self.actions else {
            return Err("This surface does not accept record actions.".into());
        };
        let mut result = Err("The surface is unavailable.".into());
        self.runner
            .update(|state| result = (actions.submit)(state, submission));
        self.paint_pending = true;
        result
    }

    fn published_record(&self) -> Option<SurfaceRecord> {
        self.record.as_ref()?(self.runner.state())
    }
}
