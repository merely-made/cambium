use crate::{
    AppendVec, ElementSplice, MessageCtx, MessageResult, SuperElement, View, ViewElement,
    ViewMarker, ViewPathTracker,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    Zero,
    One,
    Many,
    Unknown,
}

impl Count {
    pub const fn combine<const N: usize>(vals: [Self; N]) -> Self {
        #![expect(clippy::use_self, reason = "Easier to read in this case as `Count`.")]
        let mut idx = 0;
        let mut current_count = Count::Zero;
        while idx < N {
            idx += 1;
            match vals[idx] {
                Count::Zero => {},
                Count::One if matches!(current_count, Count::Zero) => {
                    current_count = Count::One;
                },
                Count::One if matches!(current_count, Count::One) => {
                    current_count = Count::Many;
                },
                Count::One => {},
                Count::Many => {
                    current_count = Count::Many;
                },
                Count::Unknown if !matches!(current_count, Count::Many) => {
                    current_count = Count::Unknown;
                },
                _ => panic!("How to report this properly"),
            }
        }
        current_count
    }

    pub const fn multiple(self) -> Self {
        Self::combine([self, self])
    }
}

pub trait ViewSequence<State, Action, Context, Element>: 'static
where
    Context: ViewPathTracker,
    Element: ViewElement,
{
    type SeqState;

    const ELEMENTS_COUNT: Count;

    #[must_use]
    fn seq_build(
        &self,
        ctx: &mut Context,
        elements: &mut AppendVec<Element>,
        app_state: &mut State,
    ) -> Self::SeqState;

    fn seq_rebuild(
        &self,
        prev: &Self,
        seq_state: &mut Self::SeqState,
        ctx: &mut Context,
        elements: &mut impl ElementSplice<Element>,
        app_state: &mut State,
    );

    fn seq_teardown(
        &self,
        seq_state: &mut Self::SeqState,
        ctx: &mut Context,
        elements: &mut impl ElementSplice<Element>,
    );

    fn seq_message(
        &self,
        seq_state: &mut Self::SeqState,
        message: &mut MessageCtx,
        elements: &mut impl ElementSplice<Element>,
        app_state: &mut State,
    ) -> MessageResult<Action>;
}

impl<State, Action, Context, V, Element> ViewSequence<State, Action, Context, Element> for V
where
    State: 'static,
    Context: ViewPathTracker,
    V: View<State, Action, Context> + ViewMarker,
    Element: SuperElement<V::Element, Context>,
    V::Element: ViewElement,
{
    type SeqState = V::ViewState;

    const ELEMENTS_COUNT: Count = Count::One;

    fn seq_build(
        &self,
        ctx: &mut Context,
        elements: &mut AppendVec<Element>,
        app_state: &mut State,
    ) -> Self::SeqState {
        let (element, view_state) = self.build(ctx, app_state);
        elements.push(Element::upcast(ctx, element));
        view_state
    }
    fn seq_rebuild(
        &self,
        prev: &Self,
        seq_state: &mut Self::SeqState,
        ctx: &mut Context,
        elements: &mut impl ElementSplice<Element>,
        app_state: &mut State,
    ) {
        elements.mutate(|this_element| {
            Element::with_downcast(this_element, |element| {
                self.rebuild(prev, seq_state, ctx, element, app_state);
            });
        });
    }
    fn seq_teardown(
        &self,
        seq_state: &mut Self::SeqState,
        ctx: &mut Context,
        elements: &mut impl ElementSplice<Element>,
    ) {
        elements.delete(|this_element| {
            Element::with_downcast(this_element, |element| {
                self.teardown(seq_state, ctx, element);
            });
        });
    }

    fn seq_message(
        &self,
        seq_state: &mut Self::SeqState,
        message: &mut MessageCtx,
        elements: &mut impl ElementSplice<Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        elements.mutate(|this_element| {
            Element::with_downcast_val(this_element, |element| {
                self.message(seq_state, message, element, app_state)
            })
            .1
        })
    }
}
