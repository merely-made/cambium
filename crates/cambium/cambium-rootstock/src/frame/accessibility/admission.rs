use super::super::*;
use crate::A11yRejection as Refusal;
use crate::semantics::SemanticProjection;
use crate::semantics::contributed::Contributed;
use accesskit::{Action, NodeId as A11yNodeId, Role};

pub(crate) struct Admission {
    dom: std::rc::Weak<std::cell::RefCell<crate::ScriptedDom>>,
    layout: crate::owned_layout::SemanticStamp,
    contributed: Contributed,
    projection: SemanticProjection,
    index: HashMap<A11yNodeId, usize>,
}

pub(super) struct Target {
    pub node: crate::NodeId,
    /// A press on it may do no more than bring the focus there.
    pub takes_focus: bool,
    pub expanded: Option<bool>,
    pub value: Option<f64>,
    pub step: Option<f64>,
    pub range: (f64, f64),
}

/// Part of a table that can have the focus is offered for a press, whether or not it hears one.
pub(crate) fn is_in_table(role: accesskit::Role) -> bool {
    use accesskit::Role::*;
    matches!(role, Row | Cell | GridCell | ColumnHeader | RowHeader)
}

impl Target {
    fn new(node: crate::NodeId, access: &accesskit::Node) -> Self {
        Self {
            node,
            takes_focus: access.supports_action(Action::SetTextSelection)
                || is_in_table(access.role()),
            expanded: access.is_expanded(),
            value: access.numeric_value(),
            step: access.numeric_value_step(),
            range: (
                access.min_numeric_value().unwrap_or(f64::NEG_INFINITY),
                access.max_numeric_value().unwrap_or(f64::INFINITY),
            ),
        }
    }
}

fn offered(access: &accesskit::Node, action: &A11yAction) -> bool {
    let one_of = |actions: &[Action]| actions.iter().any(|a| access.supports_action(*a));
    match action {
        A11yAction::Click => one_of(&[Action::Click]),
        A11yAction::Focus => one_of(&[Action::Focus]),
        A11yAction::Increment => one_of(&[Action::Increment]),
        A11yAction::Decrement => one_of(&[Action::Decrement]),
        A11yAction::Expand | A11yAction::Collapse => one_of(&[Action::Expand, Action::Collapse]),
        // A number field takes a number as well as a text.
        A11yAction::SetValue(_) => {
            let is_text = access.supports_action(Action::SetTextSelection);
            one_of(&[Action::SetValue]) && (!is_text || access.role() == Role::SpinButton)
        },
        A11yAction::SetText(_) => {
            one_of(&[Action::SetValue]) && access.supports_action(Action::SetTextSelection)
        },
        A11yAction::ReplaceSelectedText(_) => one_of(&[Action::ReplaceSelectedText]),
        A11yAction::SetTextSelection(_) => one_of(&[Action::SetTextSelection]),
        A11yAction::ScrollTextIntoView { .. } => matches!(
            access.role(),
            Role::TextInput
                | Role::MultilineTextInput
                | Role::PasswordInput
                | Role::SearchInput
                | Role::SpinButton
                | Role::EditableComboBox
        ),
        A11yAction::ScrollIntoView(_) => one_of(&[Action::ScrollIntoView]),
        A11yAction::ShowContextMenu => one_of(&[Action::ShowContextMenu]),
    }
}

