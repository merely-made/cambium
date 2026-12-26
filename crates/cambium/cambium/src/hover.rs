use core::marker::PhantomData;

use genet_scripted_dom::NodeId;
use meristem::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};

use crate::pod::GenetElement;
use crate::{ElementView, GenetCtx, OptionalAction, PointerArea, Propagation};

const ON_HOVER_ID: ViewId = ViewId::new(0x484F_5645);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverPhase {
    Enter,
    Leave,
    Move,
}

#[derive(Clone, Debug)]
pub struct HoverEvent {
    pub phase: HoverPhase,
    pub local: (f32, f32),
    pub size: (f32, f32),
    /// As in [`crate::PointerEvent`].
    pub area: Option<PointerArea>,
    pub prop: Propagation,
    rebuild_deferred: std::rc::Rc<std::cell::Cell<bool>>,
}

impl HoverEvent {
    pub fn new(phase: HoverPhase, local: (f32, f32), size: (f32, f32)) -> Self {
        Self {
            phase,
            local,
            size,
            area: None,
            prop: Propagation::new(),
            rebuild_deferred: std::rc::Rc::new(std::cell::Cell::new(false)),
        }
    }

    pub fn with_area(mut self, area: Option<PointerArea>) -> Self {
        self.area = area;
        self
    }

    pub fn prevent_default(&self) {
        self.prop.prevent_default();
    }

    pub fn defer_rebuild(&self) {
        self.rebuild_deferred.set(true);
    }

    pub(crate) fn rebuild_is_deferred(&self) -> bool {
        self.rebuild_deferred.get()
    }
}

pub struct OnHover<V, State, Action, F> {
    child: V,
    handler: F,
    phantom: PhantomData<fn() -> (State, Action)>,
}

pub fn on_hover<V, State, Action, OA, F>(child: V, handler: F) -> OnHover<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, HoverEvent) -> OA + 'static,
{
    OnHover {
        child,
        handler,
        phantom: PhantomData,
    }
}

pub struct OnHoverState<S> {
    child_state: S,
    node: NodeId,
    path: Vec<ViewId>,
}

impl<V, State, Action, F> ViewMarker for OnHover<V, State, Action, F> {}

impl<V, State, Action, OA, F> View<State, Action, GenetCtx> for OnHover<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, HoverEvent) -> OA + 'static,
{
    type ViewState = OnHoverState<V::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        ctx.with_id(ON_HOVER_ID, |ctx| {
            let (element, child_state) = self.child.build(ctx, app_state);
            let node = element.node;
            let path = ctx.view_path().to_vec();
            ctx.register_hover(node, path.clone());
            (
                element,
                OnHoverState {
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
        ctx.with_id(ON_HOVER_ID, |ctx| {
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
                ctx.unregister_hover(prev_node);
                let path = ctx.view_path().to_vec();
                ctx.register_hover(node, path.clone());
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
        ctx.with_id(ON_HOVER_ID, |ctx| {
            ctx.unregister_hover(view_state.node);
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
        if first != ON_HOVER_ID {
            return MessageResult::Stale;
        }
        if message.remaining_path().is_empty() {
            match message.take_message::<HoverEvent>() {
                Some(event) => match (self.handler)(app_state, *event).action() {
                    Some(action) => MessageResult::Action(action),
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

impl<V, State, Action, OA, F> ElementView<State, Action> for OnHover<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, HoverEvent) -> OA + 'static,
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, el};
    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::LayoutDom;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct State {
        phases: Vec<HoverPhase>,
    }

    type HoverView = Box<dyn AnyView<State, (), GenetCtx, GenetElement>>;

    fn view(_state: &State) -> HoverView {
        Box::new(on_hover(
            el::<_, State, ()>("div", el::<_, State, ()>("span", "child")),
            |state: &mut State, event: HoverEvent| {
                if event.phase == HoverPhase::Move {
                    event.prevent_default();
                }
                state.phases.push(event.phase);
            },
        ))
    }

    fn event(phase: HoverPhase) -> HoverEvent {
        HoverEvent::new(phase, (8.0, 6.0), (40.0, 20.0))
    }

    #[test]
    fn descendant_hits_route_enter_move_leave_to_the_hover_view() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), view, State::default());
        let root = runner.root();
        let child = {
            let dom = dom.borrow();
            dom.dom_children(root)
                .find(|&node| {
                    dom.element_name(node)
                        .is_some_and(|name| AsRef::<str>::as_ref(&name.local) == "span")
                })
                .expect("hover child")
        };

        assert_eq!(runner.hover_target(child), Some(root));
        runner.dispatch_hover(child, event(HoverPhase::Enter));
        runner.dispatch_hover(child, event(HoverPhase::Move));
        assert!(runner.default_prevented());
        runner.dispatch_hover(child, event(HoverPhase::Leave));
        assert!(!runner.default_prevented());
        assert_eq!(
            runner.state().phases,
            [HoverPhase::Enter, HoverPhase::Move, HoverPhase::Leave]
        );
    }
}
