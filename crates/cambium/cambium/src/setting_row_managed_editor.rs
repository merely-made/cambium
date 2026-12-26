use meristem::{AnyView, MessageCtx, MessageResult, Mut, View, ViewMarker};
use surface_api::settings::{SettingControl, SettingValue};

use super::{ManagedControl, ManagedLocal, SettingRowEvent, control_value};
use crate::component::ComponentView;
use crate::setting_row_number::{number_range, number_slider};
use crate::setting_row_typed::UNSET_HINT;
use crate::{FieldSpec, GenetCtx, GenetElement, lens, radio_group, text_field_with, toggle};

type Child = Box<dyn AnyView<ManagedLocal, (), GenetCtx, GenetElement>>;

pub(super) fn editor(local: &ManagedLocal) -> ComponentView<ManagedLocal, SettingRowEvent> {
    let label = local.observed_spec.label.clone();
    let field = FieldSpec::new(label.clone());
    let child: Child = match &local.control {
        ManagedControl::Text(_) => Box::new(lens(
            move |input: &mut crate::TextInput| text_field_with(input, &field),
            |local: &mut ManagedLocal| match &mut local.control {
                ManagedControl::Text(input) => input,
                _ => unreachable!("text control retained its typed editor"),
            },
        )),
        ManagedControl::Number(_) => {
            let whole = matches!(local.baseline.value, SettingValue::Integer(_));
            let range = number_range(&local.baseline.control, whole);
            Box::new(lens(
                move |value: &mut f64| number_slider(range, *value, label.clone()),
                |local: &mut ManagedLocal| match &mut local.control {
                    ManagedControl::Number(value) => value,
                    _ => unreachable!("number control retained its typed editor"),
                },
            ))
        },
        ManagedControl::Toggle(_) => Box::new(lens(
            move |checked: &mut bool| toggle(label.clone(), *checked),
            |local: &mut ManagedLocal| match &mut local.control {
                ManagedControl::Toggle(checked) => checked,
                _ => unreachable!("toggle control retained its typed editor"),
            },
        )),
        ManagedControl::Choice(_) => {
            let labels: Vec<String> = match &local.observed_spec.control {
                SettingControl::Choice { options } => {
                    options.iter().map(|option| option.label.clone()).collect()
                },
                _ => Vec::new(),
            };
            Box::new(lens(
                move |choice: &mut crate::RadioGroup| radio_group(choice, &labels),
                |local: &mut ManagedLocal| match &mut local.control {
                    ManagedControl::Choice(choice) => choice,
                    _ => unreachable!("choice control retained its typed editor"),
                },
            ))
        },
        ManagedControl::Typed(_) => Box::new(lens(
            move |input: &mut crate::TextInput| {
                text_field_with(input, &field.clone().with_placeholder(UNSET_HINT))
            },
            |local: &mut ManagedLocal| match &mut local.control {
                ManagedControl::Typed(input) => input,
                _ => unreachable!("typed control retained its text editor"),
            },
        )),
        ManagedControl::Unsupported => Box::new(crate::el::<_, ManagedLocal, ()>(
            "div",
            "Unsupported control/value pair",
        )),
    };
    Box::new(ObserveEdits { child })
}

struct ObserveEdits {
    child: Child,
}

impl ViewMarker for ObserveEdits {}

impl View<ManagedLocal, SettingRowEvent, GenetCtx> for ObserveEdits {
    type Element = GenetElement;
    type ViewState = <Child as View<ManagedLocal, (), GenetCtx>>::ViewState;

    fn build(
        &self,
        ctx: &mut GenetCtx,
        state: &mut ManagedLocal,
    ) -> (GenetElement, Self::ViewState) {
        self.child.as_ref().dyn_build(ctx, state)
    }

    fn rebuild(
        &self,
        previous: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, GenetElement>,
        state: &mut ManagedLocal,
    ) {
        self.child
            .as_ref()
            .dyn_rebuild(view_state, ctx, previous.child.as_ref(), element, state);
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, GenetElement>,
    ) {
        let _ = self.child.as_ref().dyn_teardown(view_state, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, GenetElement>,
        state: &mut ManagedLocal,
    ) -> MessageResult<SettingRowEvent> {
        let before = control_value(&state.baseline, &state.control);
        let result = self
            .child
            .as_ref()
            .dyn_message(view_state, message, element, state);
        let after = control_value(&state.baseline, &state.control);
        if before != after {
            if let Some(edit_generation) = state.session.record_edit(after.clone()) {
                return MessageResult::Action(SettingRowEvent::Edited {
                    value: after,
                    edit_generation,
                });
            }
        }
        match result {
            MessageResult::Action(()) => MessageResult::Nop,
            MessageResult::RequestRebuild => MessageResult::RequestRebuild,
            MessageResult::Nop => MessageResult::Nop,
            MessageResult::Stale => MessageResult::Stale,
        }
    }
}

#[cfg(test)]
#[path = "setting_row_managed_editor_tests.rs"]
mod tests;
