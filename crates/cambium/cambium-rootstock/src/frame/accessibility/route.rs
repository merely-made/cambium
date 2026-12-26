use super::super::*;
use super::admission::Target;
use crate::{A11yDispatch, A11yRejection, NodeId, ScrollAlign};
use accesskit::{Action, ActionData};
use cambium::history::By;
use cambium::{
    ContextMenuEvent, DispatchOutcome, ExpandEvent, OperationKind, StepEvent, TextCommand,
    ValueEvent,
};

impl From<DispatchOutcome> for A11yDispatch {
    fn from(outcome: DispatchOutcome) -> Self {
        match outcome {
            DispatchOutcome::Handled => Self::Handled,
            DispatchOutcome::Unchanged => Self::Unchanged,
            DispatchOutcome::Unhandled => Self::Unhandled,
            DispatchOutcome::Refused => Self::Rejected(A11yRejection::Unavailable),
        }
    }
}

fn for_a_leaf(action: &A11yAction) -> Option<(Action, Option<ActionData>)> {
    let text = |text: &str| Some(ActionData::Value(text.into()));
    Some(match action {
        A11yAction::Click => (Action::Click, None),
        A11yAction::Increment => (Action::Increment, None),
        A11yAction::Decrement => (Action::Decrement, None),
        A11yAction::Expand => (Action::Expand, None),
        A11yAction::Collapse => (Action::Collapse, None),
        A11yAction::SetValue(value) => (Action::SetValue, Some(ActionData::NumericValue(*value))),
        A11yAction::SetText(value) => (Action::SetValue, text(value)),
        A11yAction::ReplaceSelectedText(value) => (Action::ReplaceSelectedText, text(value)),
        A11yAction::ShowContextMenu => (Action::ShowContextMenu, None),
        A11yAction::Focus
        | A11yAction::ScrollIntoView(_)
        | A11yAction::ScrollTextIntoView { .. }
        | A11yAction::SetTextSelection(_) => return None,
    })
}

