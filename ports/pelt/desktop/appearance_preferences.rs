//! What a person has set for every app, and what Pelt has fixed of it for itself.

use std::io;
use std::path::{Path, PathBuf};

use cambium::preferences::{Motion, Preference, PreferenceChoices, Preferences, Scheme};
use surface_api::settings::{
    SettingControl, SettingOption, SettingSpec, SettingValue, SettingsError,
};
use tabard::theme::choice::ThemeChoice;
use tabard_workshop::{PREFERENCE_FILE, read_preferences, write_preferences};

/// The rows of their own. Light or dark is in the theme's row, motion in that of the measures.
const ROWS: [Preference; 2] = [Preference::Contrast, Preference::TextScale];

pub fn preference_store_path(choice: &Path) -> PathBuf {
    choice.with_file_name(PREFERENCE_FILE)
}

#[derive(Clone, Debug, Default)]
pub struct PreferenceStore {
    path: Option<PathBuf>,
    choices: PreferenceChoices,
    system: Preferences,
}

impl PreferenceStore {
    pub fn load(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        Ok(Self {
            choices: read_preferences(&path)?,
            path: Some(path),
            system: Preferences::default(),
        })
    }

    /// Whether that is news.
    pub fn set_system(&mut self, system: Preferences) -> bool {
        std::mem::replace(&mut self.system, system) != system
    }

    /// Everything Pelt has fixed, with what is part of the choice of a theme.
    pub fn choices(&self, theme: &ThemeChoice) -> PreferenceChoices {
        let motion = theme.measures.motion.map(|motion| match motion {
            tabard::Motion::Full => Motion::Full,
            _ => Motion::Reduced,
        });
        PreferenceChoices {
            motion,
            ..self.choices
        }
    }

    pub fn now(&self, theme: &ThemeChoice) -> Preferences {
        self.choices(theme).over(self.system)
    }

    /// Whether the theme is to be dark, where the system decides that.
    pub fn dark(&self, theme: &ThemeChoice) -> Option<bool> {
        let system = self.system.scheme.filter(|_| theme.scheme_by_system);
        system.map(|scheme| scheme == Scheme::Dark)
    }

    /// The option of the theme's row that leaves light or dark to the system.
    pub fn scheme_by_system(&self) -> SettingOption {
        let row = PreferenceChoices::default().setting(Preference::Scheme, self.system);
        let SettingControl::Choice { mut options } = row.control else {
            unreachable!("a preference is a choice")
        };
        options.swap_remove(0)
    }

    pub fn specs(&self) -> impl Iterator<Item = SettingSpec> {
        ROWS.map(|row| self.choices.setting(row, self.system))
            .into_iter()
    }

    /// `None` where the setting is none of these.
    pub fn apply(
        &mut self,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        Preference::of_setting(setting_id).filter(|preference| ROWS.contains(preference))?;
        let mut next = self.choices;
        let applied = next.apply(setting_id, value).and_then(|()| {
            if let Some(path) = &self.path {
                write_preferences(path, &next)
                    .map_err(|error| SettingsError::Storage(error.to_string()))?;
            }
            self.choices = next;
            Ok(())
        });
        Some(applied)
    }
}

#[cfg(test)]
mod tests {
    use cambium::preferences::Contrast;

    use super::*;

    fn text(value: &str) -> SettingValue {
        SettingValue::Text(value.into())
    }

    #[test]
    fn a_choice_is_kept_in_its_file_and_wins_over_the_system() {
        let folder = tempfile::tempdir().unwrap();
        let path = preference_store_path(&folder.path().join("pelt/appearance.json"));
        assert_eq!(path.file_name().unwrap(), PREFERENCE_FILE);
        let mut preferences = PreferenceStore::load(&path).unwrap();
        let theme = ThemeChoice::default();
        let system = Preferences {
            contrast: Contrast::More,
            text_scale: 1.5,
            ..Preferences::default()
        };
        assert!(preferences.set_system(system));
        assert!(!preferences.set_system(system));
        assert_eq!(preferences.now(&theme), system);

        let mut choose = |id, value| preferences.apply(id, &text(value)).unwrap().unwrap();
        choose("preferences.contrast", "normal");
        choose("preferences.text-scale", "2");
        let mut read = PreferenceStore::load(&path).unwrap();
        read.set_system(system);
        let now = read.now(&theme);
        assert_eq!((now.contrast, now.text_scale), (Contrast::Normal, 2.0));

        read.apply("preferences.contrast", &text("system"))
            .unwrap()
            .unwrap();
        assert_eq!(read.now(&theme).contrast, Contrast::More);
    }

    #[test]
    fn motion_and_scheme_are_part_of_the_theme() {
        let mut preferences = PreferenceStore::default();
        preferences.set_system(Preferences {
            motion: Motion::Reduced,
            scheme: Some(Scheme::Light),
            ..Preferences::default()
        });
        for (id, value) in [
            ("preferences.motion", "full"),
            ("preferences.scheme", "dark"),
            ("chrome.theme", "dark"),
        ] {
            assert!(preferences.apply(id, &text(value)).is_none(), "{id}");
        }
        let mut theme = ThemeChoice::default();
        assert_eq!(preferences.now(&theme).motion, Motion::Reduced);
        assert_eq!(preferences.dark(&theme), None);
        theme.measures.motion = Some(tabard::Motion::Full);
        theme.scheme_by_system = true;
        assert_eq!(preferences.now(&theme).motion, Motion::Full);
        assert_eq!(preferences.dark(&theme), Some(false));
        let option = preferences.scheme_by_system();
        assert_eq!(
            (option.value.as_str(), option.label.as_str()),
            ("system", "As in the system (light)")
        );
    }
}
