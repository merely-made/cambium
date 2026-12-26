//! The component catalog as a person wants it: by what they have set for every app, and by what
//! they choose in its rows for it alone.
use cambium_rootstock::{AppCtx, Motion, Preferences, Scheme};
use tabard::theme::choice::ThemeChoice;
use tabard::theme::registry::{Mode, THEME_ID_DEFAULT, ThemeRegistry};
use tabard::{SystemLook, presentation_stylesheet, resolve_theme_choice_in};

use crate::component_catalog::{self, CatalogLogic, CatalogState, CatalogView};

pub fn sheet(now: Preferences) -> String {
    let mut choice = ThemeChoice::new(THEME_ID_DEFAULT, Some(Mode::Light));
    choice.scheme_by_system = true;
    let look = SystemLook {
        high_contrast: now.contrast.is_high(),
        dark: now.scheme.map(|scheme| scheme == Scheme::Dark),
        reduced_motion: now.motion == Motion::Reduced,
    };
    let theme = resolve_theme_choice_in(&ThemeRegistry::default(), &choice, look);
    let theme = theme.expect("the default theme has every mode");
    let mode = theme.resolved.theme_mode.expect("a theme has a mode");
    let roles = component_catalog::theme();
    presentation_stylesheet(&theme.presentation, &mode, THEME_ID_DEFAULT, &roles)
}

/// What an app does with its preferences: it shows them, themes itself by them, and hands on what
/// the person has chosen in its rows. For the hooks `frame` and `after_dispatch`.
pub fn follow(ctx: &mut AppCtx<'_, CatalogState, CatalogLogic, CatalogView>) {
    ctx.follow_preferences(
        |state| state.looks,
        |state, system| state.looks.system = system,
    );
    if ctx.preferences_changed {
        *ctx.set_sheet = Some(sheet(ctx.preferences));
    }
}
