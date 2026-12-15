// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use tabard::theme::registry::*;
use tabard::{ThemePresentation, presentation_palette};
use tinct::{color_to_hex, contrast};

#[test]
fn built_in_paper_ink_and_reader_roles_meet_their_mode_floor() {
    let registry = ThemeRegistry::default();
    for id in [THEME_ID_DEFAULT, THEME_ID_LIGHT, THEME_ID_DARK, THEME_ID_HIGH_CONTRAST,
               THEME_ID_MERELY, THEME_ID_GRAPHSHELL_NIGHT] {
        for mode in [Mode::Light, Mode::Dark, Mode::HcLight, Mode::HcDark] {
            let derived = registry.theme_def(id).unwrap().palette_for_mode(&mode).unwrap();
            let pair = derived.paper_ink();
            let reader = derived.reader_palette();
            let floor = if mode.high_contrast() { 7.0 } else { 4.5 };
            assert_eq!(pair.paper, derived.palette.surface);
            assert_eq!(pair.ink, derived.palette.text);
            assert_eq!(pair.ink, derived.syntax.emphasis);
            assert_eq!(reader.bg, color_to_hex(pair.paper));
            assert_eq!(reader.fg, color_to_hex(pair.ink));
            assert_eq!(reader.pre_bg, color_to_hex(derived.palette.surface_2));
            assert_eq!(reader.link, color_to_hex(derived.syntax.link));
            assert_eq!(reader.quote, color_to_hex(derived.syntax.quote));
            for fg in [pair.ink, derived.syntax.link, derived.syntax.quote] {
                assert!(contrast(fg, pair.paper) >= floor, "{id} {mode:?} {fg:?} {pair:?}");
            }
            assert_eq!(contrast(pair.ink, Srgb::BLACK) > contrast(pair.paper, Srgb::BLACK),
                       mode.dark(), "{id} {mode:?} {pair:?}");
        }
    }
}

#[test]
fn authored_presentations_borrow_default_paper_and_custom_uses_dark() {
    let sheet = ThemePresentation::AuthoredStylesheet(vec!["body{color:red}".into()]);
    let registry = ThemeRegistry::default();
    let theme = registry.theme_def(THEME_ID_DEFAULT).unwrap();
    for mode in [Mode::Light, Mode::Dark, Mode::HcLight, Mode::HcDark, Mode::Custom("x".into())] {
        let actual = presentation_palette(&sheet, &mode, THEME_ID_DEFAULT);
        let expected = if matches!(mode, Mode::Custom(_)) { Mode::Dark } else { mode };
        assert_eq!(actual.paper_ink(), theme.palette_for_mode(&expected).unwrap().paper_ink());
    }
}
