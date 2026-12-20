use super::*;

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub(super) fn route_pointer_without_rebuild(
        &mut self,
        state: &mut State,
        node: NodeId,
        event: PointerEvent,
    ) -> bool {
        let Some(path) = self.ctx.pointer_handler(node).map(<[ViewId]>::to_vec) else {
            return false;
        };
        let Self {
            view,
            view_state,
            root,
            dom,
            mount,
            ..
        } = self;
        let mut message = MessageCtx::new(path, DynMessage::new(event));
        let element = GenetElementMut {
            node: &mut root.node,
            dom: dom.clone(),
            parent: Some(*mount),
        };
        let _ = view.message(view_state, &mut message, element, state);
        true
    }

    pub(crate) fn dispatch_click(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        event: PointerClick,
    ) -> Vec<Action> {
        self.scrub_dead_interaction_handles();
        if !self.node_is_admitted(target) {
            self.last_default_prevented = false;
            return Vec::new();
        }

        let new_focus: Option<NodeId> = {
            let dom = self.dom.borrow();
            let mut current = Some(target);
            let mut focus = None;
            while let Some(node) = current {
                if self.ctx.is_focusable(node) {
                    focus = Some(node);
                    break;
                }
                current = dom.parent(node);
            }
            focus
        };

        let old_focus = self.focus;
        self.focus = new_focus;
        if old_focus != new_focus {
            self.prepared_ime_commit = None;
            self.ime_preedit = None;
        }
        let (mut actions, focus_routed) = self.route_focus_transition(state, old_focus, new_focus);

        let walk = self.walk(state, target, "click", true, Some(&event.prop), &|| {
            DynMessage::new(event.clone())
        });
        actions.extend(walk.actions);

        self.last_default_prevented = event.prop.default_prevented();

        if walk.invoked == 0 {
            if focus_routed {
                self.rebuild(logic, state);
            }
            return actions;
        }

        self.rebuild(logic, state);

        actions
    }

    pub(crate) fn dispatch_pointer_down(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        event: PointerEvent,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.scrub_dead_interaction_handles();
        if !self.node_is_admitted(target) {
            return Vec::new();
        }
        let captured = {
            let dom = self.dom.borrow();
            let mut current = Some(target);
            let mut found = None;
            while let Some(node) = current {
                if self.ctx.pointer_handler(node).is_some() {
                    found = Some(node);
                    break;
                }
                current = dom.parent(node);
            }
            found
        };
        if matches!(
            event.button,
            PointerButton::Primary | PointerButton::Auxiliary
        ) {
            if self
                .pointer_owner
                .is_some_and(|owner| owner != (event.pointer_id, event.button))
            {
                return Vec::new();
            }
            self.pointer_capture = captured;
            self.pointer_owner = captured.map(|_| (event.pointer_id, event.button));
        }
        match captured {
            Some(node) => {
                let request = event.clone();
                let actions = self.route_pointer(logic, state, node, event);
                if request.button == PointerButton::Secondary
                    && request.capture_requested()
                    && self.pointer_capture.is_none()
                    && self.node_is_admitted(node)
                    && self.pointer_target(node) == Some(node)
                {
                    self.pointer_capture = Some(node);
                    self.pointer_owner = Some((request.pointer_id, request.button));
                }
                actions
            },
            None => Vec::new(),
        }
    }

    pub(crate) fn dispatch_pointer_move(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        event: PointerEvent,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.scrub_dead_interaction_handles();
        if self
            .pointer_owner
            .is_some_and(|(id, _)| id != event.pointer_id)
        {
            return Vec::new();
        }
        match self.pointer_capture {
            Some(node) => self.route_pointer(logic, state, node, event),
            None => Vec::new(),
        }
    }

    pub(crate) fn dispatch_pointer_up(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        event: PointerEvent,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.scrub_dead_interaction_handles();
        if self.pointer_owner.is_some_and(|(id, button)| {
            id != event.pointer_id
                || (event.phase != crate::PointerPhase::Cancel && button != event.button)
        }) {
            return Vec::new();
        }
        self.pointer_owner = None;
        match self.pointer_capture.take() {
            Some(node) => self.route_pointer(logic, state, node, event),
            None => Vec::new(),
        }
    }

    pub(crate) fn pointer_capture_owner(&self) -> Option<(i32, PointerButton)> {
        self.pointer_owner
    }

    pub(crate) fn pointer_capture(&self) -> Option<NodeId> {
        self.pointer_capture
    }

    pub(crate) fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        if !self.node_is_admitted(hit) {
            return None;
        }
        let dom = self.dom.borrow();
        let mut current = Some(hit);
        while let Some(node) = current {
            if self.ctx.pointer_handler(node).is_some() {
                return Some(node);
            }
            current = dom.parent(node);
        }
        None
    }

    pub(crate) fn dispatch_hover(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        event: HoverEvent,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.scrub_dead_interaction_handles();
        if !self.node_is_admitted(target) {
            return Vec::new();
        }
        match self.hover_target(target) {
            Some(node) => self.route_hover(logic, state, node, event),
            None => Vec::new(),
        }
    }

    pub(crate) fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        if !self.node_is_admitted(hit) {
            return None;
        }
        let dom = self.dom.borrow();
        let mut current = Some(hit);
        while let Some(node) = current {
            if self.ctx.hover_handler(node).is_some() {
                return Some(node);
            }
            current = dom.parent(node);
        }
        None
    }

    pub(super) fn route_hover(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        node: NodeId,
        event: HoverEvent,
    ) -> Vec<Action> {
        let Some(path) = self.ctx.hover_handler(node).map(<[ViewId]>::to_vec) else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        {
            let Self {
                view,
                view_state,
                root,
                dom,
                mount,
                ..
            } = self;
            let mut message = MessageCtx::new(path, DynMessage::new(event.clone()));
            let element = GenetElementMut {
                node: &mut root.node,
                dom: dom.clone(),
                parent: Some(*mount),
            };
            if let MessageResult::Action(action) =
                view.message(view_state, &mut message, element, state)
            {
                actions.push(action);
            }
        }
        self.last_default_prevented = event.prop.default_prevented();
        if !event.rebuild_is_deferred() {
            self.rebuild(logic, state);
        }
        actions
    }

    pub(super) fn route_pointer(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        node: NodeId,
        event: PointerEvent,
    ) -> Vec<Action> {
        let Some(path) = self.ctx.pointer_handler(node).map(<[ViewId]>::to_vec) else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        {
            let Self {
                view,
                view_state,
                root,
                dom,
                mount,
                ..
            } = self;
            let mut msg = MessageCtx::new(path, DynMessage::new(event.clone()));
            let mut_ref = GenetElementMut {
                node: &mut root.node,
                dom: dom.clone(),
                parent: Some(*mount),
            };
            if let MessageResult::Action(a) = view.message(view_state, &mut msg, mut_ref, state) {
                actions.push(a);
            }
        }
        self.last_default_prevented = event.prop.default_prevented();
        if !event.rebuild_is_deferred() {
            self.rebuild(logic, state);
        }
        actions
    }
}