fn admit(
    projection: &SemanticProjection,
    index: impl Fn(A11yNodeId) -> Option<usize>,
    request: &crate::A11yRequest,
    view: &crate::WindowDom<'_>,
) -> Result<Target, Refusal> {
    let access = |id| index(id).map(|at| &projection.tree.nodes[at].1);
    let node = match &request.target {
        crate::A11yTarget::Node(node) => *node,
        crate::A11yTarget::Produced(produced) => *projection
            .producer_slots
            .get(&produced.slot)
            .ok_or(Refusal::TargetAbsent)?,
    };
    let id = A11yNodeId(view.opaque_id(node));
    if !projection.dom_targets.contains_key(&id) {
        return Err(Refusal::TargetAbsent);
    }
    let mut semantic = access(id)
        .filter(|node| !node.is_hidden())
        .ok_or(Refusal::TargetAbsent)?;
    let scrolls = matches!(
        request.action,
        A11yAction::ScrollIntoView(_) | A11yAction::ScrollTextIntoView { .. }
    );
    if semantic.is_disabled() && !scrolls {
        return Err(Refusal::Disabled);
    }
    if let crate::A11yTarget::Produced(produced) = &request.target {
        let id = projection
            .produced_targets
            .iter()
            .find_map(|(id, target)| (target == produced).then_some(*id))
            .ok_or(Refusal::Unsupported)?;
        semantic = access(id).ok_or(Refusal::TargetAbsent)?;
    }
    if !offered(semantic, &request.action) {
        return Err(Refusal::Unsupported);
    }
    Ok(Target::new(node, semantic))
}

impl<State, Logic, V, T> Host<State, Logic, V, T>
where
    T: crate::HostTree<State>,
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub(super) fn admit_a11y_request(
        &mut self,
        request: &crate::A11yRequest,
    ) -> Result<Target, Refusal> {
        if !self.s.a11y_owner.get() {
            return Err(Refusal::Cancelled);
        }
        if self.s.hidden || self.s.close_requested || !self.native_a11y_context_available() {
            return Err(Refusal::Unavailable);
        }
        if matches!(request.action, A11yAction::SetValue(value) if !value.is_finite()) {
            return Err(Refusal::InvalidValue);
        }
        let (Some(runner), Some(layout)) = (self.s.runner.as_ref(), self.s.layout.as_ref()) else {
            return Err(Refusal::Unavailable);
        };
        let shared = runner.dom();
        let dom = shared.borrow();
        let view = crate::WindowDom::new(&dom, runner.mount());
        let current = || {
            request.publication_is_current(
                &crate::A11yOwner::new(&self.s.a11y_owner),
                &view,
                &self.s.shared.leaves,
                &self.s.shared.producers,
            )
        };
        if !current() {
            return Err(Refusal::StaleTarget);
        }
        let mut contributed = true;
        if let crate::A11yTarget::Node(node) = request.target {
            if !view.contains(node) {
                return Err(Refusal::TargetAbsent);
            }
            contributed = crate::owned_layout::custom_leaf_key(&view, node).is_some();
        }
        let stamp = layout.semantic_stamp(&view);
        let dom_key = std::rc::Rc::downgrade(&shared);
        if !contributed {
            let published = self
                .s
                .a11y_published_inputs
                .as_ref()
                .is_some_and(|inputs| inputs.dom.ptr_eq(&dom_key) && inputs.layout == stamp);
            if let Some(retained) = self.s.a11y_retained.as_ref().filter(|_| published) {
                let (projection, index) = retained.published();
                return admit(projection, |id| index.get(&id).copied(), request, &view);
            }
        }
        let read = || Contributed::read(&self.s.shared.leaves, &self.s.shared.producers);
        let now = contributed.then(read);
        let held = self.s.a11y_admission.take().filter(|held| {
            held.dom.ptr_eq(&dom_key)
                && held.layout == stamp
                && now.as_ref().is_none_or(|now| *now == held.contributed)
        });
        let held = held.unwrap_or_else(|| {
            let projection = crate::project_semantics(
                &view,
                layout,
                &self.s.shared.leaves,
                &self.s.shared.producers,
                runner.focus().map(|node| view.opaque_id(node)),
            );
            Admission {
                dom: dom_key,
                layout: stamp,
                contributed: read(),
                index: crate::semantics::retained::index(&projection),
                projection,
            }
        });
        let admitted = admit(
            &held.projection,
            |id| held.index.get(&id).copied(),
            request,
            &view,
        );
        let still_current = current();
        drop(dom);
        self.s.a11y_admission = Some(held);
        if admitted.is_ok() && !still_current {
            return Err(Refusal::StaleTarget);
        }
        admitted
    }
}
