#![doc(html_no_source)]
#![forbid(unsafe_code)]

pub mod appearance;
pub mod artifact;
pub mod library;
pub mod look;
pub mod measures;
mod paper;
pub use paper::PaperInk;
pub mod portable;
pub mod smolweb;
pub mod theme;
pub mod theme_styles;
pub mod typography;
pub mod workshop;
pub use measures::{Density, MeasureChoice, Measures, Motion, Roundness};
pub use look::{
    ButtonKind, ButtonLook, ButtonLookChoice, ButtonShape, ButtonShapeChoice, Contour, Edge, Fill,
    NamedLook, Press, Strength, TabContour, TabLook, TabLookChoice,
};
pub use theme_styles::{ThemeFontStyle, Typography};
mod reading;
pub use reading::{ReadingAnchor, ReadingPreferences, ReadingProjections, ReadingTrail};
pub use typography::{FontFamily, FontPreferences, FontRole, ResolvedFontRole};

pub use appearance::{
    ResolvedThemeChoice, SystemLook, ThemeChoiceDiagnostic, ThemePresentation,
    presentation_palette, presentation_stylesheet, resolve_theme_choice, resolve_theme_choice_in,
    resolve_theme_in,
};
pub use artifact::{DtcgModeDocument, DtcgModeProvenance, ModeExportError, ModePalette};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::theme::registry::{Harmony, Mode, ThemeSource};
use tinct::gated::{MARK_FLOOR, TEXT_FLOOR, gate};
use tinct::{
    GatedRoles, Palette, Seeds, Srgb, SyntaxPalette, SyntaxRole, color_to_hex, derive_gated_roles,
    derive_palette, derive_syntax_palette,
};

pub const DTCG_2025_10_SCHEMA: &str = "https://www.designtokens.org/schemas/2025.10/format.json";

pub const TABARD_EXTENSION_KEY: &str = "org.merely.tabard";

pub const LAGRANGE_PALETTE_LABELS: [&str; 14] = [
    "black", "gray25", "gray50", "gray75", "white", "brown", "orange", "teal", "cyan", "yellow",
    "red", "magenta", "blue", "green",
];

pub const LAGRANGE_V1_21_1_IGNORED_LABELS: [&str; 2] = ["yellow", "magenta"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub source: ThemeSource,
    pub seeds: Seeds,
    #[serde(default)]
    pub high_contrast: bool,
    #[serde(default)]
    pub harmony: Harmony,
    #[serde(default)]
    pub mode_sheets: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Typography::is_empty")]
    pub typography: Typography,
    #[serde(default, skip_serializing_if = "CategoryOverrides::is_empty")]
    pub categories: CategoryOverrides,
    #[serde(default, skip_serializing_if = "AccentOverrides::is_empty")]
    pub accents: AccentOverrides,
    #[serde(default, skip_serializing_if = "Measures::is_default")]
    pub measures: Measures,
    #[serde(default, skip_serializing_if = "ButtonLook::is_default")]
    pub buttons: ButtonLook,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryOverrides(pub [Option<Srgb>; 5]);

impl CategoryOverrides {
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }
}

/// An accent that a theme names itself, where the one derived from its seeds isn't the colour it
/// wants. High contrast keeps the derived one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccentOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<Srgb>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<Srgb>,
}

impl AccentOverrides {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn in_mode(&self, dark: bool, high_contrast: bool) -> Option<Srgb> {
        let named = if dark { self.dark } else { self.light };
        named.filter(|_| !high_contrast)
    }
}

pub fn gated_roles(
    palette: &Palette,
    overrides: &CategoryOverrides,
    accent: Option<Srgb>,
) -> GatedRoles {
    let mut roles = derive_gated_roles(palette);
    let grounds = grounds(palette);
    // Not on what the pointer is over, which would take a theme's own accent too far from itself.
    let accent = accent.unwrap_or(palette.primary);
    roles.accent = gate(accent, &grounds[..3], TEXT_FLOOR);
    roles.focus = gate(palette.tertiary, &grounds, MARK_FLOOR);
    roles.border_strong = gate(roles.border_strong, &grounds, MARK_FLOOR);
    for (slot, chosen) in roles.category.iter_mut().zip(overrides.0) {
        if let Some(color) = chosen {
            *slot = gate(color, &[palette.bg, palette.surface], MARK_FLOOR);
        }
    }
    roles
}

/// What words, edges and the ring of the focus stand on, raised surfaces too.
fn grounds(palette: &Palette) -> [Srgb; 4] {
    [
        palette.bg,
        palette.surface,
        palette.surface_2,
        palette.surface_hover,
    ]
}

/// `ink`, or else black or white where it is too close to the colour it stands on.
fn ink_on(ground: Srgb, ink: Srgb) -> Srgb {
    let [black, white] = [0x00, 0xFF].map(|part| Srgb::rgb(part, part, part));
    match tinct::contrast(ink, ground) >= TEXT_FLOOR {
        true => ink,
        false if tinct::contrast(black, ground) > tinct::contrast(white, ground) => black,
        false => white,
    }
}

