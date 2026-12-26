use meristem::{MessageResult, View, lens, map_message_result};
use surface_api::settings::{SettingControl, SettingOption, SettingSpec, SettingValue};

use crate::component::{ComponentView, component};
use crate::setting_row_number::{number_range, number_slider};
use crate::setting_row_typed::{UNSET_HINT, is_typed, read_typed, typed_text};
use crate::{
    Action, FieldSpec, GenetCtx, GenetElement, OptionalAction, PointerClick, RadioGroup, TextInput,
    button, el, radio_group, text_field_typed, text_field_with, toggle,
};

impl Action for SettingValue {}

#[derive(Clone, Debug, PartialEq)]
struct RowProps {
    spec: SettingSpec,
    label: String,
}

enum SettingDraft {
    Text(TextInput),
    Number(f64),
    Toggle(bool),
    Choice(RadioGroup),
    Typed(TextInput),
    Unsupported,
}

fn draft_for(spec: &SettingSpec) -> SettingDraft {
    match (&spec.control, &spec.value) {
        (SettingControl::Text, SettingValue::Text(value)) => {
            SettingDraft::Text(TextInput::new(value.clone()))
        },
        (SettingControl::Number { .. }, SettingValue::Number(value)) => {
            SettingDraft::Number(*value)
        },
        (SettingControl::Toggle, SettingValue::Boolean(checked)) => SettingDraft::Toggle(*checked),
        (SettingControl::Choice { options }, SettingValue::Text(value)) => {
            let selected = options
                .iter()
                .position(|option| option.value == *value)
                .unwrap_or(0);
            SettingDraft::Choice(RadioGroup::new(selected).with_label(spec.label.clone()))
        },
        (control, value) if is_typed(control, value) => {
            SettingDraft::Typed(TextInput::new(typed_text(value)))
        },
        _ => SettingDraft::Unsupported,
    }
}

fn silence(_: &mut SettingDraft, result: MessageResult<()>) -> MessageResult<SettingValue> {
    match result {
        MessageResult::Action(()) | MessageResult::Nop => MessageResult::Nop,
        MessageResult::RequestRebuild => MessageResult::RequestRebuild,
        MessageResult::Stale => MessageResult::Stale,
    }
}

fn apply_button<R>(
    setting_id: &str,
    read: R,
) -> impl View<SettingDraft, SettingValue, GenetCtx, Element = GenetElement> + use<R>
where
    R: Fn(&SettingDraft) -> SettingValue + 'static,
{
    button("Apply", move |draft: &mut SettingDraft, _: PointerClick| {
        read(draft)
    })
    .attr("class", "setting-apply")
    .attr("data-setting", setting_id.to_owned())
}

fn editor_row(
    props: &RowProps,
    control: impl View<SettingDraft, (), GenetCtx, Element = GenetElement> + 'static,
    read: impl Fn(&SettingDraft) -> SettingValue + 'static,
) -> ComponentView<SettingDraft, SettingValue> {
    let label =
        el::<_, SettingDraft, ()>("div", props.label.clone()).attr("class", "setting-label");
    let silenced = map_message_result(
        el::<_, SettingDraft, ()>("div", (label, control)).attr("class", "setting-editor"),
        silence,
    );
    Box::new(
        el::<_, SettingDraft, SettingValue>("div", (silenced, apply_button(&props.spec.id, read)))
            .attr("class", "setting-row")
            .attr("data-setting", props.spec.id.clone()),
    )
}

