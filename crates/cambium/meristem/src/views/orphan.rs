use crate::{MessageCtx, MessageResult, Mut, View, ViewElement, ViewMarker, ViewPathTracker};

pub trait OrphanView<V, State: 'static, Action>: ViewPathTracker + Sized {
    type OrphanElement: ViewElement;
    type OrphanViewState;

    fn orphan_build(
        view: &V,
        ctx: &mut Self,
        app_state: &mut State,
    ) -> (Self::OrphanElement, Self::OrphanViewState);

    fn orphan_rebuild(
        new: &V,
        prev: &V,
        view_state: &mut Self::OrphanViewState,
        ctx: &mut Self,
        element: Mut<'_, Self::OrphanElement>,
        app_state: &mut State,
    );

    fn orphan_teardown(
        view: &V,
        view_state: &mut Self::OrphanViewState,
        ctx: &mut Self,
        element: Mut<'_, Self::OrphanElement>,
    );

    fn orphan_message(
        view: &V,
        view_state: &mut Self::OrphanViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::OrphanElement>,
        app_state: &mut State,
    ) -> MessageResult<Action>;
}

macro_rules! impl_orphan_view_for {
    ($ty: ty) => {
        impl ViewMarker for $ty {}

        impl<State, Action, Context> View<State, Action, Context> for $ty
        where
            State: 'static,
            Context: OrphanView<$ty, State, Action>,
        {
            type Element = Context::OrphanElement;

            type ViewState = Context::OrphanViewState;

            fn build(
                &self,
                ctx: &mut Context,
                app_state: &mut State,
            ) -> (Self::Element, Self::ViewState) {
                Context::orphan_build(self, ctx, app_state)
            }

            fn rebuild(
                &self,
                prev: &Self,
                view_state: &mut Self::ViewState,
                ctx: &mut Context,
                element: Mut<'_, Self::Element>,
                app_state: &mut State,
            ) {
                Context::orphan_rebuild(self, prev, view_state, ctx, element, app_state);
            }

            fn teardown(
                &self,
                view_state: &mut Self::ViewState,
                ctx: &mut Context,
                element: Mut<'_, Self::Element>,
            ) {
                Context::orphan_teardown(self, view_state, ctx, element);
            }

            fn message(
                &self,
                view_state: &mut Self::ViewState,
                message: &mut MessageCtx,
                element: Mut<'_, Self::Element>,
                app_state: &mut State,
            ) -> MessageResult<Action> {
                Context::orphan_message(self, view_state, message, element, app_state)
            }
        }
    };
}

impl_orphan_view_for!(&'static str);
impl_orphan_view_for!(alloc::string::String);
impl_orphan_view_for!(alloc::borrow::Cow<'static, str>);

impl_orphan_view_for!(f32);
impl_orphan_view_for!(f64);
impl_orphan_view_for!(i8);
impl_orphan_view_for!(u8);
impl_orphan_view_for!(i16);
impl_orphan_view_for!(u16);
impl_orphan_view_for!(i32);
impl_orphan_view_for!(u32);
impl_orphan_view_for!(i64);
impl_orphan_view_for!(u64);
impl_orphan_view_for!(u128);
impl_orphan_view_for!(isize);
impl_orphan_view_for!(usize);

#[cfg(feature = "kurbo")]
mod kurbo {
    use super::OrphanView;
    use crate::{MessageCtx, MessageResult, Mut, View, ViewMarker};
    impl_orphan_view_for!(kurbo::PathSeg);
    impl_orphan_view_for!(kurbo::Arc);
    impl_orphan_view_for!(kurbo::BezPath);
    impl_orphan_view_for!(kurbo::Circle);
    impl_orphan_view_for!(kurbo::CircleSegment);
    impl_orphan_view_for!(kurbo::CubicBez);
    impl_orphan_view_for!(kurbo::Ellipse);
    impl_orphan_view_for!(kurbo::Line);
    impl_orphan_view_for!(kurbo::QuadBez);
    impl_orphan_view_for!(kurbo::Rect);
    impl_orphan_view_for!(kurbo::RoundedRect);
}