impl Theme {
    pub fn new(id: impl Into<String>, name: impl Into<String>, seeds: Seeds) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            source: ThemeSource::default(),
            seeds,
            high_contrast: false,
            harmony: Harmony::default(),
            mode_sheets: BTreeMap::new(),
            typography: Typography::default(),
            categories: CategoryOverrides::default(),
            accents: AccentOverrides::default(),
            measures: Measures::default(),
            buttons: ButtonLook::default(),
        }
    }

    pub fn mode_sheet(&self, mode: &Mode) -> Option<&Vec<String>> {
        self.mode_sheets
            .get(&mode.as_key())
            .filter(|rules| !rules.is_empty())
    }

    fn own_accent(&self) -> Option<Srgb> {
        self.accents.in_mode(self.seeds.dark, self.high_contrast)
    }

    pub fn palette(&self) -> Palette {
        derive_palette(&self.seeds)
    }

    pub fn syntax_palette(&self) -> SyntaxPalette {
        derive_syntax_palette(&self.seeds)
    }

    pub fn design_tokens(&self) -> DtcgDocument {
        DtcgDocument {
            schema: DTCG_2025_10_SCHEMA.to_owned(),
            color: DtcgColorGroup::from_theme(self, self.palette()),
        }
    }

    pub fn design_tokens_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.design_tokens())
    }

    pub fn css_custom_properties(&self) -> String {
        format!(
            "{}{}{}{}",
            custom_properties(
                self.palette(),
                self.syntax_palette(),
                &self.categories,
                self.own_accent(),
            ),
            self.typography.css_custom_properties(),
            self.measures.css_custom_properties(),
            self.buttons.css_custom_properties()
        )
    }

    pub fn lagrange_palette_txt(&self) -> LagrangePaletteExport {
        LagrangePaletteExport::from_theme(self)
    }
}

