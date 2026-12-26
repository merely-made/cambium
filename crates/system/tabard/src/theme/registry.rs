use std::collections::HashMap;

pub use tinct::Srgb;

use crate::Theme;
use crate::theme::chrome::ChromeTheme;
use crate::theme::data::ThemeData;
use crate::theme::edge_style::{
    EdgeAccessibilityMode, ThemeAccessibilitySupport, ThemeContract, ThemeEdgeTokens,
    validate_theme_edge_tokens,
};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GraphNodeChromeTheme {
    pub workspace_badge_background: Srgb,
    pub workspace_badge_text: Srgb,
    pub semantic_badge_background: Srgb,
    pub semantic_badge_text: Srgb,
    pub semantic_badge_overflow_background: Srgb,
    pub semantic_badge_orbit_background: Srgb,
    pub pinned_fill: Srgb,
    pub pinned_stroke: Srgb,
    pub clip_ring: Srgb,
    pub default_stroke: Srgb,
}

impl Default for GraphNodeChromeTheme {
    fn default() -> Self {
        Self {
            workspace_badge_background: Srgb::rgba(20, 30, 46, 224),
            workspace_badge_text: Srgb::gray(245),
            semantic_badge_background: Srgb::rgba(34, 44, 64, 224),
            semantic_badge_text: Srgb::gray(245),
            semantic_badge_overflow_background: Srgb::rgba(24, 24, 24, 216),
            semantic_badge_orbit_background: Srgb::rgba(20, 28, 42, 230),
            pinned_fill: Srgb::WHITE,
            pinned_stroke: Srgb::gray(40),
            clip_ring: Srgb::rgb(170, 210, 255),
            default_stroke: Srgb::gray(90),
        }
    }
}

