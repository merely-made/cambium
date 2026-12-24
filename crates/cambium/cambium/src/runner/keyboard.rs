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
        if old == new {
            return (Vec::new(), false);
        }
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
        let (more, heard) = self.focus_moved(state, brought);
        actions.extend(more);
        (actions, routed || heard)
    }

    /// Moves the focus, and tells what it left and what has it now.
    pub(super) fn move_focus(
        &mut self,
        state: &mut State,
        next: Option<NodeId>,
        brought: bool,
    ) -> (Vec<Action>, bool) {
        let old = std::mem::replace(&mut self.focus, next);
        if old != next {
            self.prepared_ime_commit = None;
            self.ime_preedit = None;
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
        if old != next {
            self.focus_to_show = next;
            self.rebuild(logic, state);
        }
        actions
    }

    pub(crate) fn take_focus_to_show(&mut self) -> Option<NodeId> {
        let shown = self.focus_to_show.take();
        shown.filter(|node| self.focus == Some(*node))
    }

    pub(crate) fn focusables(&self) -> Vec<NodeId> {
        self.focusables_in(self.modal_scope().unwrap_or(self.mount), None)
    }

    /// What Tab stops at in an element, and `focused` as well wherever it stands in there.
    pub(super) fn focusables_in(&self, node: NodeId, focused: Option<NodeId>) -> Vec<NodeId> {
        let dom = self.dom.borrow();
        if !node_is_accessibility_admitted_in_dom(&dom, node) {
            return Vec::new();
        }
        let mut focusables = Focusables {
            dom: &dom,
            ctx: &self.ctx,
            focused,
            found: Vec::new(),
        };
        focusables.collect(node, disabled::disabled_at(&dom, node).is_none());
        focusables.found
    }

    pub(crate) fn focus_traverse(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        forward: bool,
    ) {
        let exit = if forward {
            FocusExit::Forward
        } else {
            FocusExit::Backward
        };
        let scope = self.modal_scope();
        let exits = self.focus_exits && scope.is_none();
        // Tab goes on from a control that was turned off while it had the focus.
        let focusables = self.focusables_in(scope.unwrap_or(self.mount), self.focus);
        if focusables.is_empty() {
            if exits {
                self.focus_exit = Some(exit);
            } else if scope.is_some() {
                self.set_focus(logic, state, scope);
            }
            return;
        }
        let next = match self
            .focus
            .and_then(|f| focusables.iter().position(|&n| n == f))
        {
            Some(i) => {
                let len = focusables.len();
                let at_edge = if forward { i + 1 == len } else { i == 0 };
                if exits && at_edge {
                    self.focus_exit = Some(exit);
                    self.set_focus(logic, state, None);
                    return;
                }
                if forward {
                    (i + 1) % len
                } else {
                    (i + len - 1) % len
                }
            },
            None => {
                if forward {
                    0
                } else {
                    focusables.len() - 1
                }
            },
        };
        self.set_focus(logic, state, Some(focusables[next]));
        // Also when there is only one, and the page was scrolled away from it.
        self.focus_to_show = self.focus;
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
        let actions = self.answer_key(logic, state, event);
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
        event.prop.take_tab_focus();
        event.prop.set_key_target(None);
        self.scrub_dead_interaction_handles();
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

        let chain: Vec<NodeId> = {
            let dom = self.dom.borrow();
            let mut chain = Vec::new();
            let mut current = Some(focus);
            while let Some(node) = current {
                chain.push(node);
                current = dom.parent(node);
            }
            chain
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
                    actions.extend(self.click(logic, state, focus, click, true));
                    self.last_outcome = self.last_outcome.max(reached);
                    self.last_default_prevented = true;
                    return actions;
                },
                _ => {},
            }
        }

        if routed {
            self.rebuild(logic, state);
            let request = event.prop.take_tab_focus();
            if self.focus == Some(focus) && self.focus_request_serial == focus_request_serial {
                let next = request.and_then(|(origin, group, index)| {
                    let dom = self.dom.borrow();
                    let owned = |node| {
                        let mut current = Some(node);
                        while let Some(node) = current {
                            if !dom.is_live(node) {
                                return false;
                            }
                            if node == self.root.node {
                                return true;
                            }
                            current = dom.parent(node);
                        }
                        false
                    };
                    if origin != focus
                        || !chain.contains(&origin)
                        || !owned(origin)
                        || !owned(group)
                        || dom.parent(origin) != Some(group)
                        || !self.ctx.has_key(origin)
                        || attr(&dom, origin, "role") != Some("tab")
                        || attr(&dom, group, "role") != Some("tablist")
                    {
                        return None;
                    }
                    let candidate = dom.dom_children(group).into_iter().nth(index)?;
                    (owned(candidate)
                        && self.ctx.is_focusable(candidate)
                        && self.ctx.has_key(candidate)
                        && attr(&dom, candidate, "role") == Some("tab")
                        && attr(&dom, candidate, "aria-selected") == Some("true")
                        && attr(&dom, candidate, "tabindex") == Some("0"))
                    .then_some(candidate)
                });
                if let Some(next) = next {
                    actions.extend(self.set_focus(logic, state, Some(next)));
                }
            }
        }

        actions
    }
}