fn published(palette: Palette) -> Palette {
    let gated = derive_gated_roles(&palette);
    Palette {
        text_dim: gate(palette.text_dim, &grounds(&palette), TEXT_FLOOR),
        on_primary: ink_on(palette.primary, palette.on_primary),
        on_secondary: ink_on(palette.secondary, palette.on_secondary),
        on_tertiary: ink_on(palette.tertiary, palette.on_tertiary),
        success: gated.success,
        danger: gated.danger,
        ..palette
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LagrangePaletteExport {
    pub text: String,
    pub diagnostics: Vec<LagrangePaletteDiagnostic>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LagrangePaletteMode {
    Dark,
    Light,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LagrangePaletteDiagnostic {
    CollapsedRole {
        source_role: &'static str,
        labels: Vec<&'static str>,
    },
    UnrepresentedRole {
        mode: LagrangePaletteMode,
        source_role: &'static str,
    },
    ReservedDefault {
        mode: LagrangePaletteMode,
        label: &'static str,
        value: &'static str,
    },
    AlphaDiscarded {
        mode: LagrangePaletteMode,
        label: &'static str,
        source_role: &'static str,
    },
    StockVersionIgnored {
        mode: LagrangePaletteMode,
        label: &'static str,
        version: &'static str,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct LagrangePaletteEntry {
    label: &'static str,
    role: Option<LagrangeSourceRole>,
    value: Srgb,
    default: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LagrangeSourceRole {
    Bg,
    Surface,
    Surface2,
    SurfaceHover,
    TextHeader,
    Text,
    TextDim,
    TextDisabled,
    Primary,
    OnPrimary,
    Secondary,
    OnSecondary,
    Tertiary,
    OnTertiary,
    Success,
    Danger,
}

impl LagrangeSourceRole {
    fn name(self) -> &'static str {
        match self {
            Self::Bg => "bg",
            Self::Surface => "surface",
            Self::Surface2 => "surface-2",
            Self::SurfaceHover => "surface-hover",
            Self::TextHeader => "text-header",
            Self::Text => "text",
            Self::TextDim => "text-dim",
            Self::TextDisabled => "text-disabled",
            Self::Primary => "primary",
            Self::OnPrimary => "on-primary",
            Self::Secondary => "secondary",
            Self::OnSecondary => "on-secondary",
            Self::Tertiary => "tertiary",
            Self::OnTertiary => "on-tertiary",
            Self::Success => "success",
            Self::Danger => "danger",
        }
    }
}

const ALL_PALETTE_ROLES: [LagrangeSourceRole; 16] = [
    LagrangeSourceRole::Bg,
    LagrangeSourceRole::Surface,
    LagrangeSourceRole::Surface2,
    LagrangeSourceRole::SurfaceHover,
    LagrangeSourceRole::TextHeader,
    LagrangeSourceRole::Text,
    LagrangeSourceRole::TextDim,
    LagrangeSourceRole::TextDisabled,
    LagrangeSourceRole::Primary,
    LagrangeSourceRole::OnPrimary,
    LagrangeSourceRole::Secondary,
    LagrangeSourceRole::OnSecondary,
    LagrangeSourceRole::Tertiary,
    LagrangeSourceRole::OnTertiary,
    LagrangeSourceRole::Success,
    LagrangeSourceRole::Danger,
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DtcgDocument {
    #[serde(rename = "$schema")]
    pub schema: String,
    pub color: DtcgColorGroup,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DtcgColorGroup {
    #[serde(rename = "$description")]
    pub description: String,
    #[serde(rename = "$extensions")]
    pub extensions: BTreeMap<String, DtcgProvenance>,
    pub paper: DtcgColorToken,
    pub ink: DtcgColorToken,
    pub bg: DtcgColorToken,
    pub surface: DtcgColorToken,
    #[serde(rename = "surface-2")]
    pub surface_2: DtcgColorToken,
    #[serde(rename = "surface-hover")]
    pub surface_hover: DtcgColorToken,
    #[serde(rename = "text-header")]
    pub text_header: DtcgColorToken,
    pub text: DtcgColorToken,
    #[serde(rename = "text-dim")]
    pub text_dim: DtcgColorToken,
    #[serde(rename = "text-disabled")]
    pub text_disabled: DtcgColorToken,
    pub primary: DtcgColorToken,
    #[serde(rename = "on-primary")]
    pub on_primary: DtcgColorToken,
    pub secondary: DtcgColorToken,
    #[serde(rename = "on-secondary")]
    pub on_secondary: DtcgColorToken,
    pub tertiary: DtcgColorToken,
    #[serde(rename = "on-tertiary")]
    pub on_tertiary: DtcgColorToken,
    pub success: DtcgColorToken,
    pub danger: DtcgColorToken,
    #[serde(default)]
    pub gated: DtcgGatedGroup,
    pub syntax: DtcgSyntaxGroup,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DtcgGatedGroup {
    #[serde(rename = "$description", default)]
    pub description: String,
    #[serde(flatten)]
    pub roles: BTreeMap<String, DtcgColorToken>,
}

impl DtcgGatedGroup {
    fn new(palette: Palette, categories: &CategoryOverrides, accent: Option<Srgb>) -> Self {
        Self {
            description: "Tinct-derived roles gated against bg and surface (derive_gated_roles): 4.5:1 for accent, 3:1 for focus, border-strong and category marks; border is decorative.".to_owned(),
            roles: gated_roles(&palette, categories, accent)
                .named()
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value.into()))
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DtcgSyntaxGroup {
    #[serde(rename = "$description")]
    pub description: String,
    #[serde(flatten)]
    pub roles: BTreeMap<String, DtcgColorToken>,
}

impl From<SyntaxPalette> for DtcgSyntaxGroup {
    fn from(palette: SyntaxPalette) -> Self {
        Self {
            description: "Tinct-derived syntax palette (derive_syntax_palette).".to_owned(),
            roles: SyntaxRole::ALL
                .into_iter()
                .map(|role| (role.name().to_owned(), palette.role(role).into()))
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DtcgColorToken {
    #[serde(rename = "$type")]
    pub token_type: DtcgTokenType,
    #[serde(rename = "$value")]
    pub value: DtcgColorValue,
}

impl From<Srgb> for DtcgColorToken {
    fn from(color: Srgb) -> Self {
        Self {
            token_type: DtcgTokenType::Color,
            value: color.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum DtcgTokenType {
    #[serde(rename = "color")]
    Color,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DtcgColorValue {
    #[serde(rename = "colorSpace")]
    pub color_space: String,
    pub components: [f64; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f64>,
    pub hex: String,
}

impl From<Srgb> for DtcgColorValue {
    fn from(color: Srgb) -> Self {
        Self {
            color_space: "srgb".to_owned(),
            components: [
                f64::from(color.r) / f64::from(u8::MAX),
                f64::from(color.g) / f64::from(u8::MAX),
                f64::from(color.b) / f64::from(u8::MAX),
            ],
            alpha: (color.a != u8::MAX).then(|| f64::from(color.a) / f64::from(u8::MAX)),
            hex: color_to_hex(color),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DtcgProvenance {
    pub theme: DtcgThemeSource,
    pub derivation: DtcgDerivation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DtcgThemeSource {
    pub name: String,
    pub seeds: Seeds,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DtcgDerivation {
    #[serde(rename = "crate")]
    pub crate_name: String,
    pub function: String,
    pub profile: String,
}

#[derive(Clone, Copy)]
struct ColorRole {
    name: &'static str,
    value: Srgb,
}

#[path = "lagrange.rs"]
mod lagrange;

use lagrange::srgb_luma;

#[path = "css.rs"]
mod css;

use css::custom_properties;

#[path = "dtcg.rs"]
mod dtcg;
