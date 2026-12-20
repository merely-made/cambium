use crate::pod::{GenetElement, GenetElementMut};
use crate::{DomHandle, GenetCtx};
use layout_dom_api::LayoutDomMut;
use meristem::{MessageCtx, MessageResult, Mut, OrphanView};

pub fn text(s: impl Into<String>) -> String {
    s.into()
}

fn build_text(dom: &DomHandle, data: &str) -> GenetElement {
    let node = dom.borrow_mut().create_text(data);
    GenetElement::new(node, dom.clone())
}

fn rebuild_text(element: &GenetElementMut<'_>, prev: &str, next: &str) {
    if prev != next {
        element.dom.borrow_mut().set_text(*element.node, next);
    }
}

macro_rules! impl_string_view {
    ($ty:ty) => {
        impl<State: 'static, Action> OrphanView<$ty, State, Action> for GenetCtx {
            type OrphanElement = GenetElement;
            type OrphanViewState = ();

            fn orphan_build(
                view: &$ty,
                ctx: &mut GenetCtx,
                _: &mut State,
            ) -> (Self::OrphanElement, Self::OrphanViewState) {
                (build_text(&ctx.dom(), view), ())
            }

            fn orphan_rebuild(
                new: &$ty,
                prev: &$ty,
                (): &mut Self::OrphanViewState,
                _ctx: &mut GenetCtx,
                element: Mut<'_, Self::OrphanElement>,
                _: &mut State,
            ) {
                rebuild_text(&element, prev, new);
            }

            fn orphan_teardown(
                _view: &$ty,
                _view_state: &mut Self::OrphanViewState,
                _ctx: &mut GenetCtx,
                _element: Mut<'_, Self::OrphanElement>,
            ) {
            }

            fn orphan_message(
                _view: &$ty,
                _view_state: &mut Self::OrphanViewState,
                _message: &mut MessageCtx,
                _element: Mut<'_, Self::OrphanElement>,
                _app_state: &mut State,
            ) -> MessageResult<Action> {
                MessageResult::Stale
            }
        }
    };
}

impl_string_view!(&'static str);
impl_string_view!(String);
impl_string_view!(std::borrow::Cow<'static, str>);

macro_rules! impl_to_string_view {
    ($ty:ty) => {
        impl<State: 'static, Action> OrphanView<$ty, State, Action> for GenetCtx {
            type OrphanElement = GenetElement;
            type OrphanViewState = ();

            fn orphan_build(
                view: &$ty,
                ctx: &mut GenetCtx,
                _: &mut State,
            ) -> (Self::OrphanElement, Self::OrphanViewState) {
                (build_text(&ctx.dom(), &view.to_string()), ())
            }

            fn orphan_rebuild(
                new: &$ty,
                prev: &$ty,
                (): &mut Self::OrphanViewState,
                _ctx: &mut GenetCtx,
                element: Mut<'_, Self::OrphanElement>,
                _: &mut State,
            ) {
                if prev != new {
                    element
                        .dom
                        .borrow_mut()
                        .set_text(*element.node, &new.to_string());
                }
            }

            fn orphan_teardown(
                _view: &$ty,
                _view_state: &mut Self::OrphanViewState,
                _ctx: &mut GenetCtx,
                _element: Mut<'_, Self::OrphanElement>,
            ) {
            }

            fn orphan_message(
                _view: &$ty,
                _view_state: &mut Self::OrphanViewState,
                _message: &mut MessageCtx,
                _element: Mut<'_, Self::OrphanElement>,
                _app_state: &mut State,
            ) -> MessageResult<Action> {
                MessageResult::Stale
            }
        }
    };
}

impl_to_string_view!(f32);
impl_to_string_view!(f64);
impl_to_string_view!(i8);
impl_to_string_view!(u8);
impl_to_string_view!(i16);
impl_to_string_view!(u16);
impl_to_string_view!(i32);
impl_to_string_view!(u32);
impl_to_string_view!(i64);
impl_to_string_view!(u64);
impl_to_string_view!(u128);
impl_to_string_view!(isize);
impl_to_string_view!(usize);
