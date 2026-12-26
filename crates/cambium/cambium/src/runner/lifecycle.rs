use super::*;

/// How often handlers may answer a change of the focus with another one before it is left at that.
const MOST_ANSWERS: usize = 16;

impl<State, V, Action> RunnerTree<State, V, Action>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    pub(crate) fn build(
        dom: DomHandle,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
    ) -> Self {
        let doc_root = dom.borrow().document();
        Self::build_at(dom, doc_root, logic, state)
    }

    pub(crate) fn build_at(
        dom: DomHandle,
        mount: NodeId,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
    ) -> Self {
        let ctx = GenetCtx::new(dom.clone());
        Self::build_in(dom, mount, ctx, logic, state)
    }

    pub(crate) fn build_in(
        dom: DomHandle,
        mount: NodeId,
        mut ctx: GenetCtx,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
    ) -> Self {
        let view = logic(state);
        let (root, view_state) = view.build(&mut ctx, state);

        dom.borrow_mut().insert_before(mount, root.node, None);

        let mut tree = Self {
            dom,
            ctx,
            view,
            view_state,
            root,
            mount,
            focus: None,
            focus_request_serial: 0,
            pointer_capture: None,
            pointer_owner: None,
            ime_preedit: None,
            preparing_ime_commit: false,
            prepared_ime_commit: None,
            last_default_prevented: false,
            last_outcome: DispatchOutcome::Unhandled,
            focus_exits: false,
            focus_exit: None,
            focus_to_show: None,
            focus_cue: FocusCue::default(),
            focus_within: Vec::new(),
            left_off: None,
            file_request: None,
            layers: Vec::new(),
            marked_modal: Vec::new(),
            aside: Default::default(),
            hover_contents: Default::default(),
            waits: Vec::new(),
            at_keys: false,
            foreign: None,
            phantom: PhantomData,
        };
        if tree.settle(state, &[]) {
            tree.rebuild(logic, state);
        } else {
            tree.finish_rebuild();
        }
        tree
    }

    pub(crate) fn mount(&self) -> NodeId {
        self.mount
    }

    pub(crate) fn rebuild(&mut self, logic: &mut impl FnMut(&State) -> V, state: &mut State) {
        for _ in 0..MOST_ANSWERS {
            let (around, next): (Vec<NodeId>, Vec<_>) = match self.focus {
                Some(node) => {
                    let dom = self.dom.borrow();
                    let around = layers::chain(&dom, node);
                    around.map(|node| (node, dom.next_sibling(node))).unzip()
                },
                None => Default::default(),
            };
            self.rebuild_view(logic, state);
            let again = self.settle(state, &around);
            if self.focus.is_none() && !around.is_empty() {
                self.left_off = self.left_off(&around, &next);
            }
            if !again {
                break;
            }
        }
        self.finish_rebuild();
    }

    fn rebuild_view(&mut self, logic: &mut impl FnMut(&State) -> V, state: &mut State) {
        self.sync_interaction_snapshot();
        let next = logic(state);

        let Self {
            ctx,
            view,
            view_state,
            root,
            dom,
            mount,
            ..
        } = self;

        let mut_ref = GenetElementMut {
            node: &mut root.node,
            dom: dom.clone(),
            parent: Some(*mount),
        };
        next.rebuild(view, view_state, ctx, mut_ref, state);

        *view = next;

        self.ctx.drain_nursery();
    }

    /// Moves the focus to where it belongs after a rebuild. Answers whether anything heard of it,
    /// which can call for another one.
    fn settle(&mut self, state: &mut State, around: &[NodeId]) -> bool {
        let old = self.focus;
        let layers = self.settle_layers(around);
        let (mut focus, mut show) = (layers.focus, layers.entered);
        let request = self.ctx.take_focus_request();
        let brought = self.at_keys && request.is_some() && !layers.changed;
        if let Some(request) = request {
            self.focus_request_serial = self.focus_request_serial.wrapping_add(1);
            focus = match request {
                FocusRequest::Focus(node) if self.node_is_admitted(node) => {
                    show = true;
                    Some(node)
                },
                FocusRequest::Blur(node) if focus == Some(node) => self.modal_scope(),
                _ => focus,
            };
        }
        focus = focus.map(|node| self.focus_goes_to(node));
        let heard = self.cancel_lost_capture(state) | self.settle_hover_contents(state);
        if old == focus {
            return heard;
        }
        self.focus = focus;
        self.focus_is_new();
        self.left_off = None;
        if show {
            self.focus_to_show = focus;
        }
        self.prepared_ime_commit = None;
        self.ime_preedit = None;
        let old = old.filter(|node| self.node_is_live(*node));
        self.route_focus_transition(state, old, focus, brought).1 || heard
    }

    fn finish_rebuild(&mut self) {
        if let Some(request) = self.ctx.take_file_request()
            && self.node_is_live(request.node)
        {
            self.file_request = Some(request);
        }
        self.sync_interaction_snapshot();
    }

    pub(super) fn sync_interaction_snapshot(&mut self) {
        let preedit = self
            .ime_preedit
            .as_ref()
            .map(|(node, _)| *node)
            .filter(|node| self.focus == Some(*node));
        self.ctx
            .set_interaction_snapshot(self.focus, preedit, self.pointer_capture);
    }

    pub(crate) fn refresh_routes(&mut self, state: &mut State) {
        self.sync_interaction_snapshot();
        let Self {
            ctx,
            view,
            view_state,
            root,
            dom,
            mount,
            ..
        } = self;
        let mut_ref = GenetElementMut {
            node: &mut root.node,
            dom: dom.clone(),
            parent: Some(*mount),
        };
        ctx.with_route_refresh(|ctx| {
            view.rebuild(view, view_state, ctx, mut_ref, state);
        });
        self.scrub_dead_interaction_handles();
        self.sync_interaction_snapshot();
    }

    pub(crate) fn prepare_subtree_move(
        &mut self,
        logic: &mut impl FnMut(&State) -> V,
        state: &mut State,
        subtree: NodeId,
    ) -> Vec<Action> {
        if !self.node_is_live(subtree) {
            return Vec::new();
        }
        self.sync_interaction_snapshot();
        let mut actions = Vec::new();
        if let Some((target, text)) = self.ime_preedit.clone()
            && self.focus == Some(target)
            && self.is_descendant_or_self(subtree, target)
            && self.node_is_admitted(target)
        {
            let commit = KeyEvent::new(Key::Composition(CompositionEvent::Commit(text.clone())));
            let was_preparing = self.preparing_ime_commit;
            self.preparing_ime_commit = true;
            actions.extend(self.dispatch_key(logic, state, commit.clone()));
            self.preparing_ime_commit = was_preparing;
            if commit.prop.default_prevented() {
                self.ime_preedit = Some((target, text));
                self.prepared_ime_commit = None;
            } else {
                self.ime_preedit = None;
                self.prepared_ime_commit = Some((target, text));
            }
        }
        if self
            .pointer_capture
            .is_some_and(|node| self.is_descendant_or_self(subtree, node))
        {
            let (pointer_id, button) = self.pointer_owner.unwrap_or((0, PointerButton::Primary));
            let mut cancel = PointerEvent::new(crate::PointerPhase::Cancel, (0.0, 0.0), (0.0, 0.0))
                .with_button(button);
            cancel.pointer_id = pointer_id;
            actions.extend(self.dispatch_pointer_up(logic, state, cancel));
        }
        self.sync_interaction_snapshot();
        actions
    }

    pub(crate) fn subtree_move_has_active_interaction(&self, subtree: NodeId) -> bool {
        self.pointer_capture
            .is_some_and(|node| self.is_descendant_or_self(subtree, node))
            || self.ime_preedit.as_ref().is_some_and(|(node, _)| {
                self.focus == Some(*node) && self.is_descendant_or_self(subtree, *node)
            })
    }

    pub(super) fn is_descendant_or_self(&self, ancestor: NodeId, node: NodeId) -> bool {
        let dom = self.dom.borrow();
        let mut current = Some(node);
        while let Some(candidate) = current {
            if candidate == ancestor {
                return true;
            }
            current = dom.parent(candidate);
        }
        false
    }

    pub(super) fn node_is_live(&self, node: NodeId) -> bool {
        self.dom.borrow().is_live(node)
    }

    /// Whether anything at all can reach a node now.
    pub(super) fn node_is_admitted(&self, node: NodeId) -> bool {
        node_is_admitted_in_dom(&self.dom.borrow(), node) && self.reach(node) != Reach::Nowhere
    }

    fn cancel_lost_capture(&mut self, state: &mut State) -> bool {
        let Some(node) = self
            .pointer_capture
            .filter(|node| !self.node_is_admitted(*node))
        else {
            return false;
        };
        let (pointer_id, button) = self.pointer_owner.unwrap_or((0, PointerButton::Primary));
        self.pointer_capture = None;
        self.pointer_owner = None;
        self.node_is_live(node)
            && self.route_pointer_without_rebuild(
                state,
                node,
                PointerEvent::new(crate::PointerPhase::Cancel, (0.0, 0.0), (0.0, 0.0))
                    .with_button(button)
                    .with_pointer_id(pointer_id),
            )
    }

    pub(super) fn scrub_dead_interaction_handles(&mut self) {
        if self.focus.is_some_and(|node| !self.node_is_admitted(node)) {
            self.focus = None;
            self.prepared_ime_commit = None;
            self.ime_preedit = None;
        }
        if self
            .pointer_capture
            .is_some_and(|node| !self.node_is_admitted(node))
        {
            self.pointer_capture = None;
            self.pointer_owner = None;
        }
    }

    pub(crate) fn teardown(mut self) {
        let Self {
            ctx,
            view,
            view_state,
            root,
            dom,
            mount,
            ..
        } = &mut self;
        let mut_ref = GenetElementMut {
            node: &mut root.node,
            dom: dom.clone(),
            parent: Some(*mount),
        };
        view.teardown(view_state, ctx, mut_ref);
        let root_node = root.node;
        dom.borrow_mut().remove(root_node);
        ctx.drain_nursery();
    }
}
