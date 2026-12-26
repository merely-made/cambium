//! Pelt's windows follow what a person has set for every app, or what they have fixed for Pelt.

use cambium::preferences::{Preference, PreferenceChoices, Preferences};
use cambium_winit::preferences::{of_the_system, watch};
use surface_api::settings::{SettingControl, SettingSpec};

use super::*;
use crate::appearance::SCHEME_BY_SYSTEM;
use crate::appearance_measures::MOTION_SETTING;
use crate::frisket_surface::ChromeSetting;

fn options(spec: &SettingSpec) -> &[surface_api::settings::SettingOption] {
    match &spec.control {
        SettingControl::Choice { options } => options,
        _ => &[],
    }
}

pub(super) fn drawn_setting(spec: &SettingSpec) -> ChromeSetting {
    let options = options(spec).iter().map(|option| {
        let value = SettingValue::Text(option.value.clone());
        (option.label.clone(), value == spec.value)
    });
    ChromeSetting {
        label: spec.label.clone(),
        options: options.collect(),
    }
}

impl WorkspaceViewerConfig {
    /// A receipt compares pictures, so how this computer is set must not change them.
    fn drives_itself(&self) -> bool {
        self.interaction_receipt
            || self.capability_receipt
            || self.tearout_receipt
            || self.tearout_cancellation_receipt
            || self.workspace_receipt.is_some()
    }
}

impl WorkspaceApp {
    pub(super) fn preferences(&self) -> Preferences {
        self.appearance
            .preferences()
            .now(self.appearance.store().choice())
    }

    pub(super) fn preference_choices(&self) -> PreferenceChoices {
        self.appearance
            .preferences()
            .choices(self.appearance.store().choice())
    }

    /// How many pixels of the window one of a style sheet's takes.
    pub(super) fn scale_on(&self, window: &dyn Window) -> f32 {
        window.scale_factor() as f32 * self.preferences().text_scale
    }

    pub(super) fn follow_system_preferences(&mut self, window: &Arc<dyn Window>) {
        if self.config.drives_itself() || self.appearance_native.is_some() {
            return;
        }
        let (stale, window) = (self.preferences_stale.clone(), window.clone());
        self.preference_watch = Some(watch(Arc::new(move || {
            stale.store(true, Ordering::Release);
            window.request_redraw();
        })));
        self.set_system_preferences(of_the_system());
    }

    pub(super) fn catch_up_with_preferences(&mut self) {
        if self.preferences_stale.swap(false, Ordering::AcqRel) {
            self.set_system_preferences(of_the_system());
        }
    }

    pub(super) fn set_system_preferences(&mut self, system: Preferences) {
        if self.appearance.preferences_mut().set_system(system) {
            self.settle_preferences();
        }
    }

    /// Brings every window to what holds now.
    fn settle_preferences(&mut self) {
        self.update_applied_theme();
        let text_scale = self.preferences().text_scale;
        if let Some(window) = self.window.clone() {
            self.scale_factor = self.scale_on(window.as_ref());
        }
        for tearout in self.tearouts.values_mut() {
            tearout.text_scale = text_scale;
            tearout.scale_factor = tearout.window.scale_factor() as f32 * text_scale;
            tearout.window.request_redraw();
        }
        let choices = self.preference_choices();
        if let Some(editor) = &mut self.editor {
            editor.host.set_preference_choices(choices);
        }
        self.request_redraw();
    }

    /// What the Appearance drawer offers besides the themes.
    pub(super) fn drawer_settings(&self) -> Vec<SettingSpec> {
        let shown = [
            Preference::Contrast.setting_id(),
            Preference::TextScale.setting_id(),
            MOTION_SETTING,
        ];
        let reference = SettingsRef(APPEARANCE_REFERENCE.into());
        let specs = self.appearance.describe(&reference).unwrap_or_default();
        let spec = |id: &str| specs.iter().find(|spec| spec.id == id).cloned();
        shown.into_iter().filter_map(spec).collect()
    }

    pub(super) fn choose_drawer_setting(&mut self, setting: usize, option: usize) -> bool {
        let settings = self.drawer_settings();
        let Some(spec) = settings.get(setting) else {
            return false;
        };
        let Some(option) = options(spec).get(option) else {
            return false;
        };
        self.choose_setting(&spec.label, &spec.id, &option.value, &option.label)
    }

    pub(super) fn leave_the_scheme_to_the_system(&mut self) -> bool {
        let label = self.appearance.preferences().scheme_by_system().label;
        self.choose_setting(
            "Chrome theme",
            CHROME_THEME_SETTING,
            SCHEME_BY_SYSTEM,
            &label,
        )
    }

