//! Ids that tie the parts of a control together, as `aria-labelledby` and its kin need.
//!
//! Views are values, and content that a caller hands over knows nothing of what it goes into. So a
//! view names its parts, and the ids come when its elements are made.
use std::borrow::Cow;
use std::rc::Rc;

use meristem::{MessageCtx, MessageResult, Mut, View, ViewMarker};

use crate::events::NativeOwner;
use crate::{ElementView, GenetCtx, GenetElement};

/// What every id begins with that was made here.
pub const MADE_ID_PREFIX: &str = "cambium-";

/// What an attribute says: a text, or the ids of parts of the view around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttrValue(Value);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    Text(String),
    Parts(Vec<Cow<'static, str>>),
    LeafKey(Cow<'static, str>),
}

impl<T: Into<String>> From<T> for AttrValue {
    fn from(text: T) -> Self {
        Self(Value::Text(text.into()))
    }
}

/// Names a part when it is given as `id`, and refers to it when it is given as `aria-controls` or
/// the like. The part belongs to the nearest [`with_ids`] around.
pub fn part(name: impl Into<Cow<'static, str>>) -> AttrValue {
    parts([name])
}

/// Refers to several parts. The attribute is left out if there are none.
pub fn parts<N: Into<Cow<'static, str>>>(names: impl IntoIterator<Item = N>) -> AttrValue {
    AttrValue(Value::Parts(names.into_iter().map(Into::into).collect()))
}

/// The registry key of a leaf that a view draws for itself, made from the id its part would have.
/// Such keys have their top bit set, which keeps them clear of the small ones an app counts out.
pub(crate) fn leaf_key(name: impl Into<Cow<'static, str>>) -> AttrValue {
    AttrValue(Value::LeafKey(name.into()))
}

fn hashed(id: &str) -> u64 {
    let hash = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    hash | 1 << 63
}

impl AttrValue {
    pub(crate) fn text(&self) -> Option<&str> {
        match &self.0 {
            Value::Text(text) => Some(text),
            Value::Parts(_) | Value::LeafKey(_) => None,
        }
    }

    pub(crate) fn text_mut(&mut self) -> Option<&mut String> {
        match &mut self.0 {
            Value::Text(text) => Some(text),
            Value::Parts(_) | Value::LeafKey(_) => None,
        }
    }

    pub(crate) fn has_ids(&self) -> bool {
        !matches!(self.0, Value::Text(_))
    }

    pub(crate) fn resolve(&self, ctx: &GenetCtx) -> Option<Cow<'_, str>> {
        match &self.0 {
            Value::Text(text) => Some(text.into()),
            Value::Parts(names) if names.is_empty() => None,
            Value::Parts(names) => {
                let ids: Vec<_> = names.iter().map(|name| ctx.id_of(name)).collect();
                Some(ids.join(" ").into())
            },
            Value::LeafKey(name) => Some(hashed(&ctx.id_of(name)).to_string().into()),
        }
    }
}

pub struct WithIds<V> {
    child: V,
}

pub struct WithIdsState<S> {
    base: Rc<str>,
    owner: NativeOwner,
    child_state: S,
}

/// Keeps the parts named inside apart from those of every other view in the document. Their ids
/// stay as they are while the view lives.
pub fn with_ids<V>(child: V) -> WithIds<V> {
    WithIds { child }
}

impl<V> ViewMarker for WithIds<V> {}

impl<V, State, Action> View<State, Action, GenetCtx> for WithIds<V>
where
    State: 'static,
    Action: 'static,
    V: View<State, Action, GenetCtx, Element = GenetElement>,
{
    type ViewState = WithIdsState<V::ViewState>;
    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let base = ctx.new_id_base();
        let (element, child_state) =
            ctx.with_id_base(&base, |ctx| self.child.build(ctx, app_state));
        let state = WithIdsState {
            base,
            owner: ctx.native_owner(),
            child_state,
        };
        (element, state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        // A view that moved to another window could meet its own ids there.
        let owner = ctx.native_owner();
        if !state.owner.is(&owner) {
            state.base = ctx.new_id_base();
            state.owner = owner;
        }
        ctx.with_id_base(&state.base, |ctx| {
            self.child
                .rebuild(&prev.child, &mut state.child_state, ctx, element, app_state);
        });
    }

    fn teardown(
        &self,
        state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.child.teardown(&mut state.child_state, ctx, element);
    }

    fn message(
        &self,
        state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.child
            .message(&mut state.child_state, message, element, app_state)
    }
}

