//! A setting with a few choices, of which one counts as soon as it is picked.

use meristem::{MessageResult, View, map_message_result};
use surface_api::settings::{SettingControl, SettingSpec, SettingValue};

use crate::component::{ComponentView, component};
use crate::{GenetCtx, GenetElement, OptionalAction, RadioGroup, el, radio_group};

/// The options of `spec` as radio buttons under `label`. `setting_row` has the same with a button
/// that applies them.
pub fn choice_row<State, A, Output, L, F>(
    spec: &SettingSpec,
    label: L,
    on_choice: F,
) -> impl View<State, A, GenetCtx, Element = GenetElement> + use<State, A, Output, L, F>
where
    State: 'static,
    A: 'static,
    Output: OptionalAction<A> + 'static,
    L: Into<String>,
    F: Fn(&mut State, SettingValue) -> Output + 'static,
{
    component(
        (spec.clone(), label.into()),
        |props: &(SettingSpec, String)| {
            RadioGroup::new(chosen(&props.0)).with_label(props.1.clone())
        },
        // What the app holds is what is shown, also when it didn't take a choice.
        |_, next: &(SettingSpec, String), group: &mut RadioGroup| {
            group.selected = chosen(&next.0);
            group.label.clone_from(&next.1);
        },
        body,
        on_choice,
    )
}

fn values(spec: &SettingSpec) -> impl Iterator<Item = (&str, &str)> {
    let options = match &spec.control {
        SettingControl::Choice { options } => options.as_slice(),
        _ => &[],
    };
    options
        .iter()
        .map(|option| (option.value.as_str(), option.label.as_str()))
}

/// Past the last option where the setting has another value.
fn chosen(spec: &SettingSpec) -> usize {
    let is_set = |value: &str| matches!(&spec.value, SettingValue::Text(set) if set == value);
    values(spec).take_while(|(value, _)| !is_set(value)).count()
}

fn body(
    (spec, label): &(SettingSpec, String),
    group: &RadioGroup,
) -> ComponentView<RadioGroup, SettingValue> {
    let (values, labels): (Vec<_>, Vec<_>) = values(spec)
        .map(|(value, label)| (SettingValue::Text(value.into()), label))
        .unzip();
    let heading = el::<_, RadioGroup, ()>("div", label.clone()).attr("class", "setting-label");
    let row = el::<_, RadioGroup, ()>("div", (heading, radio_group(group, &labels)))
        .attr("class", "setting-row")
        .attr("data-setting", spec.id.clone());
    let before = group.selected;
    let told = move |group: &mut RadioGroup, result| match result {
        MessageResult::RequestRebuild => MessageResult::RequestRebuild,
        MessageResult::Stale => MessageResult::Stale,
        MessageResult::Action(()) | MessageResult::Nop => values
            .get(group.selected)
            .filter(|_| group.selected != before)
            .map_or(MessageResult::Nop, |value| {
                MessageResult::Action(value.clone())
            }),
    };
    Box::new(map_message_result(row, told))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NamedKey;
    use crate::preferences::{
        Contrast, Preference, PreferenceChoices, Preferences, preference_rows,
    };
    use crate::test_page::{Page, PageView};

    #[derive(Default)]
    struct App {
        choices: PreferenceChoices,
        is_read_only: bool,
        asked: usize,
    }

    fn rows(app: &App) -> PageView<App> {
        let shown = [Preference::Contrast, Preference::TextScale];
        Box::new(preference_rows(
            app.choices,
            Preferences::default(),
            &shown,
            |app: &mut App, now| {
                app.asked += 1;
                if !app.is_read_only {
                    app.choices = now;
                }
            },
        ))
    }

    fn checked(page: &Page<App>, group: &str) -> Vec<String> {
        let mut options = page.within(page.find("radiogroup", group));
        options.retain(|&node| page.attr(node, "aria-checked").as_deref() == Some("true"));
        options.iter().map(|&node| page.name(node)).collect()
    }

    #[test]
    fn a_choice_counts_at_once() {
        let mut page = Page::new(App::default(), rows);
        assert_eq!(checked(&page, "Contrast"), ["As in the system (normal)"]);
        page.click(page.find("radio", "More"));
        assert_eq!(page.state().choices.contrast, Some(Contrast::More));
        assert_eq!(checked(&page, "Contrast"), ["More"]);

        page.click(page.find("radio", "150%"));
        let choices = page.state().choices;
        assert_eq!(
            (choices.contrast, choices.text_scale),
            (Some(Contrast::More), Some(1.5)),
            "one row leaves the other as it is"
        );

        page.focus(page.find("radio", "150%"));
        page.press(NamedKey::ArrowDown);
        assert_eq!(page.state().choices.text_scale, Some(2.0));
        assert_eq!(page.state().asked, 3);

        page.click(page.find("radio", "200%"));
        assert_eq!(page.state().asked, 3, "it was chosen already");
    }

    #[test]
    fn a_choice_that_the_app_does_not_take_is_not_shown() {
        let app = App {
            is_read_only: true,
            ..App::default()
        };
        let mut page = Page::new(app, rows);
        for times in 1..3 {
            page.click(page.find("radio", "More"));
            assert_eq!(page.state().asked, times);
            assert_eq!(checked(&page, "Contrast"), ["As in the system (normal)"]);
        }
    }

    #[test]
    fn a_value_that_is_no_option_has_none_picked() {
        let mut spec =
            PreferenceChoices::default().setting(Preference::Motion, Preferences::default());
        spec.value = SettingValue::Text("slow".into());
        assert_eq!(chosen(&spec), 3);
        spec.value = SettingValue::Boolean(true);
        assert_eq!(chosen(&spec), 3);
    }
}
