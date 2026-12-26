use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tinct::{ModeProfile, Palette, Seeds, SyntaxPalette};

use crate::library::validate_definition;
use crate::theme::registry::Mode;
use crate::theme::seed::harmonized_seeds;
use crate::{
    DTCG_2025_10_SCHEMA, DtcgColorGroup, DtcgDerivation, DtcgDocument, TABARD_EXTENSION_KEY, Theme,
    custom_properties,
};

#[derive(Clone, Debug, PartialEq)]
pub struct ModePalette {
    pub mode: Mode,
    pub effective_seeds: Seeds,
    pub palette: Palette,
    pub syntax: SyntaxPalette,
    pub typography: crate::Typography,
    pub categories: crate::CategoryOverrides,
    /// The accent the theme names for this mode, if it does.
    pub accent: Option<tinct::Srgb>,
    pub measures: crate::Measures,
    pub buttons: crate::ButtonLook,
}

impl ModePalette {
    pub fn gated_roles(&self) -> crate::GatedRoles {
        crate::gated_roles(&self.palette, &self.categories, self.accent)
    }

    pub fn css_custom_properties(&self) -> String {
        format!(
            "/* Tabard derived mode: {}; harmony applied; Tinct explicit-mode base and syntax palettes. */\n{}{}{}{}",
            self.mode.as_key(),
            custom_properties(self.palette, self.syntax, &self.categories, self.accent),
            self.typography.css_custom_properties(),
            self.measures.css_custom_properties(),
            self.buttons.css_custom_properties(),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModeExportError {
    UnsupportedCustomMode(String),
    StylesheetOverride(String),
    InvalidTheme(String),
    Serialization(String),
}

impl std::fmt::Display for ModeExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedCustomMode(mode) => write!(
                f,
                "Cannot export derived colors for {mode}: a custom mode needs its calculator or stylesheet renderer."
            ),
            Self::StylesheetOverride(mode) => write!(
                f,
                "Cannot export derived colors for {mode}: this mode has an authored stylesheet. Export the theme definition to preserve it."
            ),
            Self::InvalidTheme(reason) => write!(f, "Cannot export this theme: {reason}"),
            Self::Serialization(reason) => {
                write!(f, "Could not serialize the mode artifact: {reason}")
            },
        }
    }
}

impl std::error::Error for ModeExportError {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DtcgModeDocument {
    #[serde(flatten)]
    pub document: DtcgDocument,
    #[serde(rename = "$extensions")]
    pub extensions: BTreeMap<String, DtcgModeProvenance>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DtcgModeProvenance {
    pub theme: Theme,
    pub mode: String,
    pub effective_seeds: Seeds,
    pub derivation: DtcgDerivation,
}

impl Theme {
    pub fn palette_for_mode(&self, mode: &Mode) -> Result<ModePalette, ModeExportError> {
        if matches!(mode, Mode::Custom(_)) {
            return Err(ModeExportError::UnsupportedCustomMode(mode.as_key()));
        }
        if self.mode_sheet(mode).is_some() {
            return Err(ModeExportError::StylesheetOverride(mode.as_key()));
        }
        validate_definition(self).map_err(ModeExportError::InvalidTheme)?;
        let effective_seeds = harmonized_seeds(self);
        let profile = ModeProfile {
            dark: mode.dark(),
            high_contrast: mode.high_contrast(),
        };
        Ok(ModePalette {
            mode: mode.clone(),
            effective_seeds,
            palette: tinct::derive_palette_with(&effective_seeds, profile),
            syntax: tinct::derive_syntax_palette_with(&effective_seeds, profile),
            typography: self.typography.clone(),
            categories: self.categories,
            accent: self.accents.in_mode(mode.dark(), mode.high_contrast()),
            measures: self.measures,
            buttons: self.buttons,
        })
    }

    pub fn css_custom_properties_for_mode(&self, mode: &Mode) -> Result<String, ModeExportError> {
        let derived = self.palette_for_mode(mode)?;
        Ok(derived.css_custom_properties())
    }

    pub fn design_tokens_for_mode(&self, mode: &Mode) -> Result<DtcgModeDocument, ModeExportError> {
        let derived = self.palette_for_mode(mode)?;
        let derivation = DtcgDerivation {
            crate_name: "tinct".to_owned(),
            function: "derive_palette_with".to_owned(),
            profile: if mode.high_contrast() {
                "high-contrast"
            } else {
                "normal-contrast"
            }
            .to_owned(),
        };
        let mut color = DtcgColorGroup::from_palettes(
            self,
            derived.palette,
            derived.syntax,
            derived.accent,
            derivation.clone(),
        );
        color.syntax.description =
            "Tinct-derived syntax palette (derive_syntax_palette_with).".to_owned();
        let document = DtcgDocument {
            schema: DTCG_2025_10_SCHEMA.to_owned(),
            color,
        };
        let extensions = BTreeMap::from([(
            TABARD_EXTENSION_KEY.to_owned(),
            DtcgModeProvenance {
                theme: self.clone(),
                mode: mode.as_key(),
                effective_seeds: derived.effective_seeds,
                derivation,
            },
        )]);
        Ok(DtcgModeDocument {
            document,
            extensions,
        })
    }

    pub fn design_tokens_json_for_mode(&self, mode: &Mode) -> Result<String, ModeExportError> {
        serde_json::to_string_pretty(&self.design_tokens_for_mode(mode)?)
            .map_err(|error| ModeExportError::Serialization(error.to_string()))
    }
}
