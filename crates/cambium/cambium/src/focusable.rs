use core::marker::PhantomData;

use genet_scripted_dom::NodeId;
use meristem::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};

use crate::pod::GenetElement;
use crate::{El, ElementView, GenetCtx, OnClick};

const ON_FOCUSABLE_ID: ViewId = ViewId::new(0x46C5_2A63);

pub struct Focusable<V> {
    child: V,
    enabled: bool,
}

pub struct FocusableState<S> {
    child_state: S,
    node: NodeId,
    enabled: bool,
    phantom: PhantomData<()>,
}

pub fn focusable<V>(child: V) -> Focusable<V> {
    focusable_if(child, true)
}

pub fn focusable_if<V>(child: V, enabled: bool) -> Focusable<V> {
    Focusable { child, enabled }
}

impl<Seq, State, Action, F> Focusable<OnClick<El<Seq, State, Action>, State, Action, F>> {
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.child = self.child.attr(name, value);
        self
    }
}

impl<V> ViewMarker for Focusable<V> {}

impl<V, State, Action> View<State, Action, GenetCtx> for Focusable<V>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
    type ViewState = FocusableState<V::ViewState>;

    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        ctx.with_id(ON_FOCUSABLE_ID, |ctx| {
            let (element, child_state) = self.child.build(ctx, app_state);
            let node = element.node;
            if self.enabled {
                ctx.register_focusable(node);
            }
            (
                element,
                FocusableState {
                    child_state,
                    node,
                    enabled: self.enabled,
                    phantom: PhantomData,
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
        ctx.with_id(ON_FOCUSABLE_ID, |ctx| {
            let prev_node = view_state.node;
            self.child.rebuild(
                &prev.child,
                &mut view_state.child_state,
                ctx,
                element.reborrow_mut(),
                app_state,
            );
            let node = *element.node;
            if node != prev_node || self.enabled != view_state.enabled {
                if view_state.enabled {
                    ctx.unregister_focusable(prev_node);
                }
                if self.enabled {
                    ctx.register_focusable(node);
                }
                if view_state.enabled && !self.enabled && !ctx.is_focusable(prev_node) {
                    ctx.request_blur(prev_node);
                }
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
        ctx.with_id(ON_FOCUSABLE_ID, |ctx| {
            if view_state.enabled {
                ctx.unregister_focusable(view_state.node);
            }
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
        let Some(first) = message.take_first() else {
            return MessageResult::Stale;
        };
        if first != ON_FOCUSABLE_ID {
            return MessageResult::Stale;
        }
        self.child
            .message(&mut view_state.child_state, message, element, app_state)
    }
}

impl<V, State, Action> ElementView<State, Action> for Focusable<V>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
}
