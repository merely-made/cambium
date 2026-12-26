use super::*;

/// What Escape puts away, unless what has the focus uses it.
#[derive(Clone, Copy, PartialEq)]
enum Topmost {
    HoverContent,
    Layer(NodeId),
}

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    /// `brought` says that a key or a request moved the focus, and not a press or something that
    /// opened or closed.
    pub(super) fn route_focus_transition(
        &mut self,
        state: &mut State,
        old: Option<NodeId>,
        new: Option<NodeId>,
        brought: bool,
    ) -> (Vec<Action>, bool) {
        let mut actions = Vec::new();
        let mut routed = false;
        for (node, event_type, phase) in [
            (old, "blur", FocusPhase::Lost),
            (new, "focus", FocusPhase::Gained),
        ] {
            let Some(node) = node else {
                continue;
            };
            let walk = self.walk(state, node, event_type, false, None, &|| {
                DynMessage::new(FocusEvent::new(phase))
            });
            routed |= walk.invoked > 0;
            actions.extend(walk.actions);
        }
        for (more, heard) in [
            self.tell_focus_within(state),
            self.focus_moved(state, brought),
        ] {
            actions.extend(more);
            routed |= heard;
        }
        (actions, routed)
    }

    /// Moves the focus, and tells what it left and what has it now.
    pub(super) fn move_focus(
        &mut self,
        state: &mut State,
        next: Option<NodeId>,
        brought: bool,
    ) -> (Vec<Action>, bool) {
        let next = next.map(|node| self.focus_goes_to(node));
        let old = std::mem::replace(&mut self.focus, next);
        if old == next {
            return (Vec::new(), false);
        }
        self.focus_is_new();
        self.left_off = next.is_none().then_some(old).flatten().map(LeftOff::At);
        self.prepared_ime_commit = None;
        self.ime_preedit = None;
        if let Some(next) = next {
            self.keep_as_stop(next);
        }
        self.route_focus_transition(state, old, next, brought)
    }

    pub(crate) fn set_focus_exits(&mut self, exits: bool) {
        self.focus_exits = exits;
        if !exits {
            self.focus_exit = None;
        }
    }

    pub(crate) fn take_focus_exit(&mut self) -> Option<FocusExit> {
        self.focus_exit.take()
    }

    pub(crate) fn focus(&self) -> Option<NodeId> {
        self.focus
    }

    pub(crate) fn set_focus(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        node: Option<NodeId>,
    ) -> Vec<Action> {
        // The focus stays in an open dialog, whatever is asked of it.
        if node.is_some_and(|node| self.unavailable(node) == Some(Unavailable::Behind)) {
            return Vec::new();
        }
        let next = node.filter(|&node| self.node_is_admitted(node));
        let old = self.focus;
        let (actions, _) = self.move_focus(state, next, true);
        if self.focus != old {
            self.focus_to_show = self.focus;
            self.rebuild(logic, state);
        }
        actions
    }

    pub(crate) fn take_focus_to_show(&mut self) -> Option<NodeId> {
        let shown = self.focus_to_show.take();
        shown.filter(|node| self.focus == Some(*node) || self.active_item() == Some(*node))
    }

    fn topmost(&self) -> Option<Topmost> {
        if self.hover_contents.any_shown() {
            return Some(Topmost::HoverContent);
        }
        self.dismissable().map(Topmost::Layer)
    }

    /// Puts away what was topmost when Escape was pressed, unless something else did already.
    fn dismiss(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        topmost: Option<Topmost>,
    ) -> Vec<Action> {
        let Some(topmost) = topmost.filter(|topmost| self.topmost() == Some(*topmost)) else {
            return Vec::new();
        };
        let reached = self.last_outcome;
        let actions = match topmost {
            Topmost::HoverContent => {
                self.last_outcome = DispatchOutcome::Handled;
                self.escape_hover_content(logic, state)
            },
            Topmost::Layer(node) => {
                self.dispatch_operation(logic, state, node, crate::OverlayDismiss::Escape)
            },
        };
        self.last_default_prevented = true;
        self.last_outcome = self.last_outcome.max(reached);
        actions
    }

    pub(crate) fn dispatch_key(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        event: KeyEvent,
    ) -> Vec<Action> {
        self.at_keys = true;
        self.note_key_for_focus(&event);
        let actions = self.showing_active_item(|tree| tree.answer_key(logic, state, event));
        self.at_keys = false;
        actions
    }

    fn answer_key(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        event: KeyEvent,
    ) -> Vec<Action> {
        self.last_default_prevented = false;
        self.last_outcome = DispatchOutcome::Unhandled;
        event.prop.take_item_focus();
        event.prop.set_key_target(None);
        self.scrub_dead_interaction_handles();
        self.pointer_moves_on(None);
        let focus_request_serial = self.focus_request_serial;

        let topmost = self
            .topmost()
            .filter(|_| matches!(event.key, Key::Named(NamedKey::Escape)));
        let Some(focus) = self.focus else {
            if matches!(event.key, Key::Named(NamedKey::Tab)) {
                self.focus_traverse(logic, state, !event.mods.shift);
                self.last_outcome = DispatchOutcome::of(self.focus.is_some());
            }
            return self.dismiss(logic, state, topmost);
        };

        if let Key::Composition(CompositionEvent::Commit(text)) = &event.key
            && self
                .prepared_ime_commit
                .as_ref()
                .is_some_and(|(target, committed)| *target == focus && committed == text)
        {
            self.prepared_ime_commit = None;
            return Vec::new();
        }
        if !matches!(&event.key, Key::Composition(CompositionEvent::Commit(_))) {
            self.prepared_ime_commit = None;
        }

        let in_cell = self.in_cell(focus, &event.key);
        event.prop.set_in_cell(in_cell);
        self.say_direction(focus, &event.prop);
        let asker = match in_cell {
            Some((cell, InCell::Sole { .. })) => cell,
            _ => focus,
        };

        let walk = self.walk(state, focus, "keydown", true, Some(&event.prop), &|| {
            DynMessage::new(event.clone())
        });
        let routed = walk.invoked > 0;
        self.last_outcome = DispatchOutcome::of(walk.handled > 0);
        let mut actions = walk.actions;
        if routed {
            match &event.key {
                Key::Composition(CompositionEvent::Preedit { text, .. }) => {
                    self.ime_preedit = Some((focus, text.clone()));
                },
                Key::Composition(CompositionEvent::Commit(_))
                    if self.preparing_ime_commit && event.prop.default_prevented() => {},
                Key::Composition(
                    CompositionEvent::Enabled
                    | CompositionEvent::Commit(_)
                    | CompositionEvent::Disabled,
                ) => self.ime_preedit = None,
                _ => self.ime_preedit = None,
            }
        } else if !matches!(
            &event.key,
            Key::Composition(CompositionEvent::Preedit { .. })
        ) {
            self.ime_preedit = None;
        }
        if routed {
            self.last_default_prevented = event.prop.default_prevented();
        }

        if topmost.is_some() && !event.prop.default_prevented() {
            if routed {
                self.rebuild(logic, state);
            }
            actions.extend(self.dismiss(logic, state, topmost));
            return actions;
        }
        if !event.prop.default_prevented() {
            if let Some(next) = self.along_toolbar(focus, &event) {
                actions.extend(self.set_focus(logic, state, Some(next)));
                self.last_outcome = DispatchOutcome::Handled;
                self.last_default_prevented = true;
                return actions;
            }
            let activates = {
                let dom = self.dom.borrow();
                semantic_activation_matches(&dom, focus, &event.key)
            };
            match event.key {
                Key::Named(NamedKey::Tab) => {
                    self.focus_traverse(logic, state, !event.mods.shift);
                    let moved = DispatchOutcome::of(self.focus != Some(focus));
                    self.last_outcome = self.last_outcome.max(moved);
                    return actions;
                },
                Key::Named(NamedKey::Enter | NamedKey::Space)
                    if activates
                        && self.ctx.has_click(focus)
                        && !self.ctx.has_key(focus)
                        && !self.is_disabled(focus) =>
                {
                    let reached = self.last_outcome;
                    let click = PointerClick::at((0.0, 0.0));
                    actions.extend(self.click(logic, state, focus, click, ClickFrom::Request));
                    self.last_outcome = self.last_outcome.max(reached);
                    self.last_default_prevented = true;
                    return actions;
                },
                _ => {},
            }
        }

        if routed {
            self.rebuild(logic, state);
            let asked = event.prop.take_item_focus();
            if self.focus == Some(focus) && self.focus_request_serial == focus_request_serial {
                let next = asked
                    .filter(|(from, asked)| {
                        matches!(asked, ItemFocus::Own) || self.speaks_for(*from, asker)
                    })
                    .and_then(|(from, asked)| self.item_asked_for(from, asked));
                if let Some(next) = next {
                    actions.extend(self.set_focus(logic, state, Some(next)));
                }
            }
        }

        actions
    }
}
