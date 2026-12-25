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

pub const FOCUSABLE_ATTRIBUTE: &str = "data-cambium-focusable";

pub fn focusable<V>(child: V) -> Focusable<V> {
    focusable_if(child, true)
}

pub fn focusable_if<V>(child: V, enabled: bool) -> Focusable<V> {
    Focusable { child, enabled }
}

impl<V> Focusable<V> {
    pub(crate) fn inner(&self) -> &V {
        &self.child
    }
}

impl<Seq, State, Action, F> Focusable<OnClick<El<Seq, State, Action>, State, Action, F>> {
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<crate::AttrValue>) -> Self {
        self.child = self.child.attr(name, value);
        self
    }

    /// Takes the control out of use: a press does nothing, and Tab passes it over.
    #[must_use]
    pub fn disabled(self, disabled: bool) -> Self {
        match disabled {
            true => self
                .attr("aria-disabled", "true")
                .attr(crate::DISABLED_ATTRIBUTE, ""),
            false => self,
        }
    }

    /// For a button that stays down when it is pressed: whether it is down.
    #[must_use]
    pub fn pressed(self, pressed: impl Into<crate::Checked>) -> Self {
        self.attr("aria-pressed", pressed.into().as_str())
    }

    /// For a control that shows and hides something: whether that shows.
    #[must_use]
    pub fn expanded(self, expanded: bool) -> Self {
        self.attr("aria-expanded", if expanded { "true" } else { "false" })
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
                ctx.mark_focusable(node);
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
                ctx.mark_focusable(node);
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

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::LayoutDom;

    use super::*;
    use crate::{AnyView, GenetAppRunner, KeyEvent, attr_qual, el, on_key};

    type Child = Box<dyn AnyView<u8, (), GenetCtx, GenetElement>>;

    const TAB: u8 = 1;
    const KEYS: u8 = 2;

    fn view(on: &u8) -> Child {
        let keyed = on_key(el::<_, u8, ()>("div", ()), |_: &mut u8, _: KeyEvent| {});
        Box::new(focusable_if(keyed.focusable(on & KEYS != 0), on & TAB != 0))
    }

    #[test]
    fn an_element_is_marked_exactly_while_the_keyboard_can_reach_it() {
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::new(dom.clone(), view as fn(&u8) -> Child, 0u8);
        for on in [0, TAB, TAB | KEYS, KEYS, 0, KEYS, TAB] {
            runner.update(|state| *state = on);
            let mark = attr_qual(FOCUSABLE_ATTRIBUTE);
            let marked = dom
                .borrow()
                .attribute(runner.root(), &mark.ns, &mark.local)
                .is_some();
            assert_eq!(marked, on != 0, "{on}");
            assert_eq!(!runner.focusables().is_empty(), on != 0, "{on}");
        }
    }
}
