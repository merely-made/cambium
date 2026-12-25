use layout_dom_api::LayoutDom;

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
    leaf_gesture: Option<LeafGesture>,
    leaf_actions: Vec<Action>,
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
            leaf_gesture: None,
            leaf_actions: Vec::new(),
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

    fn leaf_effects(&mut self) -> Vec<SurfaceEffect> {
        let actions = std::mem::take(&mut self.leaf_actions);
        self.effects(actions)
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

impl<State, Logic, V, Action, ViewportSync, ActionEffects> LeafHost
    for RunnerSurfaceSession<State, Logic, V, Action, ViewportSync, ActionEffects>
where
    State: 'static,
    Action: 'static,
    Logic: FnMut(&State) -> V,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
    ViewportSync: FnMut(&mut State, SurfaceViewport),
    ActionEffects: FnMut(Action) -> Vec<SurfaceEffect>,
{
    fn leaf_gesture(&mut self) -> &mut Option<LeafGesture> {
        &mut self.leaf_gesture
    }

    fn leaf_on(&self, node: NodeId) -> Option<LeafTarget> {
        if !self.leaf_is_shown(node) {
            return None;
        }
        let dom = self.runner.dom();
        let dom = dom.borrow();
        leaf_target(&*dom, self.leaves.as_ref()?, node, |node| {
            self.runner.operation_target(node, OperationKind::Leaf)
        })
    }

    fn leaf_is_shown(&self, node: NodeId) -> bool {
        let dom = self.runner.dom();
        let dom = dom.borrow();
        let root = self.runner.root();
        dom.is_live(node)
            && std::iter::successors(Some(node), |node| dom.parent(*node)).any(|at| at == root)
    }

    fn leaf_registry(&mut self) -> &mut LeafRegistry<u64> {
        self.leaves.get_or_insert_with(LeafRegistry::new)
    }

    fn leaf_signal(&mut self, target: &LeafTarget, signal: LeafSignal) {
        let actions = self.runner.dispatch_operation(target.owner, signal);
        self.leaf_actions.extend(actions);
    }

    fn leaf_focused_by_press(&mut self, node: NodeId) {
        let actions = self.runner.note_press(node);
        self.leaf_actions.extend(actions);
        self.leaf_changed();
    }

    fn leaf_changed(&mut self) {
        if let Some(update) = &mut self.after_dispatch {
            self.runner.update(update);
        }
        self.paint_pending = true;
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
        self.settle_leaf();
        self.leaf_effects()
    }

    fn poll(&mut self) -> Vec<SurfaceEffect> {
        if let Some(poll) = &self.poll
            && (poll.ready)(self.runner.state())
        {
            self.runner.update(poll.run);
            self.paint_pending = true;
            self.settle_leaf();
            return self.leaf_effects();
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
        self.leaf_actions.extend(actions);
        self.settle_leaf();
        self.leaf_effects()
    }

    fn shown_leaves(&self) -> Option<&LeafRegistry<u64>> {
        self.leaves.as_ref()
    }

    fn held_leaf(&self) -> Option<NodeId> {
        self.leaf_gesture.as_ref().map(LeafGesture::node)
    }

    fn dispatch_leaf(&mut self, event: SurfaceLeafEvent) -> Option<Vec<SurfaceEffect>> {
        self.leaves.as_ref()?;
        let taken = match event {
            SurfaceLeafEvent::Press {
                node,
                button,
                modifiers,
                place,
            } => self.press_leaf(node, 0, button, modifiers, Some(place)),
            SurfaceLeafEvent::Move { modifiers, place } => self.move_leaf(0, modifiers, place),
            SurfaceLeafEvent::Release {
                button,
                modifiers,
                place,
            } => self.release_leaf(0, button, modifiers, place),
            SurfaceLeafEvent::Key { event, size } => {
                self.key_leaf(self.runner.focus(), &event, size)
            },
            SurfaceLeafEvent::Once { node, input, size } => self.tell_leaf_once(node, input, size),
            SurfaceLeafEvent::Cancel(reason) => self.cancel_leaf(reason),
        };
        taken.then(|| self.leaf_effects())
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
