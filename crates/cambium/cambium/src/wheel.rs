use core::marker::PhantomData;

use genet_scripted_dom::NodeId;
use meristem::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};

use crate::pod::GenetElement;
use crate::{ElementView, GenetCtx, OptionalAction, Propagation};

const ON_WHEEL_ID: ViewId = ViewId::new(0x5748_4C45);

#[derive(Clone, Debug)]
pub struct WheelEvent {
    pub delta: (f32, f32),
    pub modifiers: crate::Modifiers,
    pub local: (f32, f32),
    pub size: (f32, f32),
    pub prop: Propagation,
}

impl WheelEvent {
    pub fn new(delta: (f32, f32), local: (f32, f32), size: (f32, f32)) -> Self {
        Self {
            delta,
            modifiers: crate::Modifiers::default(),
            local,
            size,
            prop: Propagation::new(),
        }
    }

    pub fn with_modifiers(mut self, modifiers: crate::Modifiers) -> Self {
        self.modifiers = modifiers;
        self
    }

    pub fn prevent_default(&self) {
        self.prop.prevent_default();
    }
}

pub struct OnWheel<V, State, Action, F> {
    child: V,
    handler: F,
    phantom: PhantomData<fn() -> (State, Action)>,
}

pub fn on_wheel<V, State, Action, OA, F>(child: V, handler: F) -> OnWheel<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, WheelEvent) -> OA + 'static,
{
    OnWheel {
        child,
        handler,
        phantom: PhantomData,
    }
}

pub struct OnWheelState<S> {
    child_state: S,
    node: NodeId,
    path: Vec<ViewId>,
}

impl<V, State, Action, F> ViewMarker for OnWheel<V, State, Action, F> {}

impl<V, State, Action, OA, F> View<State, Action, GenetCtx> for OnWheel<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, WheelEvent) -> OA + 'static,
{
    type ViewState = OnWheelState<V::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        ctx.with_id(ON_WHEEL_ID, |ctx| {
            let (element, child_state) = self.child.build(ctx, app_state);
            let node = element.node;
            let path = ctx.view_path().to_vec();
            ctx.register_wheel(node, path.clone());
            (
                element,
                OnWheelState {
                    child_state,
                    node,
                    path,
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
        ctx.with_id(ON_WHEEL_ID, |ctx| {
            let prev_node = view_state.node;
            self.child.rebuild(
                &prev.child,
                &mut view_state.child_state,
                ctx,
                element.reborrow_mut(),
                app_state,
            );
            let node = *element.node;
            if node != prev_node || ctx.view_path() != view_state.path.as_slice() {
                ctx.unregister_wheel(prev_node);
                let path = ctx.view_path().to_vec();
                ctx.register_wheel(node, path.clone());
                view_state.node = node;
                view_state.path = path;
            }
        });
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(ON_WHEEL_ID, |ctx| {
            ctx.unregister_wheel(view_state.node);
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
        if first != ON_WHEEL_ID {
            return MessageResult::Stale;
        }
        if message.remaining_path().is_empty() {
            match message.take_message::<WheelEvent>() {
                Some(event) => match (self.handler)(app_state, *event).action() {
                    Some(a) => MessageResult::Action(a),
                    None => MessageResult::Nop,
                },
                None => MessageResult::Stale,
            }
        } else {
            self.child
                .message(&mut view_state.child_state, message, element, app_state)
        }
    }
}

impl<V, State, Action, OA, F> ElementView<State, Action> for OnWheel<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, WheelEvent) -> OA + 'static,
{
}
