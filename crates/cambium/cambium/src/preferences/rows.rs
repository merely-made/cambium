//! The rows of a settings page with which a person sets a preference for one app alone.

use surface_api::settings::{
    SettingControl, SettingMovement, SettingMutability, SettingOption, SettingScope,
    SettingSecurity, SettingSpec, SettingValue, SettingsError,
};

use super::*;
use crate::{GenetCtx, GenetElement, OptionalAction, View, choice_row, el};

/// A row for each of these preferences, for a settings page of the app's own. `on_choice` gets all
/// that the person has chosen now, for the app to keep and to hand to its host.
pub fn preference_rows<State, A, Output, F>(
    choices: PreferenceChoices,
    system: Preferences,
    shown: &[Preference],
    on_choice: F,
) -> impl View<State, A, GenetCtx, Element = GenetElement> + use<State, A, Output, F>
where
    State: 'static,
    A: 'static,
    Output: OptionalAction<A> + 'static,
    F: Fn(&mut State, PreferenceChoices) -> Output + Clone + 'static,
{
    let row = |preference: &Preference| {
        let spec = choices.setting(*preference, system);
        let (id, on_choice) = (spec.id.clone(), on_choice.clone());
        choice_row(
            &spec,
            spec.label.clone(),
            move |state: &mut State, value| {
                let mut now = choices;
                now.apply(&id, &value).expect("a row offers what it takes");
                on_choice(state, now)
            },
        )
    };
    let rows: Vec<_> = shown.iter().map(row).collect();
    el("div", rows).attr("class", "preference-rows")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preference {
    Motion,
    Contrast,
    Scheme,
    TextScale,
}

/// The sizes of text that a row offers, up to the 200% that WCAG asks for.
pub const TEXT_SCALES: [f32; 6] = [0.85, 1.0, 1.15, 1.3, 1.5, 2.0];

const SYSTEM: &str = "system";

impl Preference {
    pub const ALL: [Self; 4] = [Self::Motion, Self::Contrast, Self::Scheme, Self::TextScale];

    pub fn setting_id(self) -> &'static str {
        match self {
            Self::Motion => "preferences.motion",
            Self::Contrast => "preferences.contrast",
            Self::Scheme => "preferences.scheme",
            Self::TextScale => "preferences.text-scale",
        }
    }

    pub fn of_setting(id: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|preference| preference.setting_id() == id)
    }

    fn label(self) -> &'static str {
        match self {
            Self::Motion => "Motion",
            Self::Contrast => "Contrast",
            Self::Scheme => "Light or dark",
            Self::TextScale => "Text size",
        }
    }

    /// The value and the words of each choice, without the system's.
    fn options(self, choices: &PreferenceChoices) -> Vec<(String, String)> {
        let words = |options: &[(&str, &str)]| {
            let own = |(value, label): &(&str, &str)| (value.to_string(), label.to_string());
            options.iter().map(own).collect()
        };
        match self {
            Self::Motion => words(&[("full", "Full"), ("reduced", "Reduced")]),
            // The system alone has the colours for forced ones.
            Self::Contrast => words(&[("normal", "Normal"), ("more", "More")]),
            Self::Scheme => words(&[("light", "Light"), ("dark", "Dark")]),
            Self::TextScale => {
                let mut scales = TEXT_SCALES.to_vec();
                let chosen = choices.text_scale.filter(is_a_scale);
                if let Some(chosen) = chosen.filter(|chosen| !scales.contains(chosen)) {
                    scales.push(chosen);
                    scales.sort_by(f32::total_cmp);
                }
                scales
                    .into_iter()
                    .map(|scale| (scale.to_string(), percent(scale)))
                    .collect()
            },
        }
    }

    /// The value of what `preferences` has.
    fn value_in(self, preferences: &PreferenceChoices) -> Option<String> {
        let word = match self {
            Self::Motion => match preferences.motion? {
                Motion::Full => "full",
                Motion::Reduced => "reduced",
            },
            Self::Contrast => match preferences.contrast? {
                Contrast::Normal => "normal",
                Contrast::More | Contrast::Forced => "more",
            },
            Self::Scheme => match preferences.scheme? {
                Scheme::Light => "light",
                Scheme::Dark => "dark",
            },
            Self::TextScale => {
                return preferences
                    .text_scale
                    .filter(is_a_scale)
                    .map(|scale| scale.to_string());
            },
        };
        Some(word.into())
    }

    /// The words for leaving it to the system, with what that is now.
    pub fn system_label(self, system: Preferences) -> String {
        let said = PreferenceChoices {
            motion: Some(system.motion),
            contrast: Some(system.contrast),
            scheme: system.scheme,
            text_scale: Some(system.text_scale),
        };
        let value = self.value_in(&said);
        let mut options = self.options(&said).into_iter();
        match options.find(|(option, _)| Some(option) == value.as_ref()) {
            Some((_, label)) => format!("As in the system ({})", label.to_lowercase()),
            None => "As in the system".into(),
        }
    }
}

fn percent(scale: f32) -> String {
    format!("{}%", (scale * 100.0).round())
}

impl PreferenceChoices {
    /// The row for one preference. Its first choice leaves it to the system and says what that is.
    pub fn setting(&self, preference: Preference, system: Preferences) -> SettingSpec {
        let options = [(SYSTEM.into(), preference.system_label(system))]
            .into_iter()
            .chain(preference.options(self))
            .map(|(value, label)| SettingOption { value, label })
            .collect();
        SettingSpec {
            id: preference.setting_id().into(),
            label: preference.label().into(),
            scope: SettingScope::Application,
            movement: SettingMovement::LocalOnly,
            mutability: SettingMutability::Live,
            security: SettingSecurity::Ordinary,
            control: SettingControl::Choice { options },
            value: SettingValue::Text(preference.value_in(self).unwrap_or(SYSTEM.into())),
        }
    }

