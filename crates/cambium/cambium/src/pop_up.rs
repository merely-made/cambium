//! What opens from a control and lies over the rest, such as the list of a select box. A host keeps
//! it in view.
use genet_scripted_dom::NodeId;
use meristem::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};

use crate::{ElementView, GenetCtx, GenetElement};

const POP_UP_ID: ViewId = ViewId::new(0x504F_5055);

/// What a host changes about something open for all of it to be in view.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shift {
    /// How far to the right and down it is from where its styles put it.
    pub by: (f32, f32),
    /// Its `max-height`. What is longer than that can be scrolled to.
    pub height: Option<f32>,
}

/// Something that is open over the rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenOver {
    pub node: NodeId,
    pub shift: Shift,
    /// It is a [`pop_up`] or a tip. Anything else moves sideways only.
    pub pops_up: bool,
}

pub struct PopsUp<V> {
    child: V,
}

pub struct PopsUpState<S> {
    child_state: S,
    node: NodeId,
}

/// Says that an element with an absolute position opens from the one around it. A host keeps it in
/// view. Without room for it above or below what it opened from, or beside that, it goes to the
/// other side. Without room on either it gets lower, and can be scrolled.
pub fn pop_up<V>(child: V) -> PopsUp<V> {
    PopsUp { child }
}

impl<V> ViewMarker for PopsUp<V> {}

impl<V, State, Action> View<State, Action, GenetCtx> for PopsUp<V>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
    type ViewState = PopsUpState<V::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        ctx.with_id(POP_UP_ID, |ctx| {
            let (element, child_state) = self.child.build(ctx, app_state);
            let node = element.node;
            ctx.set_pop_up(node, true);
            (element, PopsUpState { child_state, node })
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
        ctx.with_id(POP_UP_ID, |ctx| {
            let child_state = &mut view_state.child_state;
            let inner = element.reborrow_mut();
            self.child
                .rebuild(&prev.child, child_state, ctx, inner, app_state);
            let node = *element.node;
            if node != view_state.node {
                ctx.set_pop_up(view_state.node, false);
                ctx.set_pop_up(node, true);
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
        ctx.with_id(POP_UP_ID, |ctx| {
            ctx.set_pop_up(view_state.node, false);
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
        if message.take_first() != Some(POP_UP_ID) {
            return MessageResult::Stale;
        }
        self.child
            .message(&mut view_state.child_state, message, element, app_state)
    }
}

impl<V, State, Action> ElementView<State, Action> for PopsUp<V>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
}