type Placed = ((f32, f32), (f32, f32));

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub(super) fn route_a11y_request(
        &mut self,
        request: &crate::A11yRequest,
        target: &Target,
    ) -> A11yDispatch {
        self.aim(target.node);
        let said = self.route_to_element(request, target);
        if said != A11yDispatch::Unhandled || !matches!(request.target, crate::A11yTarget::Node(_))
        {
            return said;
        }
        let taken = for_a_leaf(&request.action)
            .is_some_and(|(action, data)| self.ask_leaf(target.node, action, data));
        if !taken {
            return said;
        }
        self.handled_by(By::Leaf);
        A11yDispatch::Handled
    }

    fn route_to_element(&mut self, request: &crate::A11yRequest, target: &Target) -> A11yDispatch {
        let node = target.node;
        match &request.action {
            A11yAction::ScrollIntoView(align) => self.scroll_to(node, *align),
            A11yAction::Click => {
                if let crate::A11yTarget::Produced(produced) = &request.target {
                    let child = request.provenance.as_ref().and_then(|p| p.child());
                    self.act_on_produced(produced, child, node)
                } else {
                    match self.activate(target) {
                        A11yDispatch::Unhandled => self.open_or_close(target),
                        said => said,
                    }
                }
            },
            A11yAction::Focus => self.focus_on(node),
            A11yAction::Increment => self.step(target, StepEvent::Increment),
            A11yAction::Decrement => self.step(target, StepEvent::Decrement),
            A11yAction::Expand => self.expand(target, true),
            A11yAction::Collapse => self.expand(target, false),
            A11yAction::SetValue(value) => {
                let event = ValueEvent { value: *value };
                self.with_tree(|tree| tree.dispatch_value(node, event))
            },
            A11yAction::SetText(text) => self.edit(node, TextCommand::ReplaceAll(text.clone())),
            A11yAction::ReplaceSelectedText(text) => {
                self.edit(node, TextCommand::Insert(text.clone()))
            },
            A11yAction::SetTextSelection(selection) => {
                self.edit(node, TextCommand::SetSelection(*selection))
            },
            A11yAction::ScrollTextIntoView { byte, align } => self
                .scroll_with(|layout, view| Some(layout.text_into_view(view, node, *byte, *align))),
            A11yAction::ShowContextMenu => self.context_menu(node, false).into(),
        }
    }

    fn with_tree(&mut self, dispatch: impl FnOnce(&mut T)) -> A11yDispatch {
        let tree = self.s.runner.as_mut().expect("admission requires a runner");
        dispatch(tree);
        tree.outcome().into()
    }

    fn act_on_produced(
        &mut self,
        produced: &crate::ProducedAction,
        child: Option<&crate::ProducerChildToken>,
        slot: NodeId,
    ) -> A11yDispatch {
        match self.s.shared.producers.act_checked(produced, child) {
            crate::ProducerActionDispatch::Dispatched => {
                let tree = self.s.runner.as_mut().expect("admission requires a runner");
                tree.show_focus();
                tree.set_focus(Some(slot));
                A11yDispatch::Handled
            },
            crate::ProducerActionDispatch::Declined => A11yDispatch::ProducerDeclined,
            crate::ProducerActionDispatch::StaleTarget => {
                A11yDispatch::Rejected(crate::A11yRejection::StaleTarget)
            },
        }
    }

    fn activate(&mut self, target: &Target) -> A11yDispatch {
        let node = target.node;
        let (centre, _) = self.centre_of(node, node);
        let event = PointerClick::at(centre);
        let tree = self.s.runner.as_mut().expect("admission requires a runner");
        let before = tree.focus();
        tree.dispatch_activation(node, event);
        match tree.outcome() {
            DispatchOutcome::Unhandled if target.takes_focus && tree.focus() == Some(node) => {
                if before == Some(node) {
                    A11yDispatch::Unchanged
                } else {
                    A11yDispatch::Handled
                }
            },
            outcome => outcome.into(),
        }
    }

    /// What a click does to something that hears no clicks, but opens and closes.
    fn open_or_close(&mut self, target: &Target) -> A11yDispatch {
        let node = target.node;
        let tree = self.s.runner.as_ref().expect("admission requires a runner");
        match target.expanded {
            Some(expanded) if tree.takes_operation(node, OperationKind::Expand) => {
                let event = ExpandEvent {
                    expanded: !expanded,
                };
                self.with_tree(|tree| tree.dispatch_operation(node, event))
            },
            _ => A11yDispatch::Unhandled,
        }
    }

    fn focus_on(&mut self, node: NodeId) -> A11yDispatch {
        let tree = self.s.runner.as_mut().expect("admission requires a runner");
        let before = tree.focus();
        if before == Some(node) {
            return A11yDispatch::Unchanged;
        }
        tree.show_focus();
        tree.set_focus(Some(node));
        if tree.focus().is_some() && tree.focus() != before {
            A11yDispatch::Handled
        } else {
            A11yDispatch::Unhandled
        }
    }

    fn step(&mut self, target: &Target, step: StepEvent) -> A11yDispatch {
        let node = target.node;
        let tree = self.s.runner.as_ref().expect("admission requires a runner");
        if tree.takes_operation(node, OperationKind::Step) {
            return self.with_tree(|tree| tree.dispatch_operation(node, step));
        }
        let (Some(value), Some(by)) = (target.value, target.step) else {
            return A11yDispatch::Unhandled;
        };
        let moved = match step {
            StepEvent::Increment => value + by,
            StepEvent::Decrement => value - by,
        };
        let moved = moved.max(target.range.0).min(target.range.1);
        if moved == value {
            return A11yDispatch::Unchanged;
        }
        self.with_tree(|tree| tree.dispatch_value(node, ValueEvent { value: moved }))
    }

    fn expand(&mut self, target: &Target, expanded: bool) -> A11yDispatch {
        let node = target.node;
        if target.expanded == Some(expanded) {
            return A11yDispatch::Unchanged;
        }
        let tree = self.s.runner.as_ref().expect("admission requires a runner");
        if tree.takes_operation(node, OperationKind::Expand) {
            return self.with_tree(|tree| tree.dispatch_operation(node, ExpandEvent { expanded }));
        }
        self.activate(target)
    }

    fn edit(&mut self, node: NodeId, edit: TextCommand) -> A11yDispatch {
        self.with_tree(|tree| tree.dispatch_edit(node, edit))
    }

    fn scroll_to(&mut self, node: NodeId, align: ScrollAlign) -> A11yDispatch {
        self.scroll_with(|layout, view| {
            let mut at = Some(node);
            while let Some(node) = at.filter(|node| layout.painted_rect(view, *node).is_none()) {
                at = view.parent(node);
            }
            Some(layout.scroll_into_view(view, at?, align))
        })
    }

    fn scroll_with(
        &mut self,
        scroll: impl FnOnce(
            &mut crate::OwnedLayout,
            &crate::WindowDom<'_>,
        ) -> Option<Vec<crate::ScrollTarget>>,
    ) -> A11yDispatch {
        let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_mut()) else {
            return A11yDispatch::Unhandled;
        };
        let dom = runner.dom();
        let dom = dom.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        let Some(moved) = scroll(layout, &view) else {
            return A11yDispatch::Unhandled;
        };
        if moved.is_empty() {
            return A11yDispatch::Unchanged;
        }
        let now = crate::Instant::now();
        for target in moved {
            self.s.scrollbar_fade.note(target, now);
        }
        A11yDispatch::Handled
    }

    fn centre_of(&self, node: NodeId, within: NodeId) -> Placed {
        let place = || {
            let runner = self.s.runner.as_ref()?;
            let layout = self.s.layout.as_ref()?;
            let dom = runner.dom();
            let dom = dom.borrow();
            let view = crate::WindowDom::new(&dom, runner.mount());
            let mut at = Some(node);
            let [x, y, width, height] = loop {
                let node = at?;
                let geometry = layout.element_geometry(&view, node);
                if let Some(bounds) = geometry.and_then(|geometry| geometry.border_bounds()) {
                    break bounds;
                }
                at = view.parent(node);
            };
            let (left, top) = layout.viewport_scroll();
            let centre = (x + width / 2.0 - left, y + height / 2.0 - top);
            layout.local_coordinates(&view, within, centre)
        };
        place().unwrap_or_default()
    }

    pub(crate) fn context_menu(&mut self, hit: NodeId, at_cursor: bool) -> DispatchOutcome {
        let Some(owner) = self
            .s
            .runner
            .as_ref()
            .and_then(|tree| tree.operation_target(hit, OperationKind::ContextMenu))
        else {
            return DispatchOutcome::Unhandled;
        };
        let placed = if at_cursor {
            self.input_local(owner)
        } else {
            Some(self.centre_of(hit, owner))
        };
        let Some((local, size)) = placed else {
            return DispatchOutcome::Unhandled;
        };
        let event = ContextMenuEvent {
            local,
            size,
            modifiers: self.s.modifiers.into(),
        };
        let tree = self
            .s
            .runner
            .as_mut()
            .expect("the owner came from the runner");
        tree.dispatch_operation(owner, event);
        let outcome = tree.outcome();
        self.note_dispatch(owner, By::ContextMenu);
        outcome
    }
}
