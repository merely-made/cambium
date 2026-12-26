//! What a person has set for every app: less motion, more contrast, light or dark, larger text.
//! And what an app has fixed for itself.

use serde::{Deserialize, Serialize};

mod rows;
pub use rows::{Preference, TEXT_SCALES, preference_rows};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Motion {
    #[default]
    Full,
    Reduced,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Contrast {
    #[default]
    Normal,
    More,
    /// The system has few colours, picked by the person, and wants every app to use them. Windows
    /// calls it a contrast theme.
    Forced,
}

impl Contrast {
    pub fn is_high(self) -> bool {
        self != Self::Normal
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scheme {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferences {
    pub motion: Motion,
    pub contrast: Contrast,
    /// `None` where the system has no opinion.
    pub scheme: Option<Scheme>,
    /// How many times larger than usual text has to be.
    pub text_scale: f32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            motion: Motion::Full,
            contrast: Contrast::Normal,
            scheme: None,
            text_scale: 1.0,
        }
    }
}

/// What an app has fixed for itself. Where it has nothing, the system decides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct PreferenceChoices {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contrast: Option<Contrast>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheme: Option<Scheme>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_scale: Option<f32>,
}

fn is_a_scale(scale: &f32) -> bool {
    scale.is_finite() && *scale > 0.0
}

impl PreferenceChoices {
    pub fn over(self, system: Preferences) -> Preferences {
        let scales = [self.text_scale, Some(system.text_scale)];
        Preferences {
            motion: self.motion.unwrap_or(system.motion),
            contrast: self.contrast.unwrap_or(system.contrast),
            scheme: self.scheme.or(system.scheme),
            text_scale: scales.into_iter().flatten().find(is_a_scale).unwrap_or(1.0),
        }
    }
}

/// What an app holds of both: the choices are its own to keep, the rest is told by its host.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AppPreferences {
    pub choices: PreferenceChoices,
    pub system: Preferences,
}

impl AppPreferences {
    pub fn now(self) -> Preferences {
        self.choices.over(self.system)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_that_is_no_number_changes_nothing() {
        let odd = |text_scale| PreferenceChoices {
            text_scale: Some(text_scale),
            ..PreferenceChoices::default()
        };
        let system = Preferences {
            text_scale: 1.25,
            ..Preferences::default()
        };
        for scale in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(odd(scale).over(system), system);
            let system = Preferences {
                text_scale: scale,
                ..system
            };
            let now = PreferenceChoices::default().over(system);
            assert_eq!(now.text_scale, 1.0);
        }
    }

    #[test]
    fn preferences_have_the_words_of_css_in_a_file() {
        let choices = PreferenceChoices {
            motion: Some(Motion::Reduced),
            contrast: Some(Contrast::Forced),
            scheme: None,
            text_scale: Some(1.5),
        };
        let written = serde_json::to_string(&choices).unwrap();
        assert_eq!(
            written,
            r#"{"motion":"reduced","contrast":"forced","text-scale":1.5}"#
        );
        let read: PreferenceChoices = serde_json::from_str(&written).unwrap();
        assert_eq!(read, choices);
        let nothing: PreferenceChoices = serde_json::from_str("{}").unwrap();
        assert_eq!(nothing, PreferenceChoices::default());
        assert_eq!(serde_json::to_value(Scheme::Dark).unwrap(), "dark");
    }
}
