use cambium::preferences::{Contrast, Motion, PreferenceChoices, Preferences, Scheme};
use tabard::theme::registry::{Mode, THEME_ID_DEFAULT, THEME_ID_LIGHT};

use super::*;

const OWN: &str = "app:own";

fn look() -> (ThemeRegistry, AppLook) {
    let registry = ThemeRegistry::default();
    let mut own = registry.theme_def(THEME_ID_DEFAULT).unwrap().clone();
    own.id = OWN.into();
    (registry, AppLook::new(own))
}

fn system(system: Preferences) -> AppPreferences {
    AppPreferences {
        system,
        ..AppPreferences::default()
    }
}

fn mode(look: &AppLook) -> Option<Mode> {
    look.theme()
        .and_then(|theme| theme.resolved.theme_mode.clone())
}

#[test]
fn an_apps_own_sheet_is_enough_until_somebody_wants_more() {
    let (_, mut look) = look();
    assert!(look.theme().is_none());
    let dark = Preferences {
        scheme: Some(Scheme::Dark),
        text_scale: 2.0,
        ..Preferences::default()
    };
    look.set_preferences(system(dark)).unwrap();
    assert!(look.theme().is_none(), "nobody left light or dark to it");

    let contrast = Preferences {
        contrast: Contrast::More,
        ..dark
    };
    look.set_preferences(system(contrast)).unwrap();
    let theme = look.theme().expect("the own theme with more contrast");
    assert_eq!(theme.theme.id, OWN);
    assert!(mode(&look).unwrap().high_contrast());

    let chosen = AppPreferences {
        choices: PreferenceChoices {
            contrast: Some(Contrast::Normal),
            motion: Some(Motion::Reduced),
            ..PreferenceChoices::default()
        },
        system: contrast,
    };
    look.set_preferences(chosen).unwrap();
    assert!(
        !mode(&look).unwrap().high_contrast(),
        "the app's choice wins"
    );
    let motion = look.theme().unwrap().measures.motion;
    assert_eq!(motion, tabard::Motion::Reduced);
    look.set_preferences(AppPreferences::default()).unwrap();
    assert!(look.theme().is_none());
}

#[test]
fn light_or_dark_can_be_left_to_the_system() {
    let (registry, look) = look();
    let mut look = look.with(&registry, look.choice_by_system()).unwrap();
    for (scheme, wanted) in [(Scheme::Light, Mode::Light), (Scheme::Dark, Mode::Dark)] {
        let says = Preferences {
            scheme: Some(scheme),
            ..Preferences::default()
        };
        look.set_preferences(system(says)).unwrap();
        assert_eq!(mode(&look), Some(wanted));
    }
}

#[test]
fn a_choice_needs_its_theme_and_its_mode() {
    let (registry, look) = look();
    let gone = ThemeChoice::new("theme:gone", None);
    let error = look.with(&registry, gone.clone()).unwrap_err();
    assert!(error.contains("theme:gone"), "{error}");
    let mode = Mode::Custom("dusk".into());
    let no_dusk = ThemeChoice::new(THEME_ID_LIGHT, Some(mode));
    assert!(look.with(&registry, no_dusk).is_err());

    let light = ThemeChoice::new(THEME_ID_LIGHT, None);
    let look = look.with(&registry, light.clone()).unwrap();
    assert_eq!(look.choice(), &light);
    assert_eq!(look.theme().unwrap().theme.id, THEME_ID_LIGHT);
}

#[test]
fn a_saved_choice_says_what_is_gone_whatever_the_preferences() {
    let (registry, look) = look();
    let gone = ThemeChoice::new("theme:gone", None);
    let mut look = look.restored(&registry, gone.clone()).unwrap();
    let contrast = Preferences {
        contrast: Contrast::More,
        ..Preferences::default()
    };
    for preferences in [contrast, Preferences::default()] {
        look.set_preferences(system(preferences)).unwrap();
        let theme = look.theme().unwrap();
        assert_eq!(theme.requested, gone);
        assert!(matches!(
            theme.diagnostics[..],
            [ThemeChoiceDiagnostic::MissingTheme { .. }]
        ));
    }
}