    pub(super) fn choose_setting(
        &mut self,
        name: &str,
        id: &str,
        value: &str,
        label: &str,
    ) -> bool {
        if !self.chrome_appearance_open {
            return false;
        }
        let reference = SettingsRef(APPEARANCE_REFERENCE.into());
        let value = SettingValue::Text(value.to_owned());
        if let Err(error) = self.appearance.apply(&reference, id, value) {
            self.chrome_status = ChromeStatus::Error(format!("Could not save {name}: {error:?}"));
            return true;
        }
        self.settle_preferences();
        let persistence = if self.appearance.store().is_persistent() {
            "saved"
        } else {
            "session only"
        };
        self.chrome_status = ChromeStatus::Message(format!("{name}: {label} ({persistence})"));
        true
    }
}

#[cfg(test)]
mod tests {
    use cambium::preferences::{Contrast, Motion, Scheme};
    use tabard::theme::registry::Mode;

    use super::super::tests::{authored_appearance_app, compose_authored_appearance};
    use super::*;

    const SYSTEM: Preferences = Preferences {
        motion: Motion::Reduced,
        contrast: Contrast::More,
        scheme: Some(Scheme::Light),
        text_scale: 1.5,
    };

    fn app(folder: &Path) -> WorkspaceApp {
        let store = crate::load_appearance_store(&folder.join("appearance.json")).unwrap();
        let mut app = authored_appearance_app(&folder.join("themes.json"), store);
        app.height = 1400; // so that the whole drawer is in view
        app.set_system_preferences(SYSTEM);
        compose_authored_appearance(&mut app);
        app
    }

    fn click(app: &mut WorkspaceApp, action: &str) {
        app.click_chrome_physical(action).unwrap();
        compose_authored_appearance(app);
    }

    fn mode(app: &WorkspaceApp) -> Mode {
        let theme = app.applied_theme.as_ref().unwrap();
        theme.resolved.theme_mode.clone().unwrap()
    }

    #[test]
    fn pelt_looks_as_the_system_wants_until_a_person_decides_for_it() {
        let folder = tempfile::tempdir().unwrap();
        let mut pelt = app(folder.path());
        assert_eq!(pelt.preferences(), SYSTEM);
        // Its theme is dark, and stays so until light or dark is left to the system.
        assert_eq!(mode(&pelt), Mode::HcDark);
        let measures = pelt.applied_theme.as_ref().unwrap().measures;
        assert_eq!(measures.motion, tabard::Motion::Reduced);

        click(&mut pelt, "appearance");
        click(&mut pelt, "appearance-system");
        assert_eq!(mode(&pelt), Mode::HcLight);
        assert_eq!(pelt.chrome_theme(), AppearanceTheme::Light);
        for action in [
            "appearance-set-0-1", // contrast: normal
            "appearance-set-1-6", // text size: 200%
            "appearance-set-2-1", // motion: full
        ] {
            click(&mut pelt, action);
        }
        let chosen = Preferences {
            motion: Motion::Full,
            contrast: Contrast::Normal,
            text_scale: 2.0,
            ..SYSTEM
        };
        assert_eq!(pelt.preferences(), chosen);
        assert_eq!(mode(&pelt), Mode::Light);
        drop(pelt);

        let mut again = app(folder.path());
        assert_eq!(again.preferences(), chosen);
        click(&mut again, "appearance");
        for setting in 0..3 {
            click(&mut again, &format!("appearance-set-{setting}-0"));
        }
        assert_eq!(again.preferences(), SYSTEM);
        click(&mut again, "appearance-dark");
        assert_eq!(mode(&again), Mode::HcDark);
    }

    #[test]
    fn the_drawer_says_what_is_chosen_and_what_the_system_has() {
        let folder = tempfile::tempdir().unwrap();
        let mut pelt = app(folder.path());
        click(&mut pelt, "appearance");
        let drawer = pelt.chrome_appearance();
        assert_eq!(
            drawer.scheme_by_system,
            ("As in the system (light)".into(), false)
        );
        let chosen: Vec<_> = drawer
            .settings
            .iter()
            .map(|setting| {
                let options = &setting.options;
                let chosen = options.iter().find(|(_, chosen)| *chosen);
                (&*setting.label, &*chosen.unwrap().0)
            })
            .collect();
        let expected = [
            ("Contrast", "As in the system (more)"),
            ("Text size", "As in the system (150%)"),
            ("Motion", "Theme's own"),
        ];
        assert_eq!(chosen, expected);
    }

    #[test]
    fn a_receipt_does_not_look_at_how_the_computer_is_set() {
        let config = || WorkspaceViewerConfig::new(Vec::new(), WindowingMode::Headed);
        assert!(!config().drives_itself());
        assert!(config().with_interaction_receipt().drives_itself());
        let receipt = WorkspaceReceipt::Appearance;
        let named = config().with_workspace_receipt(receipt, "picture.png");
        assert!(named.drives_itself());
    }
}
