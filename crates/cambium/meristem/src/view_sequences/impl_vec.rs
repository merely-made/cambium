use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::reactive_trace::{self, CoreTraceKind};
use crate::{
    AppendVec, Count, ElementSplice, MessageCtx, MessageResult, ViewElement, ViewId,
    ViewPathTracker, ViewSequence,
};

#[doc(hidden)]
#[expect(
    unnameable_types,
    reason = "Implementation detail, public because of trait visibility rules"
)]
#[derive(Debug)]
pub struct VecViewState<InnerState> {
    inner_states: Vec<(usize, InnerState)>,

    generations: Vec<u32>,
}

fn create_generational_view_id(index: usize, generation: u32) -> ViewId {
    let id_low: u32 = index
        .try_into()
        .expect("Views in a vector backed sequence must be indexable by u32");
    let id_low: u64 = id_low.into();
    let id_high: u64 = u64::from(generation) << 32;
    ViewId::new(id_high | id_low)
}

fn view_id_to_index_generation(view_id: ViewId) -> (usize, u32) {
    #![expect(
        clippy::cast_possible_truncation,
        reason = "Explicitly splits u64 into two u32s"
    )]
    let view_id = view_id.routing_id();
    let id_low_ix = view_id as u32;
    let id_high_gen = (view_id >> 32) as u32;
    (id_low_ix as usize, id_high_gen)
}

impl<State, Action, Context, Element, Seq> ViewSequence<State, Action, Context, Element>
    for Vec<Seq>
where
    State: 'static,
    Seq: ViewSequence<State, Action, Context, Element>,
    Context: ViewPathTracker,
    Element: ViewElement,
{
    #[doc(hidden)]
    type SeqState = VecViewState<Seq::SeqState>;

    #[doc(hidden)]
    const ELEMENTS_COUNT: Count = Seq::ELEMENTS_COUNT.multiple();

    #[doc(hidden)]
    fn seq_build(
        &self,
        ctx: &mut Context,
        elements: &mut AppendVec<Element>,
        app_state: &mut State,
    ) -> Self::SeqState {
        let start_idx = elements.index();
        let generations = alloc::vec![0; self.len()];
        let inner_states = self
            .iter()
            .enumerate()
            .zip(&generations)
            .map(|((index, seq), generation)| {
                reactive_trace::emit(
                    CoreTraceKind::SequenceChildAdded,
                    Some(u64::from(*generation)),
                    None,
                );
                let id = create_generational_view_id(index, *generation);
                let this_skip = elements.index() - start_idx;
                let inner_state = ctx.with_id(id, |ctx| seq.seq_build(ctx, elements, app_state));
                (this_skip, inner_state)
            })
            .collect();
        VecViewState {
            generations,
            inner_states,
        }
    }

    #[doc(hidden)]
    fn seq_rebuild(
        &self,
        prev: &Self,
        seq_state: &mut Self::SeqState,
        ctx: &mut Context,
        elements: &mut impl ElementSplice<Element>,
        app_state: &mut State,
    ) {
        let start_idx = elements.index();
        for (i, (((child, child_prev), (child_skip, child_state)), child_generation)) in self
            .iter()
            .zip(prev)
            .zip(&mut seq_state.inner_states)
            .zip(&seq_state.generations)
            .enumerate()
        {
            *child_skip = elements.index() - start_idx;
            let id = create_generational_view_id(i, *child_generation);
            ctx.with_id(id, |ctx| {
                child.seq_rebuild(child_prev, child_state, ctx, elements, app_state);
            });
        }
        let n = self.len();
        let prev_n = prev.len();
        if n < prev_n {
            let to_teardown = prev[n..].iter();
            let generations = seq_state.generations[n..].iter_mut();
            let states = seq_state.inner_states.drain(n..);
            for (index, ((old_seq, generation), (_, mut inner_state))) in
                to_teardown.zip(generations).zip(states).enumerate()
            {
                reactive_trace::emit(
                    CoreTraceKind::SequenceChildRemoved,
                    Some(u64::from(*generation)),
                    None,
                );
                let id = create_generational_view_id(index + n, *generation);
                ctx.with_id(id, |ctx| {
                    old_seq.seq_teardown(&mut inner_state, ctx, elements);
                });
                *generation = generation.checked_add(1).unwrap_or_else(|| {
                    static SHOULD_WARN: AtomicBool = AtomicBool::new(true);
                    if SHOULD_WARN.swap(false, Ordering::Relaxed) {
                        tracing::warn!(
                            inner_type = core::any::type_name::<Seq>(),
                            issue_url = "https://github.com/linebender/xilem/issues",
                            "Got overflowing generation in ViewSequence from `Vec<inner_type>`.\
                            This can possibly cause incorrect routing of async messages in extreme cases.\
                            Please open an issue if you see this. There are known solutions"
                        );
                    }

                    0
                });
            }
        } else if n > prev_n {
            seq_state.generations.resize(n, 0);
            let outer_idx = elements.index();
            elements.with_scratch(|elements| {
                seq_state.inner_states.extend(
                    self[prev_n..]
                        .iter()
                        .zip(&seq_state.generations[prev_n..])
                        .enumerate()
                        .map(|(index, (seq, generation))| {
                            reactive_trace::emit(
                                CoreTraceKind::SequenceChildAdded,
                                Some(u64::from(*generation)),
                                None,
                            );
                            let id = create_generational_view_id(index + prev_n, *generation);
                            let this_skip = elements.index() + outer_idx - start_idx;
                            let inner_state =
                                ctx.with_id(id, |ctx| seq.seq_build(ctx, elements, app_state));
                            (this_skip, inner_state)
                        }),
                );
            });
        }
    }

    #[doc(hidden)]
    fn seq_teardown(
        &self,
        seq_state: &mut Self::SeqState,
        ctx: &mut Context,
        elements: &mut impl ElementSplice<Element>,
    ) {
        for (index, ((seq, (_, state)), generation)) in self
            .iter()
            .zip(&mut seq_state.inner_states)
            .zip(&seq_state.generations)
            .enumerate()
        {
            let id = create_generational_view_id(index, *generation);
            ctx.with_id(id, |ctx| seq.seq_teardown(state, ctx, elements));
        }
    }

    #[doc(hidden)]
    fn seq_message(
        &self,
        seq_state: &mut Self::SeqState,
        message: &mut MessageCtx,
        elements: &mut impl ElementSplice<Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let start = message
            .take_first()
            .expect("Id path has elements for Vec<ViewSequence>");
        let (index, generation) = view_id_to_index_generation(start);
        let stored_generation = &seq_state.generations[index];
        if *stored_generation != generation {
            reactive_trace::emit(
                CoreTraceKind::SequenceMessageRefused,
                Some(u64::from(*stored_generation)),
                Some(message.current_path().len()),
            );
            return MessageResult::Stale;
        }
        reactive_trace::emit(
            CoreTraceKind::SequenceMessageMatched,
            Some(u64::from(generation)),
            Some(message.current_path().len()),
        );
        let (child_skip, inner_state) = &mut seq_state.inner_states[index];

        elements.skip(*child_skip);
        self[index].seq_message(inner_state, message, elements, app_state)
    }
}
