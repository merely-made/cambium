use super::*;

/// What a click comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ClickFrom {
    /// A press and its release in one.
    Pointer,
    /// The release of a press that was heard when it came.
    Release,
    /// A key or a request.
    Request,
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    /// Tells what hears an event next which way its part of the window reads.
    pub(super) fn say_direction(&self, node: NodeId, prop: &Propagation) {
        prop.say_direction(&self.dom.borrow(), node);
    }

    pub(super) fn route_pointer_without_rebuild(
        &mut self,
        state: &mut State,
        node: NodeId,
        event: PointerEvent,
    ) -> bool {
        let Some(path) = self.ctx.pointer_handler(node).map(<[ViewId]>::to_vec) else {
            return false;
        };
        self.say_direction(node, &event.prop);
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

    /// What a press focuses. One on a disabled control, or on something beside an open dialog,
    /// leaves the focus where it is.
    pub(crate) fn focus_target(&self, hit: NodeId) -> Option<NodeId> {
        let stays = match self.reach(hit) {
            Reach::Everywhere => false,
            Reach::Within(node) => self.modal_scope() != Some(node),
            Reach::Nowhere => true,
        };
        if stays || self.is_disabled(hit) {
            return self.focus;
        }
        let mut heard = self.heard_from(hit).into_iter();
        heard.find_map(|node| self.focus_by_press(node))
    }

    /// Moves the focus to what a press here focuses, and puts away the tips that go with the
    /// pressed thing. Says whether anything heard of it.
    fn press(
        &mut self,
        state: &mut State,
        target: NodeId,
        otherwise: Option<NodeId>,
    ) -> (Vec<Action>, bool) {
        let found = self.focus_target(target);
        self.focus_cue.press(found.is_some());
        let (mut actions, heard) = self.move_focus(state, found.or(otherwise), false);
        if self.focus.is_none() {
            self.left_off = Some(LeftOff::At(target));
        }
        let (more, put_away) = self.pressed(state, target);
        actions.extend(more);
        (actions, heard || put_away)
    }

    fn press_alone(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        otherwise: Option<NodeId>,
    ) -> (Vec<Action>, bool) {
        let had = self.focus;
        let (actions, heard) = self.press(state, target, otherwise);
        if heard || self.focus != had {
            self.rebuild(logic, state);
        }
        (actions, heard)
    }

    /// A press that the host answers itself, as one on a control that paints itself. The focus
    /// stays where it is if nothing here can have it.
    pub(crate) fn note_press(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
    ) -> (Vec<Action>, bool) {
        self.scrub_dead_interaction_handles();
        self.press_alone(logic, state, target, self.focus)
    }

    /// A press whose click comes with the release, by [`Self::dispatch_click_after_press`].
    pub(crate) fn dispatch_press(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
    ) -> (Vec<Action>, bool) {
        self.last_default_prevented = false;
        self.scrub_dead_interaction_handles();
        if !self.node_is_admitted(target) {
            self.last_outcome = DispatchOutcome::Refused;
            return (Vec::new(), false);
        }
        // The focus does not leave an open dialog.
        let told = self.press_alone(logic, state, target, self.modal_scope());
        self.last_outcome = match told.1 {
            true => DispatchOutcome::Handled,
            false => self.unheard(target),
        };
        told
    }

    /// The first that would hear a click here.
    pub(crate) fn click_target(&self, hit: NodeId) -> Option<NodeId> {
        if self.is_disabled(hit) {
            return None;
        }
        self.enabled_taker(self.click_is_for(hit), |node| self.ctx.has_click(node))
    }

    pub(crate) fn dispatch_click(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        event: PointerClick,
    ) -> Vec<Action> {
        self.showing_active_item(|tree| tree.click(logic, state, target, event, ClickFrom::Pointer))
    }

    pub(crate) fn dispatch_click_after_press(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        event: PointerClick,
    ) -> Vec<Action> {
        self.showing_active_item(|tree| tree.click(logic, state, target, event, ClickFrom::Release))
    }

    pub(super) fn click(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        event: PointerClick,
        from: ClickFrom,
    ) -> Vec<Action> {
        self.last_outcome = DispatchOutcome::Unhandled;
        self.scrub_dead_interaction_handles();
        if !self.node_is_admitted(target) {
            self.last_outcome = DispatchOutcome::Refused;
            self.last_default_prevented = false;
            return Vec::new();
        }
        let target = self.click_is_for(target);

        let (mut actions, routed) = match from {
            ClickFrom::Pointer => self.press(state, target, self.modal_scope()),
            ClickFrom::Release => (Vec::new(), false),
            ClickFrom::Request => {
                let focus = self.focus_target(target).or(self.focus);
                self.show_focus();
                self.move_focus(state, focus, true)
            },
        };

        let mut heard = self.heard_from(target).into_iter();
        event
            .prop
            .set_clicked(heard.find(|node| self.is_control(*node)));
        let walk = self.walk(state, target, "click", true, Some(&event.prop), &|| {
            DynMessage::new(event.clone())
        });
        actions.extend(walk.actions);

        self.last_outcome = if walk.handled > 0 {
            DispatchOutcome::Handled
        } else {
            self.unheard(target)
        };
        self.last_default_prevented = event.prop.default_prevented();

        if walk.invoked == 0 {
            if routed {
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
        self.last_outcome = DispatchOutcome::Unhandled;
        self.scrub_dead_interaction_handles();
        if !self.node_is_admitted(target) {
            self.last_outcome = DispatchOutcome::Refused;
            return Vec::new();
        }
        let (mut actions, heard) = self.pressed(state, target);
        if heard {
            self.rebuild(logic, state);
        }
        let captured = self.pointer_target(target);
        if matches!(
            event.button,
            PointerButton::Primary | PointerButton::Auxiliary
        ) {
            if self
                .pointer_owner
                .is_some_and(|owner| owner != (event.pointer_id, event.button))
            {
                return actions;
            }
            self.pointer_capture = captured;
            self.pointer_owner = captured.map(|_| (event.pointer_id, event.button));
        }
        match captured {
            Some(node) => {
                let mut event = event;
                event.on_control = self.is_on_control(target, node);
                let request = event.clone();
                actions.extend(self.route_pointer(logic, state, node, event));
                if request.button == PointerButton::Secondary
                    && request.capture_requested()
                    && self.pointer_capture.is_none()
                    && self.node_is_admitted(node)
                    && self.pointer_target(node) == Some(node)
                {
                    self.pointer_capture = Some(node);
                    self.pointer_owner = Some((request.pointer_id, request.button));
                }
            },
            None => self.last_outcome = self.unheard(target),
        }
        actions
    }

    pub(crate) fn dispatch_pointer_move(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        event: PointerEvent,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.last_outcome = DispatchOutcome::Unhandled;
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
        self.last_outcome = DispatchOutcome::Unhandled;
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

    /// Whether something between what was pressed and what hears the pointer is a control itself.
    fn is_on_control(&self, pressed: NodeId, hears: NodeId) -> bool {
        let inside = self.heard_from(pressed).into_iter();
        inside
            .take_while(|node| *node != hears)
            .any(|node| self.is_control(node))
    }

    fn is_control(&self, node: NodeId) -> bool {
        self.ctx.has_click(node) || self.ctx.is_focusable(node)
    }

    pub(crate) fn pointer_capture_owner(&self) -> Option<(i32, PointerButton)> {
        self.pointer_owner
    }

    pub(crate) fn pointer_capture(&self) -> Option<NodeId> {
        self.pointer_capture
    }

    pub(crate) fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        self.enabled_taker(hit, |node| self.ctx.pointer_handler(node).is_some())
    }

    pub(crate) fn dispatch_hover(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        target: NodeId,
        event: HoverEvent,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.last_outcome = DispatchOutcome::Unhandled;
        self.scrub_dead_interaction_handles();
        // What the pointer was on when it went out of use still hears that the pointer has left.
        let left = event.phase == crate::HoverPhase::Leave
            && self.node_is_live(target)
            && self.ctx.hover_handler(target).is_some();
        let hovered = if left {
            Some(target)
        } else {
            self.hover_target(target)
        };
        self.pointer_moves_on(hovered.filter(|_| event.phase != crate::HoverPhase::Leave));
        match hovered {
            Some(node) => self.route_hover(logic, state, node, event),
            None => {
                self.last_outcome = self.unheard(target);
                Vec::new()
            },
        }
    }

    pub(crate) fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        if !self.node_is_admitted(hit) {
            return None;
        }
        let mut heard = self.heard_from(hit).into_iter();
        heard.find(|node| self.ctx.hover_handler(*node).is_some())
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
        self.say_direction(node, &event.prop);
        let actions = self.deliver(state, path, DynMessage::new(event.clone()));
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
        self.say_direction(node, &event.prop);
        let actions = self.deliver(state, path, DynMessage::new(event.clone()));
        self.last_default_prevented = event.prop.default_prevented();
        if !event.rebuild_is_deferred() {
            self.rebuild(logic, state);
        }
        actions
    }
}

#[cfg(test)]
#[path = "pointer_tests.rs"]
mod tests;
