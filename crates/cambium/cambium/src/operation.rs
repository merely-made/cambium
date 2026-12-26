use core::marker::PhantomData;

use genet_scripted_dom::NodeId;
use layout_dom_api::LayoutDomMut;
use meristem::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};

use crate::pod::GenetElement;
use crate::{ElementView, GenetCtx, OptionalAction, attr_qual};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum OperationKind {
    Step,
    Expand,
    ContextMenu,
    Leaf,
    Dismiss,
    HoverContent,
    FocusWithin,
    PointerRest,
    Elapsed,
}

impl OperationKind {
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::Step => "data-cambium-on-step",
            Self::Expand => "data-cambium-on-expand",
            Self::ContextMenu => "data-cambium-on-context-menu",
            Self::Leaf => "data-cambium-on-leaf",
            Self::Dismiss => "data-cambium-on-dismiss",
            Self::HoverContent => "data-cambium-on-hover-content",
            Self::FocusWithin => "data-cambium-on-focus-within",
            Self::PointerRest => "data-cambium-on-pointer-rest",
            Self::Elapsed => "data-cambium-on-elapsed",
        }
    }

    const fn view_id(self) -> ViewId {
        ViewId::new(match self {
            Self::Step => 0x5354_4550,
            Self::Expand => 0x4558_504E,
            Self::ContextMenu => 0x4D45_4E55,
            Self::Leaf => 0x4C45_4146,
            Self::Dismiss => 0x4449_534D,
            Self::HoverContent => 0x484F_5643,
            Self::FocusWithin => 0x464F_5749,
            Self::PointerRest => 0x5054_5253,
            Self::Elapsed => 0x454C_4150,
        })
    }
}

pub trait Operation: Clone + core::fmt::Debug + 'static {
    const KIND: OperationKind;

    fn reaches_blocked(&self) -> bool {
        false
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepEvent {
    Increment,
    Decrement,
}

impl Operation for StepEvent {
    const KIND: OperationKind = OperationKind::Step;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExpandEvent {
    pub expanded: bool,
}

impl Operation for ExpandEvent {
    const KIND: OperationKind = OperationKind::Expand;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContextMenuEvent {
    pub local: (f32, f32),
    pub size: (f32, f32),
    pub modifiers: crate::Modifiers,
}

impl Operation for ContextMenuEvent {
    const KIND: OperationKind = OperationKind::ContextMenu;
}

#[derive(Clone, Debug)]
pub struct LeafSignal {
    pub key: u64,
    pub interaction: sprigging::InteractionId,
    pub phase: sprigging::LeafPhase,
    pub action: Option<sprigging::LeafAction>,
}

impl LeafSignal {
    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.action.as_ref()?.get()
    }
}

impl Operation for LeafSignal {
    const KIND: OperationKind = OperationKind::Leaf;

    fn reaches_blocked(&self) -> bool {
        matches!(self.phase, sprigging::LeafPhase::Cancel(_))
    }
}

pub struct OnOperation<V, State, Action, E, F> {
    child: V,
    handler: F,
    enabled: bool,
    phantom: PhantomData<fn(E) -> (State, Action)>,
}

impl<V, State, Action, E, F> OnOperation<V, State, Action, E, F> {
    /// While this is off the element hears of nothing, as if the handler were not there.
    #[must_use]
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

pub(crate) fn on_operation<V, State, Action, E, OA, F>(
    child: V,
    handler: F,
) -> OnOperation<V, State, Action, E, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    E: Operation,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, E) -> OA + 'static,
{
    OnOperation {
        child,
        handler,
        enabled: true,
        phantom: PhantomData,
    }
}

pub fn on_step<V, State, Action, OA, F>(
    child: V,
    handler: F,
) -> OnOperation<V, State, Action, StepEvent, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, StepEvent) -> OA + 'static,
{
    on_operation(child, handler)
}

pub fn on_expand<V, State, Action, OA, F>(
    child: V,
    handler: F,
) -> OnOperation<V, State, Action, ExpandEvent, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, ExpandEvent) -> OA + 'static,
{
    on_operation(child, handler)
}

pub fn on_context_menu<V, State, Action, OA, F>(
    child: V,
    handler: F,
) -> OnOperation<V, State, Action, ContextMenuEvent, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, ContextMenuEvent) -> OA + 'static,
{
    on_operation(child, handler)
}

pub fn on_leaf<V, State, Action, OA, F>(
    child: V,
    handler: F,
) -> OnOperation<V, State, Action, LeafSignal, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, LeafSignal) -> OA + 'static,
{
    on_operation(child, handler)
}

pub struct OnOperationState<S> {
    child_state: S,
    node: NodeId,
    path: Vec<ViewId>,
    enabled: bool,
}

fn attach(ctx: &mut GenetCtx, node: NodeId, kind: OperationKind, enabled: bool) -> Vec<ViewId> {
    let path = ctx.view_path().to_vec();
    if enabled {
        ctx.register_operation(node, kind, path.clone());
        let marker = attr_qual(kind.attribute());
        ctx.dom().borrow_mut().set_attribute(node, marker, "true");
    }
    path
}

impl<V, State, Action, E, F> ViewMarker for OnOperation<V, State, Action, E, F> {}

impl<V, State, Action, E, OA, F> View<State, Action, GenetCtx>
    for OnOperation<V, State, Action, E, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    E: Operation,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, E) -> OA + 'static,
{
    type ViewState = OnOperationState<V::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        ctx.with_id(E::KIND.view_id(), |ctx| {
            let (element, child_state) = self.child.build(ctx, app_state);
            let node = element.node;
            let path = attach(ctx, node, E::KIND, self.enabled);
            (
                element,
                OnOperationState {
                    child_state,
                    node,
                    path,
                    enabled: self.enabled,
                },
            )
        })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        ctx.with_id(E::KIND.view_id(), |ctx| {
            let prev_node = view_state.node;
            self.child.rebuild(
                &prev.child,
                &mut view_state.child_state,
                ctx,
                element.reborrow_mut(),
                app_state,
            );
            let node = *element.node;
            let same = node == prev_node && self.enabled == view_state.enabled;
            if !same || ctx.view_path() != view_state.path.as_slice() {
                ctx.unregister_operation(prev_node, E::KIND);
                if view_state.enabled && !self.enabled && node == prev_node {
                    let marker = attr_qual(E::KIND.attribute());
                    ctx.dom().borrow_mut().remove_attribute(node, marker);
                }
                view_state.path = attach(ctx, node, E::KIND, self.enabled);
                view_state.node = node;
                view_state.enabled = self.enabled;
            }
        });
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(E::KIND.view_id(), |ctx| {
            ctx.unregister_operation(view_state.node, E::KIND);
            self.child
                .teardown(&mut view_state.child_state, ctx, element);
        });
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        if message.take_first() != Some(E::KIND.view_id()) {
            return MessageResult::Stale;
        }
        if !message.remaining_path().is_empty() {
            return self
                .child
                .message(&mut view_state.child_state, message, element, app_state);
        }
        match message.take_message::<E>() {
            Some(event) => match (self.handler)(app_state, *event).action() {
                Some(action) => MessageResult::Action(action),
                None => MessageResult::Nop,
            },
            None => MessageResult::Stale,
        }
    }
}

impl<V, State, Action, E, OA, F> ElementView<State, Action> for OnOperation<V, State, Action, E, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    E: Operation,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, E) -> OA + 'static,
{
}

#[cfg(test)]
#[path = "operation_tests.rs"]
mod tests;
