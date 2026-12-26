use core::marker::PhantomData;

use genet_scripted_dom::NodeId;
use meristem::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};

use crate::pod::GenetElement;
use crate::{El, ElementView, Focusable, GenetCtx, OptionalAction, focusable};

const ON_CLICK_ID: ViewId = ViewId::new(0x5546_2453);

#[derive(Clone, Debug)]
pub struct PointerClick {
    pub local: (f32, f32),
    pub modifiers: crate::Modifiers,
    /// Whether it was meant for a control inside the element, which hears of it by itself.
    pub on_control: bool,
    pub prop: crate::Propagation,
}

impl PointerClick {
    pub fn at(local: (f32, f32)) -> Self {
        Self {
            local,
            modifiers: crate::Modifiers::default(),
            on_control: false,
            prop: crate::Propagation::new(),
        }
    }

    pub fn with_modifiers(mut self, modifiers: crate::Modifiers) -> Self {
        self.modifiers = modifiers;
        self
    }

    pub fn stop_propagation(&self) {
        self.prop.stop_propagation();
    }

    pub fn stop_immediate_propagation(&self) {
        self.prop.stop_immediate_propagation();
    }

    pub fn prevent_default(&self) {
        self.prop.prevent_default();
    }
}

pub struct OnClick<V, State, Action, F> {
    child: V,
    handler: F,
    capture: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State, Action, F> OnClick<V, State, Action, F> {
    pub(crate) fn inner(&self) -> &V {
        &self.child
    }

    pub fn capture(mut self, value: bool) -> Self {
        self.capture = value;
        self
    }
}

impl<Seq, State, Action, F> OnClick<El<Seq, State, Action>, State, Action, F> {
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<crate::AttrValue>) -> Self {
        self.child = self.child.attr(name, value);
        self
    }
}

pub fn on_click<V, State, Action, OA, F>(child: V, handler: F) -> OnClick<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    OnClick {
        child,
        handler,
        capture: false,
        phantom: PhantomData,
    }
}

pub fn clickable<V, State, Action, OA, F>(
    child: V,
    handler: F,
) -> Focusable<OnClick<V, State, Action, F>>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    focusable(on_click(child, handler))
}

pub struct OnClickState<S> {
    child_state: S,
    node: NodeId,
    path: Vec<ViewId>,
}

impl<V, State, Action, F> ViewMarker for OnClick<V, State, Action, F> {}

impl<V, State, Action, OA, F> View<State, Action, GenetCtx> for OnClick<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    type ViewState = OnClickState<V::ViewState>;

    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        ctx.with_id(ON_CLICK_ID, |ctx| {
            let (element, child_state) = self.child.build(ctx, app_state);
            let node = element.node;
            let path = ctx.view_path().to_vec();
            ctx.register_click(node, path.clone(), self.capture);
            (
                element,
                OnClickState {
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
        ctx.with_id(ON_CLICK_ID, |ctx| {
            let prev_node = view_state.node;
            self.child.rebuild(
                &prev.child,
                &mut view_state.child_state,
                ctx,
                element.reborrow_mut(),
                app_state,
            );
            let node = *element.node;
            if node != prev_node
                || ctx.view_path() != view_state.path.as_slice()
                || self.capture != prev.capture
            {
                ctx.unregister_click(prev_node, &view_state.path);
                let path = ctx.view_path().to_vec();
                ctx.register_click(node, path.clone(), self.capture);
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
        ctx.with_id(ON_CLICK_ID, |ctx| {
            ctx.unregister_click(view_state.node, &view_state.path);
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
        if first != ON_CLICK_ID {
            return MessageResult::Stale;
        }
        if message.remaining_path().is_empty() {
            match message.take_message::<PointerClick>() {
                Some(mut event) => {
                    event.on_control = event.prop.is_for_control_in(view_state.node);
                    match (self.handler)(app_state, *event).action() {
                        Some(a) => MessageResult::Action(a),
                        None => MessageResult::Nop,
                    }
                },
                None => MessageResult::Stale,
            }
        } else {
            self.child
                .message(&mut view_state.child_state, message, element, app_state)
        }
    }
}

impl<V, State, Action, OA, F> ElementView<State, Action> for OnClick<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
}