pub const THEME_ID_DEFAULT: &str = "theme:default";
pub const THEME_ID_LIGHT: &str = "theme:light";
pub const THEME_ID_DARK: &str = "theme:dark";
pub const THEME_ID_HIGH_CONTRAST: &str = "theme:high_contrast";
pub const THEME_ID_MERELY: &str = "theme:merely";
pub const THEME_ID_GRAPHSHELL_NIGHT: &str = "theme:graphshell_night";

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ThemeTokenSet {
    pub theme_id: String,
    pub display_name: String,
    pub theme_data: ThemeData,
    pub accessibility: ThemeAccessibilitySupport,
    pub theme_contract: ThemeContract,
    pub edge_tokens: ThemeEdgeTokens,
    pub command_notice: Srgb,
    pub radial_disabled_text: Srgb,
    pub radial_hub_fill: Srgb,
    pub radial_hub_stroke: Srgb,
    pub radial_hub_text: Srgb,
    pub radial_domain_active_fill: Srgb,
    pub radial_domain_idle_fill: Srgb,
    pub radial_command_active_fill: Srgb,
    pub radial_command_hover_fill: Srgb,
    pub radial_command_disabled_fill: Srgb,
    pub radial_command_text: Srgb,
    pub radial_chrome_text: Srgb,
    pub radial_warning_text: Srgb,
    pub hover_label_background: Srgb,
    pub hover_label_stroke: Srgb,
    pub hover_label_text: Srgb,
    pub graph_node_search_match: Srgb,
    pub graph_node_search_match_active: Srgb,
    pub graph_node_hover: Srgb,
    pub graph_node_selection: Srgb,
    pub graph_node_focus_ring: Srgb,
    pub graph_node_hover_ring: Srgb,
    pub graph_node_chrome: GraphNodeChromeTheme,
    pub chrome: ChromeTheme,
    pub status_success: Srgb,
    pub status_warning: Srgb,
    pub status_error: Srgb,
    pub status_neutral: Srgb,
    pub workbench_panel_background: Srgb,
    pub selection_highlight_background: Srgb,
    pub selection_highlight_text: Srgb,
    pub selection_highlight_stroke: Srgb,
    pub semantic_origin_manual: Srgb,
    pub semantic_origin_semantic: Srgb,
    pub semantic_origin_anchor: Srgb,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeCapability {
    pub requested_id: String,
    pub resolved_id: String,
    pub matched: bool,
    pub fallback_used: bool,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeResolution {
    pub requested_id: String,
    pub resolved_id: String,
    pub matched: bool,
    pub fallback_used: bool,
    pub tokens: ThemeTokenSet,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Light,
    Dark,
    HcLight,
    HcDark,
    Custom(String),
}

impl Mode {
    pub fn dark(&self) -> bool {
        matches!(self, Mode::Dark | Mode::HcDark | Mode::Custom(_))
    }

    pub fn high_contrast(&self) -> bool {
        matches!(self, Mode::HcLight | Mode::HcDark)
    }

    pub fn profile(&self) -> tinct::ModeProfile {
        tinct::ModeProfile {
            dark: self.dark(),
            high_contrast: self.high_contrast(),
        }
    }

    pub fn from_flags(dark: bool, high_contrast: bool) -> Self {
        match (dark, high_contrast) {
            (false, false) => Mode::Light,
            (true, false) => Mode::Dark,
            (false, true) => Mode::HcLight,
            (true, true) => Mode::HcDark,
        }
    }

    /// The mode in light or dark. A custom mode is only what its author wrote.
    pub fn in_scheme(self, dark: bool) -> Self {
        match self {
            Mode::Custom(_) => self,
            mode => Self::from_flags(dark, mode.high_contrast()),
        }
    }

    /// The mode with more contrast, where there is one.
    pub fn with_high_contrast(self) -> Self {
        match self {
            Mode::Light => Mode::HcLight,
            Mode::Dark => Mode::HcDark,
            other => other,
        }
    }

    pub fn as_key(&self) -> String {
        match self {
            Mode::Light => "light".to_string(),
            Mode::Dark => "dark".to_string(),
            Mode::HcLight => "hc_light".to_string(),
            Mode::HcDark => "hc_dark".to_string(),
            Mode::Custom(id) => format!("custom:{id}"),
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "light" => Some(Mode::Light),
            "dark" => Some(Mode::Dark),
            "hc_light" => Some(Mode::HcLight),
            "hc_dark" => Some(Mode::HcDark),
            _ => key
                .strip_prefix("custom:")
                .map(|id| Mode::Custom(id.to_string())),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Mode::Light => "Light".to_string(),
            Mode::Dark => "Dark".to_string(),
            Mode::HcLight => "High contrast light".to_string(),
            Mode::HcDark => "High contrast dark".to_string(),
            Mode::Custom(id) => format!("Custom ({id})"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ThemeSource {
    BuiltIn,
    #[default]
    User,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Harmony {
    #[default]
    Custom,
    Locked {
        secondary_deg: f32,
        tertiary_deg: f32,
    },
}

#[derive(Clone, PartialEq)]
pub struct ThemeRegistry {
    themes: HashMap<String, ThemeTokenSet>,
    defs: HashMap<String, Theme>,
    order: Vec<String>,
    active: String,
    fallback_id: String,
}

impl Default for ThemeRegistry {
    fn default() -> Self {
        let mut registry = Self {
            themes: HashMap::new(),
            defs: HashMap::new(),
            order: Vec::new(),
            active: THEME_ID_DEFAULT.to_string(),
            fallback_id: THEME_ID_DEFAULT.to_string(),
        };
        for def in crate::theme::seed::builtin_defs() {
            let id = def.id.clone();
            registry
                .insert_def(def)
                .unwrap_or_else(|e| panic!("built-in theme {id} must be valid: {e}"));
        }
        registry
    }
}

impl ThemeRegistry {
    fn insert_def(&mut self, def: Theme) -> Result<(), String> {
        let tokens = crate::theme::seed::derive_from_def(&def);
        validate_theme_tokens(&tokens)?;
        let key = def.id.trim().to_ascii_lowercase();
        if !self.defs.contains_key(&key) {
            self.order.push(key.clone());
        }
        self.themes.insert(key.clone(), tokens);
        self.defs.insert(key, def);
        Ok(())
    }

    pub fn add_user_theme(&mut self, mut def: Theme) -> Result<(), String> {
        def.typography.validate()?;
        def.source = ThemeSource::User;
        self.insert_def(def)
    }

    pub fn remove_user_theme(&mut self, theme_id: &str) -> bool {
        let key = theme_id.trim().to_ascii_lowercase();
        if key == self.fallback_id {
            return false;
        }
        if !matches!(
            self.defs.get(&key).map(|d| d.source),
            Some(ThemeSource::User)
        ) {
            return false;
        }
        self.defs.remove(&key);
        self.themes.remove(&key);
        self.order.retain(|k| k != &key);
        true
    }

    pub fn rename_user_theme(&mut self, theme_id: &str, name: &str) -> bool {
        let key = theme_id.trim().to_ascii_lowercase();
        match self.defs.get_mut(&key) {
            Some(d) if d.source == ThemeSource::User => {
                d.name = name.to_string();
                if let Some(tokens) = self.themes.get_mut(&key) {
                    tokens.display_name = name.to_string();
                }
                true
            },
            _ => false,
        }
    }

    pub fn fork(&mut self, source_id: &str, new_id: &str, new_name: &str) -> Option<Theme> {
        let src = self
            .defs
            .get(&source_id.trim().to_ascii_lowercase())?
            .clone();
        let new_key = new_id.trim().to_ascii_lowercase();
        if self.defs.contains_key(&new_key) {
            return None;
        }
        let def = Theme {
            id: new_id.to_string(),
            name: new_name.to_string(),
            source: ThemeSource::User,
            seeds: src.seeds,
            high_contrast: src.high_contrast,
            harmony: src.harmony,
            mode_sheets: src.mode_sheets,
            typography: src.typography,
            categories: src.categories,
            accents: src.accents,
            measures: src.measures,
            buttons: src.buttons,
        };
        self.add_user_theme(def.clone()).ok()?;
        Some(def)
    }

    pub fn list(&self) -> Vec<&Theme> {
        self.order.iter().filter_map(|k| self.defs.get(k)).collect()
    }

    pub fn theme_def(&self, theme_id: &str) -> Option<&Theme> {
        self.defs.get(&theme_id.trim().to_ascii_lowercase())
    }

    pub fn resolve_theme(&self, theme_id: Option<&str>) -> ThemeResolution {
        let requested = theme_id
            .unwrap_or(self.active.as_str())
            .trim()
            .to_ascii_lowercase();
        let fallback = self
            .themes
            .get(&self.fallback_id)
            .cloned()
            .unwrap_or_else(crate::theme::seed::default_token_set);

        if requested.is_empty() {
            return ThemeResolution {
                requested_id: requested,
                resolved_id: self.fallback_id.clone(),
                matched: false,
                fallback_used: true,
                tokens: fallback,
            };
        }

        if let Some(tokens) = self.themes.get(&requested).cloned() {
            return ThemeResolution {
                requested_id: requested.clone(),
                resolved_id: requested,
                matched: true,
                fallback_used: false,
                tokens,
            };
        }

        ThemeResolution {
            requested_id: requested,
            resolved_id: self.fallback_id.clone(),
            matched: false,
            fallback_used: true,
            tokens: fallback,
        }
    }

    pub fn describe_theme(&self, theme_id: Option<&str>) -> ThemeCapability {
        let resolution = self.resolve_theme(theme_id);
        ThemeCapability {
            requested_id: resolution.requested_id,
            resolved_id: resolution.resolved_id,
            matched: resolution.matched,
            fallback_used: resolution.fallback_used,
            display_name: resolution.tokens.display_name,
        }
    }

    pub fn mode_tokens(&self, theme_id: &str, mode: &Mode) -> Option<ThemeTokenSet> {
        self.theme_def(theme_id)
            .map(|def| crate::theme::seed::derive_from_def_for_mode(def, mode))
    }

    pub fn set_active_theme(&mut self, theme_id: &str) -> ThemeResolution {
        let resolution = self.resolve_theme(Some(theme_id));
        self.active = resolution.resolved_id.clone();
        resolution
    }

    pub fn active_theme(&self) -> ThemeResolution {
        self.resolve_theme(None)
    }
}

pub fn toggle_user_theme_mode(def: &mut Theme) -> bool {
    if def.source != ThemeSource::User {
        return false;
    }
    def.seeds.dark = !def.seeds.dark;
    true
}

pub fn set_user_theme_seed_channel(
    def: &mut Theme,
    seed: &str,
    channel: char,
    fraction: f64,
) -> bool {
    if def.source != ThemeSource::User {
        return false;
    }
    let target = match seed {
        "primary" => &mut def.seeds.primary,
        "secondary" => &mut def.seeds.secondary,
        "tertiary" => &mut def.seeds.tertiary,
        "neutral" => &mut def.seeds.neutral,
        _ => return false,
    };
    let (mut h, mut s, mut l) = tinct::color_to_hsl(*target);
    let f = fraction.clamp(0.0, 1.0);
    match channel {
        'h' => h = (f * 360.0).rem_euclid(360.0),
        's' => s = f,
        'l' => l = f,
        _ => return false,
    }
    *target = tinct::color_from_hsl(h, s, l);
    true
}

pub fn set_user_theme_harmony(def: &mut Theme, key: &str) -> bool {
    use tinct::oklch::Oklch;

    if def.source != ThemeSource::User {
        return false;
    }
    let base_h = Oklch::from_srgb(def.seeds.primary).h;
    let gap = |c| {
        (Oklch::from_srgb(c).h - base_h)
            .to_degrees()
            .rem_euclid(360.0) as f32
    };
    def.harmony = match key {
        "custom" => Harmony::Custom,
        "lock" => Harmony::Locked {
            secondary_deg: gap(def.seeds.secondary),
            tertiary_deg: gap(def.seeds.tertiary),
        },
        "triadic" => Harmony::Locked {
            secondary_deg: 120.0,
            tertiary_deg: 240.0,
        },
        "analogous" => Harmony::Locked {
            secondary_deg: 30.0,
            tertiary_deg: -30.0,
        },
        "complementary" => Harmony::Locked {
            secondary_deg: 180.0,
            tertiary_deg: 150.0,
        },
        "mono" => Harmony::Locked {
            secondary_deg: 0.0,
            tertiary_deg: 0.0,
        },
        _ => return false,
    };
    true
}

#[cfg(test)]
mod tests;

#[path = "registry/validation.rs"]
mod validation;

use validation::validate_theme_tokens;

use validation::contrast_ratio;

use validation::relative_luminance;
