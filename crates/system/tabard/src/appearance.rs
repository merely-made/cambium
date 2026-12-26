use crate::library::validate_definition;
use crate::theme::choice::ThemeChoice;
use crate::theme::registry::{Mode, ThemeRegistry};
use crate::theme::seed::default_mode_for_def;
use crate::{ModeExportError, ModePalette, Motion, Theme};

#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum ThemePresentation {
    Derived(ModePalette),
    AuthoredStylesheet(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeChoiceDiagnostic {
    MissingTheme {
        requested_id: String,
        resolved_id: String,
    },
    MissingMode {
        requested_mode: Mode,
        resolved_mode: Mode,
    },
}

impl std::fmt::Display for ThemeChoiceDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingTheme {
                requested_id,
                resolved_id,
            } => write!(
                f,
                "Theme {requested_id} is unavailable; using {resolved_id}."
            ),
            Self::MissingMode {
                requested_mode,
                resolved_mode,
            } => write!(
                f,
                "Mode {} is unavailable; using {}.",
                requested_mode.label(),
                resolved_mode.label()
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedThemeChoice {
    pub requested: ThemeChoice,
    pub resolved: ThemeChoice,
    pub theme: Theme,
    pub measures: crate::Measures,
    pub buttons: crate::ButtonLook,
    pub presentation: ThemePresentation,
    pub diagnostics: Vec<ThemeChoiceDiagnostic>,
}

impl Theme {
    pub fn presentation_for_mode(&self, mode: &Mode) -> Result<ThemePresentation, ModeExportError> {
        self.presentation_with(mode, self.measures, self.buttons)
    }

    /// This theme in `mode`, with these measures and buttons in place of its own.
    ///
    /// # Errors
    ///
    /// When the theme's definition is not valid, or `mode` is a custom one without a
    /// stylesheet or a way to derive its colors.
    pub fn presentation_with(
        &self,
        mode: &Mode,
        measures: crate::Measures,
        buttons: crate::ButtonLook,
    ) -> Result<ThemePresentation, ModeExportError> {
        if let Some(rules) = self.mode_sheet(mode) {
            validate_definition(self).map_err(ModeExportError::InvalidTheme)?;
            let mut sheets = Vec::new();
            let fonts = self.typography.css_custom_properties();
            if !fonts.is_empty() {
                sheets.push(fonts);
            }
            if !measures.is_default() {
                sheets.push(measures.css_custom_properties());
            }
            if !buttons.is_default() {
                sheets.push(buttons.css_custom_properties());
            }
            sheets.extend(rules.clone());
            return Ok(ThemePresentation::AuthoredStylesheet(sheets));
        }
        if matches!(mode, Mode::Custom(_)) {
            validate_definition(self).map_err(ModeExportError::InvalidTheme)?;
        }
        self.palette_for_mode(mode)
            .map(|palette| ThemePresentation::Derived(ModePalette { measures, buttons, ..palette }))
    }
}

/// How a person wants apps to look, by the system's settings or by this app's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemLook {
    pub high_contrast: bool,
    /// `None` where the system has no opinion.
    pub dark: Option<bool>,
    pub reduced_motion: bool,
}

impl SystemLook {
    /// What becomes of `mode`, which is the choice's own or its theme's.
    fn mode(self, choice: &ThemeChoice, mode: Mode) -> Mode {
        let mode = match self.dark {
            Some(dark) if choice.scheme_by_system => mode.in_scheme(dark),
            _ => mode,
        };
        if self.high_contrast {
            mode.with_high_contrast()
        } else {
            mode
        }
    }

    fn measures(self, choice: &ThemeChoice, theme: &Theme) -> crate::Measures {
        let mut measures = choice.measures.over(theme.measures);
        let is_the_themes = choice.measures.motion.is_none();
        if self.reduced_motion && is_the_themes && measures.motion == Motion::Full {
            measures.motion = Motion::Reduced;
        }
        measures
    }
}

/// Resolves a choice for a system that asks for nothing.
pub fn resolve_theme_choice(
    registry: &ThemeRegistry,
    choice: &ThemeChoice,
) -> Result<ResolvedThemeChoice, ModeExportError> {
    resolve_theme_choice_in(registry, choice, SystemLook::default())
}

pub fn resolve_theme_choice_in(
    registry: &ThemeRegistry,
    choice: &ThemeChoice,
    system: SystemLook,
) -> Result<ResolvedThemeChoice, ModeExportError> {
    let resolution = registry.resolve_theme(Some(&choice.theme_id));
    let theme = registry
        .theme_def(&resolution.resolved_id)
        .cloned()
        .ok_or_else(|| {
            ModeExportError::InvalidTheme(
                "the registry's fallback definition is unavailable".into(),
            )
        })?;
    let resolved_id = theme.id.clone();
    let mut resolved = resolve_theme_in(theme, choice, system)?;
    if !resolution.matched {
        let missing = ThemeChoiceDiagnostic::MissingTheme {
            requested_id: choice.theme_id.clone(),
            resolved_id,
        };
        resolved.diagnostics.insert(0, missing);
    }
    Ok(resolved)
}

/// Resolves a choice for this theme, which is an app's own where no registry has it.
pub fn resolve_theme_in(
    theme: Theme,
    choice: &ThemeChoice,
    system: SystemLook,
) -> Result<ResolvedThemeChoice, ModeExportError> {
    let mut diagnostics = Vec::new();
    let mut mode = choice
        .theme_mode
        .clone()
        .unwrap_or_else(|| default_mode_for_def(&theme));
    if matches!(mode, Mode::Custom(_)) && theme.mode_sheet(&mode).is_none() {
        let default = default_mode_for_def(&theme);
        diagnostics.push(ThemeChoiceDiagnostic::MissingMode {
            requested_mode: mode,
            resolved_mode: default.clone(),
        });
        mode = default;
    }
    let mode = system.mode(choice, mode);
    let measures = system.measures(choice, &theme);
    let buttons = choice.buttons.over(theme.buttons);
    let presentation = theme.presentation_with(&mode, measures, buttons)?;
    Ok(ResolvedThemeChoice {
        requested: choice.clone(),
        resolved: ThemeChoice {
            fonts: choice.fonts.clone(),
            measures: choice.measures,
            buttons: choice.buttons,
            scheme_by_system: choice.scheme_by_system,
            ..ThemeChoice::new(theme.id.clone(), Some(mode))
        },
        theme,
        measures,
        buttons,
        presentation,
        diagnostics,
    })
}

pub fn presentation_palette(
    presentation: &ThemePresentation,
    mode: &Mode,
    fallback_theme_id: &str,
) -> ModePalette {
    match presentation {
        ThemePresentation::Derived(palette) => palette.clone(),
        ThemePresentation::AuthoredStylesheet(_) => {
            let mode = if matches!(mode, Mode::Custom(_)) { Mode::Dark } else { mode.clone() };
            let built_in = resolve_theme_choice(
                &ThemeRegistry::default(),
                &ThemeChoice::new(fallback_theme_id, Some(mode)),
            )
            .expect("built-in fallback resolves");
            match built_in.presentation {
                ThemePresentation::Derived(palette) => palette,
                ThemePresentation::AuthoredStylesheet(_) => {
                    unreachable!("built-in themes author no sheets")
                },
            }
        },
    }
}

pub fn presentation_stylesheet(
    presentation: &ThemePresentation,
    mode: &Mode,
    fallback_theme_id: &str,
    roles: &str,
) -> String {
    let defaults = presentation_palette(presentation, mode, fallback_theme_id).css_custom_properties();
    let authored = match presentation {
        ThemePresentation::Derived(_) => String::new(),
        ThemePresentation::AuthoredStylesheet(rules) => rules.join("\n"),
    };
    format!("{defaults}\n{roles}\n{authored}")
}