impl<V, State, Action> ElementView<State, Action> for WithIds<V>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DomHandle, GenetAppRunner, el};
    use genet_scripted_dom::{NodeId, ScriptedDom};
    use layout_dom_api::{LayoutDom, LocalName, Namespace};
    use std::cell::RefCell;

    type Child = Box<dyn crate::AnyView<usize, (), GenetCtx, GenetElement>>;

    fn all(dom: &ScriptedDom, node: NodeId, name: &str) -> Vec<String> {
        let value = dom.attribute(node, &Namespace::from(""), &LocalName::from(name));
        value
            .map(str::to_owned)
            .into_iter()
            .chain(
                dom.dom_children(node)
                    .flat_map(|child| all(dom, child, name)),
            )
            .collect()
    }

    fn page(count: &usize) -> Child {
        let text = format!("{count}");
        let parts: Vec<Child> = (0..(*count).max(1))
            .map(|_| Box::new(with_ids(el("p", text.clone()).attr("id", part("text")))) as _)
            .collect();
        Box::new(el("div", parts))
    }

    #[test]
    fn ids_last_and_no_two_views_in_a_document_share_one() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut one = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), page as fn(&usize) -> _, 2);
        let two = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), page as fn(&usize) -> _, 1);
        let before = all(&dom.borrow(), one.root(), "id");
        assert_eq!(before, ["cambium-0-1-text", "cambium-0-2-text"]);
        let beside = all(&dom.borrow(), two.root(), "id");
        assert!(
            beside.len() == 1 && !before.contains(&beside[0]),
            "{beside:?}"
        );

        one.update(|count| *count = 3);
        let after = all(&dom.borrow(), one.root(), "id");
        assert_eq!(after[..2], before[..]);
        assert_eq!(after[2], "cambium-0-3-text");
    }

    #[test]
    fn a_part_is_looked_for_in_the_nearest_view_that_names_its_parts() {
        let view = |notes: &usize| {
            let content = with_ids(el(
                "div",
                el("p", "Inside").attr("aria-labelledby", part("name")),
            ));
            let notes = ["hint", "error"].into_iter().take(*notes);
            let field = el("div", content)
                .attr("aria-labelledby", part("name"))
                .attr("aria-describedby", parts(notes));
            el(
                "div",
                (
                    with_ids(field),
                    el("p", "Outside").attr("aria-labelledby", part("name")),
                ),
            )
        };
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), view, 0);
        let names = ["cambium-0-1-name", "cambium-0-2-name", "cambium-0-0-name"];
        assert_eq!(all(&dom.borrow(), runner.root(), "aria-labelledby"), names);
        for (notes, expected) in [
            (0, vec![]),
            (2, vec!["cambium-0-1-hint cambium-0-1-error"]),
            (1, vec!["cambium-0-1-hint"]),
            (0, vec![]),
        ] {
            runner.update(|state| *state = notes);
            assert_eq!(
                all(&dom.borrow(), runner.root(), "aria-describedby"),
                expected
            );
        }
    }

    #[test]
    fn a_view_that_comes_to_another_document_takes_new_ids() {
        let view = with_ids(el::<_, (), ()>("p", "Text").attr("id", part("text")));
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut ctx = GenetCtx::new(dom.clone());
        let (mut element, mut state) = view.build(&mut ctx, &mut ());
        ctx.new_id_base();
        let id = |element: &GenetElement| all(&dom.borrow(), element.node, "id");
        assert_eq!(id(&element), ["cambium-0-1-text"]);

        let mut other = GenetCtx::new(dom.clone());
        other.new_id_base();
        other.new_id_base();
        let seed = other.id_of("text").replace("-0-text", "-3-text");
        other.with_route_refresh(|ctx| {
            let element = crate::GenetElementMut {
                node: &mut element.node,
                dom: dom.clone(),
                parent: None,
            };
            view.rebuild(&view, &mut state, ctx, element, &mut ());
        });
        assert_eq!(id(&element), [seed]);
    }
}