fn row_body(props: &RowProps, draft: &SettingDraft) -> ComponentView<SettingDraft, SettingValue> {
    match draft {
        SettingDraft::Text(_) => {
            let aria_label = props.label.clone();
            editor_row(
                props,
                lens(
                    move |input: &mut TextInput| {
                        text_field_typed(input).attr("aria-label", aria_label.clone())
                    },
                    |draft: &mut SettingDraft| {
                        let SettingDraft::Text(input) = draft else {
                            unreachable!("text draft routes to a text editor");
                        };
                        input
                    },
                ),
                |draft| {
                    let SettingDraft::Text(input) = draft else {
                        unreachable!("text draft routes to a text apply");
                    };
                    SettingValue::Text(input.text().to_owned())
                },
            )
        },
        SettingDraft::Number(_) => {
            let range = number_range(&props.spec.control, false);
            let label = props.label.clone();
            editor_row(
                props,
                lens(
                    move |value: &mut f64| number_slider(range, *value, label.clone()),
                    |draft: &mut SettingDraft| {
                        let SettingDraft::Number(value) = draft else {
                            unreachable!("number draft routes to a slider");
                        };
                        value
                    },
                ),
                |draft| {
                    let SettingDraft::Number(value) = draft else {
                        unreachable!("number draft routes to a number apply");
                    };
                    SettingValue::Number(*value)
                },
            )
        },
        SettingDraft::Toggle(_) => {
            let label = props.label.clone();
            editor_row(
                props,
                lens(
                    move |checked: &mut bool| toggle(label.clone(), *checked),
                    |draft: &mut SettingDraft| {
                        let SettingDraft::Toggle(checked) = draft else {
                            unreachable!("toggle draft routes to a toggle");
                        };
                        checked
                    },
                ),
                |draft| {
                    let SettingDraft::Toggle(checked) = draft else {
                        unreachable!("toggle draft routes to a toggle apply");
                    };
                    SettingValue::Boolean(*checked)
                },
            )
        },
        SettingDraft::Choice(_) => {
            let options: Vec<SettingOption> = match &props.spec.control {
                SettingControl::Choice { options } => options.clone(),
                _ => Vec::new(),
            };
            let display_options = options.clone();
            editor_row(
                props,
                lens(
                    move |choice: &mut RadioGroup| {
                        let labels: Vec<String> = display_options
                            .iter()
                            .map(|option| option.label.clone())
                            .collect();
                        radio_group(choice, &labels)
                    },
                    |draft: &mut SettingDraft| {
                        let SettingDraft::Choice(choice) = draft else {
                            unreachable!("choice draft routes to a radio group");
                        };
                        choice
                    },
                ),
                move |draft| {
                    let SettingDraft::Choice(choice) = draft else {
                        unreachable!("choice draft routes to a choice apply");
                    };
                    let value = options
                        .get(choice.selected)
                        .or_else(|| options.first())
                        .map(|option| option.value.clone())
                        .unwrap_or_default();
                    SettingValue::Text(value)
                },
            )
        },
        SettingDraft::Typed(_) => {
            let field = FieldSpec::new(props.label.clone()).with_placeholder(UNSET_HINT);
            let shown = props.spec.control.clone();
            let applied = props.spec.control.clone();
            let kept = props.spec.value.clone();
            editor_row(
                props,
                lens(
                    move |input: &mut TextInput| {
                        let invalid = read_typed(&shown, input.text()).is_none();
                        text_field_with(input, &field)
                            .attr("aria-invalid", if invalid { "true" } else { "false" })
                    },
                    |draft: &mut SettingDraft| {
                        let SettingDraft::Typed(input) = draft else {
                            unreachable!("typed draft routes to a text editor");
                        };
                        input
                    },
                ),
                move |draft| {
                    let SettingDraft::Typed(input) = draft else {
                        unreachable!("typed draft routes to a typed apply");
                    };
                    read_typed(&applied, input.text()).unwrap_or_else(|| kept.clone())
                },
            )
        },
        SettingDraft::Unsupported => Box::new(
            el::<_, SettingDraft, SettingValue>("div", "Unsupported control/value pair")
                .attr("class", "setting-row setting-unsupported")
                .attr("data-setting", props.spec.id.clone()),
        ),
    }
}

pub fn setting_row<State, A, Output, L, F>(
    spec: &SettingSpec,
    label: L,
    on_apply: F,
) -> impl View<State, A, GenetCtx, Element = GenetElement> + use<State, A, Output, L, F>
where
    State: 'static,
    A: 'static,
    Output: OptionalAction<A> + 'static,
    L: Into<String>,
    F: Fn(&mut State, SettingValue) -> Output + 'static,
{
    component(
        RowProps {
            spec: spec.clone(),
            label: label.into(),
        },
        |props: &RowProps| draft_for(&props.spec),
        |prev: &RowProps, next: &RowProps, draft: &mut SettingDraft| {
            if prev.spec.id != next.spec.id
                || prev.spec.value != next.spec.value
                || prev.spec.control != next.spec.control
            {
                *draft = draft_for(&next.spec);
            }
        },
        row_body,
        on_apply,
    )
    .memo()
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::LayoutDom;
    use surface_api::settings::{
        SettingMovement, SettingMutability, SettingScope, SettingSecurity,
    };

    use super::*;
    use crate::GenetAppRunner;

    struct State {
        spec: SettingSpec,
        writes: Vec<(String, SettingValue)>,
    }

    fn state() -> State {
        State {
            spec: SettingSpec {
                id: "first".into(),
                label: "First".into(),
                scope: SettingScope::Application,
                movement: SettingMovement::LocalOnly,
                mutability: SettingMutability::Live,
                security: SettingSecurity::Ordinary,
                control: SettingControl::Toggle,
                value: SettingValue::Boolean(false),
            },
            writes: Vec::new(),
        }
    }

    fn row(state: &State) -> impl View<State, (), GenetCtx, Element = GenetElement> + use<> {
        let id = state.spec.id.clone();
        setting_row(
            &state.spec,
            state.spec.label.clone(),
            move |state: &mut State, value| {
                state.writes.push((id.clone(), value));
            },
        )
    }

    #[test]
    fn same_setting_keeps_draft_when_presentation_changes() {
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::new(dom.clone(), row, state());
        let toggle = dom.borrow().all_with_class(runner.root(), "toggle")[0];
        let _: Vec<()> = runner.dispatch_click(toggle, PointerClick::at((0.0, 0.0)));
        runner.update(|state| state.spec.label = "Renamed".into());

        let apply = dom.borrow().all_with_class(runner.root(), "setting-apply")[0];
        let _: Vec<()> = runner.dispatch_click(apply, PointerClick::at((0.0, 0.0)));
        assert_eq!(
            runner.state().writes,
            [("first".into(), SettingValue::Boolean(true))]
        );
    }

    #[test]
    fn replacement_setting_with_equal_control_and_value_drops_previous_draft() {
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::new(dom.clone(), row, state());
        let toggle = dom.borrow().all_with_class(runner.root(), "toggle")[0];
        let _: Vec<()> = runner.dispatch_click(toggle, PointerClick::at((0.0, 0.0)));
        runner.update(|state| state.spec.id = "replacement".into());

        let apply = dom.borrow().all_with_class(runner.root(), "setting-apply")[0];
        let _: Vec<()> = runner.dispatch_click(apply, PointerClick::at((0.0, 0.0)));
        assert_eq!(
            runner.state().writes,
            [("replacement".into(), SettingValue::Boolean(false))]
        );
    }
}
