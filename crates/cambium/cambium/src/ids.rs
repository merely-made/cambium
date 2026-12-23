//! Ids that tie the parts of a control together, as `aria-labelledby` and its kin need.
use std::marker::PhantomData;

use meristem::{MessageCtx, MessageResult, Mut, View, ViewMarker};

use crate::events::NativeOwner;
use crate::{ElementView, GenetCtx, GenetElement};

/// Names the parts of one view, apart from those of every other view in its document.
#[derive(Clone)]
pub struct IdScope {
    base: String,
    owner: NativeOwner,
}

impl IdScope {
    pub(crate) fn new(base: String, owner: NativeOwner) -> Self {
        Self { base, owner }
    }

    pub fn id(&self, part: &str) -> String {
        format!("{}-{part}", self.base)
    }
}

pub struct WithIds<F, V> {
    view: F,
    phantom: PhantomData<fn() -> V>,
}

pub struct WithIdsState<V, S> {
    ids: IdScope,
    child: V,
    child_state: S,
}

/// Builds a view whose parts refer to each other. Its ids stay as they are while it lives.
pub fn with_ids<V>(view: impl Fn(&IdScope) -> V) -> WithIds<impl Fn(&IdScope) -> V, V> {
    WithIds {
        view,
        phantom: PhantomData,
    }
}

impl<F, V> ViewMarker for WithIds<F, V> {}

impl<F, V, State, Action> View<State, Action, GenetCtx> for WithIds<F, V>
where
    State: 'static,
    Action: 'static,
    F: Fn(&IdScope) -> V + 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement> + 'static,
{
    type ViewState = WithIdsState<V, V::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let ids = ctx.id_scope();
        let child = (self.view)(&ids);
        let (element, child_state) = child.build(ctx, app_state);
        let state = WithIdsState {
            ids,
            child,
            child_state,
        };
        (element, state)
    }

    fn rebuild(
        &self,
        _: &Self,
        state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        // A view that moved to another window could meet its own ids there.
        if !state.ids.owner.is(&ctx.native_owner()) {
            state.ids = ctx.id_scope();
        }
        let next = (self.view)(&state.ids);
        next.rebuild(
            &state.child,
            &mut state.child_state,
            ctx,
            element,
            app_state,
        );
        state.child = next;
    }

    fn teardown(
        &self,
        state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        state.child.teardown(&mut state.child_state, ctx, element);
    }

    fn message(
        &self,
        state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        state
            .child
            .message(&mut state.child_state, message, element, app_state)
    }
}

impl<F, V, State, Action> ElementView<State, Action> for WithIds<F, V>
where
    State: 'static,
    Action: 'static,
    F: Fn(&IdScope) -> V + 'static,
    V: ElementView<State, Action> + 'static,
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DomHandle, GenetAppRunner, el};
    use genet_scripted_dom::{NodeId, ScriptedDom};
    use layout_dom_api::{LayoutDom, LocalName, Namespace};
    use std::cell::RefCell;
    use std::rc::Rc;

    type Child = Box<dyn crate::AnyView<usize, (), GenetCtx, GenetElement>>;

    fn page(count: &usize) -> Child {
        let count = *count;
        let part = move |ids: &IdScope| el("p", format!("{count}")).attr("id", ids.id("text"));
        let parts: Vec<Child> = (0..count.max(1))
            .map(|_| Box::new(with_ids(part)) as _)
            .collect();
        Box::new(el("div", parts))
    }

    fn ids(dom: &ScriptedDom, node: NodeId) -> Vec<String> {
        let id = dom.attribute(node, &Namespace::from(""), &LocalName::from("id"));
        id.map(str::to_owned)
            .into_iter()
            .chain(dom.dom_children(node).flat_map(|child| ids(dom, child)))
            .collect()
    }

    #[test]
    fn ids_last_and_no_two_views_in_a_document_share_one() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut one = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), page as fn(&usize) -> _, 2);
        let two = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), page as fn(&usize) -> _, 1);
        let before = ids(&dom.borrow(), one.root());
        assert_eq!(before, ["cambium-0-1-text", "cambium-0-2-text"]);
        let beside = ids(&dom.borrow(), two.root());
        assert!(
            beside.len() == 1 && !before.contains(&beside[0]),
            "{beside:?}"
        );

        one.update(|count| *count = 3);
        let after = ids(&dom.borrow(), one.root());
        assert_eq!(after[..2], before[..]);
        assert_eq!(after[2], "cambium-0-3-text");
    }
}
