use super::*;

impl DtcgColorGroup {
    pub(super) fn from_theme(theme: &Theme, palette: Palette) -> Self {
        Self::from_palettes(
            theme,
            palette,
            theme.syntax_palette(),
            theme.own_accent(),
            DtcgDerivation {
                crate_name: "tinct".to_owned(),
                function: "derive_palette".to_owned(),
                profile: "normal-contrast".to_owned(),
            },
        )
    }

    pub(super) fn from_palettes(
        theme: &Theme,
        palette: Palette,
        syntax: SyntaxPalette,
        accent: Option<Srgb>,
        derivation: DtcgDerivation,
    ) -> Self {
        let pair = PaperInk::from(palette);
        let gated = DtcgGatedGroup::new(palette, &theme.categories, accent);
        let palette = published(palette);
        let mut extensions = BTreeMap::new();
        extensions.insert(
            TABARD_EXTENSION_KEY.to_owned(),
            DtcgProvenance {
                theme: DtcgThemeSource {
                    name: theme.name.clone(),
                    seeds: theme.seeds,
                },
                derivation,
            },
        );

        Self {
            description: "Tinct-derived base palette authored by Tabard.".to_owned(),
            extensions,
            paper: pair.paper.into(),
            ink: pair.ink.into(),
            bg: palette.bg.into(),
            surface: palette.surface.into(),
            surface_2: palette.surface_2.into(),
            surface_hover: palette.surface_hover.into(),
            text_header: palette.text_header.into(),
            text: palette.text.into(),
            text_dim: palette.text_dim.into(),
            text_disabled: palette.text_disabled.into(),
            primary: palette.primary.into(),
            on_primary: palette.on_primary.into(),
            secondary: palette.secondary.into(),
            on_secondary: palette.on_secondary.into(),
            tertiary: palette.tertiary.into(),
            on_tertiary: palette.on_tertiary.into(),
            success: palette.success.into(),
            danger: palette.danger.into(),
            gated,
            syntax: syntax.into(),
        }
    }
}
