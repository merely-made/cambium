//! A focus scope is a part of the view that the focus goes into when it opens and leaves when it
//! closes. One that contains keeps everything outside it out of use for that time.
use genet_scripted_dom::NodeId;
use meristem::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};

use crate::operation::{OnOperation, Operation, OperationKind, on_operation};
use crate::{ElementView, GenetCtx, GenetElement, OptionalAction, OverlayDismiss};

const FOCUS_SCOPE_ID: ViewId = ViewId::new(0x5343_4F50);

/// The runner sets this on open scopes that contain: `true` on the last, which everything outside
/// it has to wait for, and `waiting` on those below.
pub const MODAL_ATTRIBUTE: &str = "data-cambium-modal";

/// Keeps an element in use beside an open scope that contains: `any` beside every one, `group`
/// beside one that opened inside the element.
pub const BESIDE_MODAL_ATTRIBUTE: &str = "data-cambium-beside-modal";

/// Where the focus goes when a scope opens. What asks for it with `request_focus` comes first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InitialFocus {
    /// To what Tab comes to first, or to the scope itself if there is no such thing.
    #[default]
    First,
    /// Only to what asks for it. If nothing does, a scope that contains takes it itself.
    Requested,
    /// To the scope itself.
    Container,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusScope {
    /// Nothing outside can be used, and Tab stays inside.
    pub contain: bool,
    /// When the scope closes, the focus goes back to where it was.
    pub restore: bool,
    pub initial: InitialFocus,
}

impl FocusScope {
    /// For a dialog that has to be answered or closed first.
    pub const fn modal() -> Self {
        Self {
            contain: true,
            restore: true,
            initial: InitialFocus::First,
        }
    }

    /// For something that takes the focus itself, as a menu does, and gives it back.
    pub const fn returning() -> Self {
        Self {
            contain: false,
            restore: true,
            initial: InitialFocus::Requested,
        }
    }

    #[must_use]
    pub const fn with_initial(mut self, initial: InitialFocus) -> Self {
        self.initial = initial;
        self
    }
}

pub struct FocusScoped<V> {
    child: V,
    scope: Option<FocusScope>,
}

pub struct FocusScopedState<S> {
    child_state: S,
    node: NodeId,
}

/// Makes an element a focus scope for as long as it is there and can be seen.
pub fn focus_scope<V>(child: V, scope: impl Into<Option<FocusScope>>) -> FocusScoped<V> {
    FocusScoped {
        child,
        scope: scope.into(),
    }
}

impl Operation for OverlayDismiss {
    const KIND: OperationKind = OperationKind::Dismiss;
}

/// Hears of Escape when nothing opened later is there to hear of it, wherever the focus is.
pub fn on_dismiss<V, State, Action, OA, F>(
    child: V,
    handler: F,
) -> OnOperation<V, State, Action, OverlayDismiss, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, OverlayDismiss) -> OA + 'static,
{
    on_operation(child, handler)
}

impl<V> ViewMarker for FocusScoped<V> {}

impl<V, State, Action> View<State, Action, GenetCtx> for FocusScoped<V>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
    type ViewState = FocusScopedState<V::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        ctx.with_id(FOCUS_SCOPE_ID, |ctx| {
            let (element, child_state) = self.child.build(ctx, app_state);
            let node = element.node;
            ctx.set_scope(node, self.scope);
            (element, FocusScopedState { child_state, node })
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
        ctx.with_id(FOCUS_SCOPE_ID, |ctx| {
            self.child.rebuild(
                &prev.child,
                &mut view_state.child_state,
                ctx,
                element.reborrow_mut(),
                app_state,
            );
            let node = *element.node;
            if node != view_state.node || self.scope != prev.scope {
                ctx.set_scope(view_state.node, None);
                ctx.set_scope(node, self.scope);
                view_state.node = node;
            }
        });
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(FOCUS_SCOPE_ID, |ctx| {
            ctx.set_scope(view_state.node, None);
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
        if message.take_first() != Some(FOCUS_SCOPE_ID) {
            return MessageResult::Stale;
        }
        self.child
            .message(&mut view_state.child_state, message, element, app_state)
    }
}

impl<V, State, Action> ElementView<State, Action> for FocusScoped<V>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
}
