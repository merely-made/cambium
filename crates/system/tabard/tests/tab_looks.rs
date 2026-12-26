use tabard::theme::choice::ThemeChoice;
use tabard::theme::registry::{THEME_ID_MERELY, ThemeRegistry};
use tabard::{
    ButtonLook, ButtonLookChoice, NamedLook, Strength, TabContour, TabLook, resolve_theme_choice,
};

fn published(look: ButtonLook, name: &str) -> String {
    let all = look.properties();
    let found = all.into_iter().find(|(property, _)| property == name);
    found.unwrap_or_else(|| panic!("no {name}")).1
}

#[test]
fn each_named_look_has_its_own_tabs() {
    for (look, contour, strength) in [
        (NamedLook::Facets, "uneven", "0.55"),
        (NamedLook::Braces, "arch", "0.55"),
        (NamedLook::Mixed, "leaf", "0.35"),
    ] {
        assert_eq!(published(look.look(), "--tabard-tab-contour"), contour);
        assert_eq!(published(look.look(), "--tabard-tab-strength"), strength);
    }
}

#[test]
fn a_look_saved_before_there_were_tabs_loads() {
    for look in NamedLook::ALL {
        let look = look.look();
        let mut saved = serde_json::to_value(look).unwrap();
        saved.as_object_mut().unwrap().remove("tabs").unwrap();
        let loaded: ButtonLook = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.tabs.contour, TabContour::Uneven);
        assert_eq!(
            loaded,
            ButtonLook {
                tabs: TabLook::default(),
                ..look
            }
        );
    }
    let choice: ButtonLookChoice = serde_json::from_str(r#"{"look":"mixed"}"#).unwrap();
    let tabs = choice.over(ButtonLook::default()).tabs;
    assert_eq!(tabs, NamedLook::Mixed.look().tabs);
}

#[test]
fn a_choice_of_tabs_goes_over_the_themes_and_is_saved_alone() {
    let registry = ThemeRegistry::default();
    let mut choice = ThemeChoice::new(THEME_ID_MERELY, None);
    choice.buttons.tabs.contour = Some(TabContour::Brace);
    let saved = serde_json::to_string(&choice).unwrap();
    assert!(
        saved.contains(r#""buttons":{"tabs":{"contour":"brace"}}"#),
        "{saved}"
    );
    assert_eq!(ThemeChoice::parse(&saved).unwrap(), choice);
    let look = resolve_theme_choice(&registry, &choice).unwrap().buttons;
    assert_eq!(look.tabs.contour, TabContour::Brace);
    assert_eq!(look.tabs.strength, TabLook::default().strength);
    assert_eq!(look.primary, ButtonLook::default().primary);

    choice.buttons.look = Some(NamedLook::Braces);
    choice.buttons.tabs = Default::default();
    choice.buttons.tabs.strength = Strength::new(80);
    let tabs = choice.buttons.over(ButtonLook::default()).tabs;
    assert_eq!(
        (tabs.contour, tabs.strength.percent()),
        (TabContour::Arch, 80)
    );
}

#[test]
fn a_step_is_written_as_its_key() {
    for step in TabContour::ALL {
        assert_eq!(serde_json::to_value(step).unwrap(), step.key());
    }
    assert!(serde_json::from_str::<TabContour>(r#""rhombus""#).is_err());
}
