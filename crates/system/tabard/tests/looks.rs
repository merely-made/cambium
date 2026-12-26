use tabard::theme::choice::ThemeChoice;
use tabard::theme::registry::{Mode, THEME_ID_DEFAULT, THEME_ID_MERELY, ThemeRegistry};
use tabard::{
    ButtonLook, Contour, ModePalette, NamedLook, Press, Theme, ThemePresentation,
    resolve_theme_choice,
};
use tinct::{Srgb, color_to_hex, contrast};

fn theme(id: &str) -> Theme {
    ThemeRegistry::default().theme_def(id).unwrap().clone()
}

fn mixed_theme() -> Theme {
    let mut mixed = Theme::new("theme:mixed", "Mixed", theme(THEME_ID_DEFAULT).seeds);
    mixed.buttons = NamedLook::Mixed.look();
    mixed
}

fn palette(theme: &Theme, mode: Mode) -> ModePalette {
    theme.palette_for_mode(&mode).unwrap()
}

#[test]
fn a_theme_file_without_a_look_has_facets_and_writes_none() {
    let stock = theme(THEME_ID_DEFAULT);
    let json = serde_json::to_string(&stock).unwrap();
    assert!(!json.contains("buttons") && !json.contains("accents"));
    let back: Theme = serde_json::from_str(&json).unwrap();
    assert_eq!(back.buttons, NamedLook::Facets.look());
    assert_eq!(back, stock);

    let mixed = mixed_theme();
    let json = serde_json::to_string(&mixed).unwrap();
    assert!(json.contains(
        r#""primary":{"contour":"ticket","edge":"outline","fill":"solid","press":"sink"}"#
    ));
    assert_eq!(serde_json::from_str::<Theme>(&json).unwrap(), mixed);
}

#[test]
fn a_choice_file_without_a_look_has_the_one_of_its_theme() {
    let registry = ThemeRegistry::default();
    for theme in registry.list() {
        let old = serde_json::to_string(&ThemeChoice::new(&theme.id, None)).unwrap();
        assert!(!old.contains("buttons"));
        let choice = ThemeChoice::parse(&old).unwrap();
        let resolved = resolve_theme_choice(&registry, &choice).unwrap();
        assert_eq!(resolved.buttons, NamedLook::Facets.look(), "{}", theme.id);
    }
}

#[test]
fn a_choice_goes_over_the_theme_field_by_field_and_writes_only_what_it_sets() {
    let mut registry = ThemeRegistry::default();
    registry.add_user_theme(mixed_theme()).unwrap();
    let mut choice = ThemeChoice::new("theme:mixed", Some(Mode::Dark));
    assert!(!serde_json::to_string(&choice).unwrap().contains("buttons"));
    let resolved = resolve_theme_choice(&registry, &choice).unwrap();
    assert_eq!(resolved.buttons, NamedLook::Mixed.look());

    choice.buttons.toolbar.press = Some(Press::None);
    let json = serde_json::to_string(&choice).unwrap();
    assert!(
        json.contains(r#""buttons":{"toolbar":{"press":"none"}}"#),
        "{json}"
    );
    assert_eq!(ThemeChoice::parse(&json).unwrap(), choice);

    let resolved = resolve_theme_choice(&registry, &choice).unwrap();
    let mut expected = NamedLook::Mixed.look();
    expected.toolbar.press = Press::None;
    assert_eq!(resolved.buttons, expected);
    assert_eq!(resolved.resolved.buttons, choice.buttons);
    let ThemePresentation::Derived(derived) = resolved.presentation else {
        panic!("a canonical mode derives");
    };
    let css = derived.css_custom_properties();
    assert!(css.contains("--tabard-button-toolbar-press: none;"));
    assert!(css.contains("--tabard-button-primary-contour: ticket;"));
    assert!(css.contains("--tabard-button-ordinary-strength: 0.35;"));
}

#[test]
fn an_authored_stylesheet_gets_a_changed_look_ahead_of_its_rules() {
    let mut mixed = mixed_theme();
    let rule = ":root{--tabard-color-bg:#123456}".to_string();
    mixed
        .mode_sheets
        .insert(Mode::Dark.as_key(), vec![rule.clone()]);
    let sheets = |theme: &Theme| match theme.presentation_for_mode(&Mode::Dark).unwrap() {
        ThemePresentation::AuthoredStylesheet(sheets) => sheets,
        ThemePresentation::Derived(_) => panic!("an attached sheet is authoritative"),
    };
    let both = sheets(&mixed);
    assert!(both[0].contains("--tabard-button-ordinary-contour: rounded;"));
    assert_eq!(&both[1..], std::slice::from_ref(&rule));
    mixed.buttons = ButtonLook::default();
    assert_eq!(sheets(&mixed), [rule]);
}

#[test]
fn every_theme_publishes_its_look() {
    let css = theme(THEME_ID_MERELY).css_custom_properties();
    assert!(css.contains("--tabard-button-ordinary-contour: facets;"));
    assert!(css.contains("--tabard-button-primary-text: var(--tabard-color-on-primary);"));
    assert_eq!(Contour::Facets.key(), "facets");
}

#[test]
fn merely_is_vermilion_in_the_dark_and_maroon_in_the_light() {
    let merely = theme(THEME_ID_MERELY);
    let vermilion = Srgb::rgb(0xE7, 0x62, 0x4B);
    let dark = palette(&merely, Mode::Dark);
    assert_eq!(dark.gated_roles().accent, vermilion);
    assert_eq!(
        color_to_hex(dark.palette.surface_2).to_ascii_uppercase(),
        "#282419"
    );
    for ground in [
        dark.palette.bg,
        dark.palette.surface,
        dark.palette.surface_2,
    ] {
        assert!(contrast(vermilion, ground) >= 4.5, "{ground:?}");
    }
    assert!(
        dark.css_custom_properties()
            .to_ascii_uppercase()
            .contains("COLOR-ACCENT: #E7624B;")
    );
    let document = merely.design_tokens_json_for_mode(&Mode::Dark).unwrap();
    assert!(document.to_ascii_uppercase().contains("#E7624B"));

    let mut derived = merely.clone();
    derived.accents = Default::default();
    for mode in [Mode::Light, Mode::HcLight, Mode::HcDark] {
        assert_eq!(
            palette(&merely, mode.clone()).gated_roles().accent,
            palette(&derived, mode).gated_roles().accent
        );
    }
}

#[test]
fn a_choice_saved_with_the_old_stroke_has_a_single_line_now() {
    let choice: tabard::ButtonLookChoice =
        serde_json::from_str(r#"{"ordinary":{"edge":"stroke"}}"#).unwrap();
    assert_eq!(choice.ordinary.edge, Some(tabard::Edge::Underline));
    let saved = serde_json::to_string(&choice).unwrap();
    assert_eq!(saved, r#"{"ordinary":{"edge":"underline"}}"#);
}

#[test]
fn the_look_follows_the_focus_unless_someone_says_no() {
    let published = |look: ButtonLook| {
        let all = look.properties();
        let found = all
            .into_iter()
            .find(|(name, _)| name == "--tabard-button-follow-focus");
        found.unwrap().1
    };
    let facets = NamedLook::Facets.look();
    assert_eq!(published(facets), "1");
    let choice: tabard::ButtonLookChoice =
        serde_json::from_str(r#"{"follow_focus":false}"#).unwrap();
    assert_eq!(published(choice.over(facets)), "0");

    let mut saved = serde_json::to_value(facets).unwrap();
    saved.as_object_mut().unwrap().remove("follow_focus");
    assert_eq!(serde_json::from_value::<ButtonLook>(saved).unwrap(), facets);
}
