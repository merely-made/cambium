pub use tinct::Srgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChromeTheme {
    pub toolbar_bg: Srgb,
    pub control_bg: Srgb,
    pub control_text: Srgb,
    pub field_bg: Srgb,
    pub field_text: Srgb,
    pub panel_bg: Srgb,
    pub surface_bg: Srgb,
    pub body_text: Srgb,
    pub strong_text: Srgb,
    pub muted_text: Srgb,
    pub active_bg: Srgb,
    pub disabled_text: Srgb,
    pub disabled_bg: Srgb,
    pub menu_bg: Srgb,
    pub error_text: Srgb,
    pub error_bg: Srgb,
}

impl ChromeTheme {
    pub fn mere_dark() -> Self {
        Self {
            toolbar_bg: Srgb::rgb(28, 31, 38),
            control_bg: Srgb::rgb(44, 48, 58),
            control_text: Srgb::rgb(222, 226, 234),
            field_bg: Srgb::rgb(36, 39, 48),
            field_text: Srgb::rgb(232, 234, 240),
            panel_bg: Srgb::rgb(30, 33, 41),
            surface_bg: Srgb::rgb(34, 37, 46),
            body_text: Srgb::rgb(206, 210, 220),
            strong_text: Srgb::rgb(234, 238, 246),
            muted_text: Srgb::rgb(150, 156, 168),
            active_bg: Srgb::rgb(48, 58, 82),
            disabled_text: Srgb::rgb(108, 114, 126),
            disabled_bg: Srgb::rgb(34, 37, 45),
            menu_bg: Srgb::rgb(38, 42, 52),
            error_text: Srgb::rgb(240, 184, 184),
            error_bg: Srgb::rgb(50, 32, 32),
        }
    }

    pub fn mere_darker() -> Self {
        Self {
            toolbar_bg: Srgb::rgb(16, 18, 23),
            control_bg: Srgb::rgb(30, 34, 42),
            control_text: Srgb::rgb(222, 226, 234),
            field_bg: Srgb::rgb(22, 25, 31),
            field_text: Srgb::rgb(232, 234, 240),
            panel_bg: Srgb::rgb(15, 17, 22),
            surface_bg: Srgb::rgb(22, 25, 31),
            body_text: Srgb::rgb(202, 207, 217),
            strong_text: Srgb::rgb(234, 238, 246),
            muted_text: Srgb::rgb(140, 146, 158),
            active_bg: Srgb::rgb(40, 52, 76),
            disabled_text: Srgb::rgb(96, 102, 114),
            disabled_bg: Srgb::rgb(22, 25, 31),
            menu_bg: Srgb::rgb(26, 29, 36),
            error_text: Srgb::rgb(240, 184, 184),
            error_bg: Srgb::rgb(46, 28, 28),
        }
    }

    pub fn mere_light() -> Self {
        Self {
            toolbar_bg: Srgb::rgb(238, 240, 244),
            control_bg: Srgb::rgb(224, 228, 234),
            control_text: Srgb::rgb(32, 38, 48),
            field_bg: Srgb::rgb(250, 251, 253),
            field_text: Srgb::rgb(24, 28, 36),
            panel_bg: Srgb::rgb(244, 246, 250),
            surface_bg: Srgb::rgb(248, 250, 253),
            body_text: Srgb::rgb(60, 66, 78),
            strong_text: Srgb::rgb(24, 28, 36),
            muted_text: Srgb::rgb(118, 124, 136),
            active_bg: Srgb::rgb(200, 216, 244),
            disabled_text: Srgb::rgb(160, 166, 176),
            disabled_bg: Srgb::rgb(230, 232, 236),
            menu_bg: Srgb::rgb(236, 238, 243),
            error_text: Srgb::rgb(140, 32, 32),
            error_bg: Srgb::rgb(250, 228, 228),
        }
    }

    pub fn high_contrast() -> Self {
        Self {
            toolbar_bg: Srgb::rgb(0, 0, 0),
            control_bg: Srgb::rgb(0, 0, 0),
            control_text: Srgb::rgb(255, 255, 255),
            field_bg: Srgb::rgb(0, 0, 0),
            field_text: Srgb::rgb(255, 255, 255),
            panel_bg: Srgb::rgb(0, 0, 0),
            surface_bg: Srgb::rgb(0, 0, 0),
            body_text: Srgb::rgb(255, 255, 255),
            strong_text: Srgb::rgb(255, 255, 255),
            muted_text: Srgb::rgb(255, 255, 255),
            active_bg: Srgb::rgb(40, 40, 40),
            disabled_text: Srgb::rgb(160, 160, 160),
            disabled_bg: Srgb::rgb(0, 0, 0),
            menu_bg: Srgb::rgb(0, 0, 0),
            error_text: Srgb::rgb(255, 128, 128),
            error_bg: Srgb::rgb(40, 0, 0),
        }
    }
}

impl Default for ChromeTheme {
    fn default() -> Self {
        Self::mere_dark()
    }
}
