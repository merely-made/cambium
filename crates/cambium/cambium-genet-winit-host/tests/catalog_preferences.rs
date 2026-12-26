//! The running catalog follows what a person has set for every app, and what they set for it alone.
use cambium::preferences::Preference;
use cambium_genet_winit_host::{
    AppCtx, Contrast, Harness, HostHooks, Init, Motion, Preferences, Scheme, inert_hooks,
};
use layout_dom_api::LayoutDom;
use surface_api::settings::SettingValue;
use tabard::theme::choice::ThemeChoice;
use tabard::theme::registry::{Mode, THEME_ID_DEFAULT, ThemeRegistry};
use tabard::{SystemLook, presentation_stylesheet, resolve_theme_choice_in};

#[allow(dead_code)]
#[path = "../../cambium/examples/component_catalog.rs"]
mod component_catalog;
use component_catalog::{CatalogLogic, CatalogState, CatalogView};

type Catalog = Harness<CatalogState, CatalogLogic, CatalogView>;

fn themed(now: Preferences) -> (Mode, String) {
    let mut choice = ThemeChoice::new(THEME_ID_DEFAULT, Some(Mode::Light));
    choice.scheme_by_system = true;
    let look = SystemLook {
        high_contrast: now.contrast.is_high(),
        dark: now.scheme.map(|scheme| scheme == Scheme::Dark),
        reduced_motion: now.motion == Motion::Reduced,
    };
    let theme = resolve_theme_choice_in(&ThemeRegistry::default(), &choice, look).unwrap();
    let mode = theme.resolved.theme_mode.unwrap();
    let roles = component_catalog::theme();
    let sheet = presentation_stylesheet(&theme.presentation, &mode, THEME_ID_DEFAULT, &roles);
    (mode, sheet)
}

/// What an app does with its preferences: it shows them, themes itself by them, and hands on what
/// the person has chosen in its rows.
fn follow(ctx: &mut AppCtx<'_, CatalogState, CatalogLogic, CatalogView>) {
    if ctx.preferences_changed {
        let system = ctx.system_preferences;
        ctx.runner.update(|state| state.looks.system = system);
        *ctx.set_sheet = Some(themed(ctx.preferences).1);
    }
    *ctx.set_preferences = Some(ctx.runner.state().looks.choices);
}

fn open() -> Catalog {
    let hooks = HostHooks {
        after_dispatch: Box::new(follow),
        ..inert_hooks()
    };
    let init = Init {
        state: CatalogState::default(),
        logic: component_catalog::catalog as CatalogLogic,
        sheet: themed(Preferences::default()).1,
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let mut page = Harness::with_hooks(init, hooks);
    page.layout_at(900.0, 700.0);
    page
}

fn settle(page: &mut Catalog) {
    for _ in 0..3 {
        page.after_dispatch();
        page.layout_at(900.0, 700.0);
    }
}

fn set(page: &mut Catalog, system: Preferences) {
    page.set_system_preferences(system);
    settle(page);
}

fn choose(page: &mut Catalog, preference: Preference, value: &str) {
    page.update(|state| {
        let value = SettingValue::Text(value.into());
        state
            .looks
            .choices
            .apply(preference.setting_id(), &value)
            .unwrap();
    });
    settle(page);
}

fn color(page: &Catalog, property: &str) -> String {
    let main = page.with_dom(|dom| dom.dom_children(dom.document()).next().unwrap());
    page.computed_value(main, property).unwrap()
}

#[test]
fn each_setting_changes_the_running_catalog_and_its_own_choice_wins() {
    let usual = Preferences::default();
    let mut page = open();
    let colors = |page: &Catalog| (color(page, "background-color"), color(page, "color"));
    let light = colors(&page);

    let strong = Preferences {
        contrast: Contrast::More,
        ..usual
    };
    set(&mut page, strong);
    let strong_light = colors(&page);
    assert_ne!(strong_light, light);
    choose(&mut page, Preference::Contrast, "normal");
    assert_eq!(colors(&page), light, "this app has its own contrast");
    choose(&mut page, Preference::Contrast, "system");
    assert_eq!(colors(&page), strong_light);

    let dark = Preferences {
        scheme: Some(Scheme::Dark),
        ..usual
    };
    set(&mut page, dark);
    let by_night = colors(&page);
    assert!(by_night != light && by_night != strong_light);
    choose(&mut page, Preference::Scheme, "light");
    assert_eq!(colors(&page), light);
    choose(&mut page, Preference::Scheme, "system");

    let large = Preferences {
        text_scale: 1.5,
        ..usual
    };
    set(&mut page, usual);
    let zoom = page.ui_zoom();
    set(&mut page, large);
    assert_eq!(page.ui_zoom(), 1.5 * zoom);
    choose(&mut page, Preference::TextScale, "2");
    assert_eq!(page.ui_zoom(), 2.0 * zoom);
    choose(&mut page, Preference::TextScale, "system");

    let calm = Preferences {
        motion: Motion::Reduced,
        ..usual
    };
    let shown = |page: &Catalog| (page.state().looks.system.motion, page.preferences().motion);
    set(&mut page, calm);
    assert_eq!(shown(&page), (Motion::Reduced, Motion::Reduced));
    choose(&mut page, Preference::Motion, "full");
    assert_eq!(shown(&page), (Motion::Reduced, Motion::Full));
}