    /// Takes what a person has chosen in the row with this id.
    pub fn apply(&mut self, setting_id: &str, value: &SettingValue) -> Result<(), SettingsError> {
        let preference = Preference::of_setting(setting_id)
            .ok_or_else(|| SettingsError::UnknownSetting(setting_id.into()))?;
        let word = match value {
            SettingValue::Text(word) => word.as_str(),
            _ => "",
        };
        let known = match (preference, word) {
            (_, SYSTEM) => {
                self.leave_to_the_system(preference);
                true
            },
            (Preference::Motion, _) => read(word, &mut self.motion),
            (Preference::Contrast, _) => read(word, &mut self.contrast),
            (Preference::Scheme, _) => read(word, &mut self.scheme),
            (Preference::TextScale, _) => {
                let scale = word.parse().ok().filter(is_a_scale);
                self.text_scale = scale.or(self.text_scale);
                scale.is_some()
            },
        };
        if known {
            return Ok(());
        }
        Err(SettingsError::InvalidValue {
            setting_id: setting_id.into(),
            message: format!("{value:?} is none of the choices"),
        })
    }

    pub fn leave_to_the_system(&mut self, preference: Preference) {
        match preference {
            Preference::Motion => self.motion = None,
            Preference::Contrast => self.contrast = None,
            Preference::Scheme => self.scheme = None,
            Preference::TextScale => self.text_scale = None,
        }
    }
}

fn read<'de, T: Deserialize<'de>>(word: &'de str, into: &mut Option<T>) -> bool {
    use serde::de::{IntoDeserializer, value};
    let read = T::deserialize(IntoDeserializer::<value::Error>::into_deserializer(word)).ok();
    let known = read.is_some();
    if known {
        *into = read;
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(spec: &SettingSpec) -> Vec<(&str, &str)> {
        let SettingControl::Choice { options } = &spec.control else {
            panic!("a preference is a choice: {spec:?}");
        };
        let words = options
            .iter()
            .map(|option| (option.value.as_str(), option.label.as_str()));
        words.collect()
    }

    fn text(word: &str) -> SettingValue {
        SettingValue::Text(word.into())
    }

    #[test]
    fn a_row_says_what_the_system_has() {
        let system = Preferences {
            motion: Motion::Reduced,
            contrast: Contrast::Forced,
            scheme: Some(Scheme::Dark),
            text_scale: 1.2,
        };
        let nothing = PreferenceChoices::default();
        let first = |preference, system| {
            let spec = nothing.setting(preference, system);
            assert_eq!(spec.value, text("system"));
            options(&spec)[0].1.to_owned()
        };
        assert_eq!(
            first(Preference::Motion, system),
            "As in the system (reduced)"
        );
        assert_eq!(
            first(Preference::Contrast, system),
            "As in the system (more)"
        );
        assert_eq!(first(Preference::Scheme, system), "As in the system (dark)");
        assert_eq!(
            first(Preference::TextScale, system),
            "As in the system (120%)"
        );
        let silent = Preferences::default();
        assert_eq!(first(Preference::Scheme, silent), "As in the system");
        assert_eq!(
            first(Preference::TextScale, silent),
            "As in the system (100%)"
        );
    }

    #[test]
    fn every_choice_in_a_row_can_be_made_and_taken_back() {
        for preference in Preference::ALL {
            let mut choices = PreferenceChoices::default();
            let row = choices.setting(preference, Preferences::default());
            for (value, _) in options(&row) {
                choices.apply(&row.id, &text(value)).unwrap();
                let now = choices.setting(preference, Preferences::default());
                assert_eq!(now.value, text(value));
                assert!(now.control.admits(&now.value));
            }
            choices.apply(&row.id, &text("system")).unwrap();
            assert_eq!(choices, PreferenceChoices::default());
        }
    }

    #[test]
    fn a_size_that_the_row_does_not_offer_is_kept() {
        let choices = PreferenceChoices {
            text_scale: Some(1.4),
            ..PreferenceChoices::default()
        };
        let row = choices.setting(Preference::TextScale, Preferences::default());
        assert_eq!(row.value, text("1.4"));
        let sizes: Vec<_> = options(&row).into_iter().map(|(_, label)| label).collect();
        let offered = ["85%", "100%", "115%", "130%", "140%", "150%", "200%"];
        assert_eq!(sizes[1..], offered);
    }

    #[test]
    fn what_is_no_choice_changes_nothing() {
        let before = PreferenceChoices {
            motion: Some(Motion::Reduced),
            text_scale: Some(1.5),
            ..PreferenceChoices::default()
        };
        let mut choices = before;
        for (preference, value) in [
            (Preference::Motion, text("slow")),
            (Preference::Motion, SettingValue::Boolean(true)),
            (Preference::TextScale, text("0")),
            (Preference::TextScale, text("NaN")),
        ] {
            let refused = choices.apply(preference.setting_id(), &value);
            assert!(
                matches!(refused, Err(SettingsError::InvalidValue { .. })),
                "{value:?}"
            );
        }
        let unknown = choices.apply("preferences.volume", &text("system"));
        assert!(matches!(unknown, Err(SettingsError::UnknownSetting(_))));
        assert_eq!(choices, before);
    }
}
