#[cfg(all(feature = "native-host", not(target_arch = "wasm32")))]
pub mod native_host;

#[cfg(feature = "host-previews")]
pub mod preview_bindings;

mod app_look;
pub mod control_sheets;
pub mod fonts;
mod graph;
mod interchange;
mod preference_file;
mod reader;
mod state;
mod stylesheet;
mod surface;
mod typography;

pub use app_look::AppLook;
pub use interchange::{ExportArtifact, ExportFormat};
pub use preference_file::{PREFERENCE_FILE, read_preferences, write_preferences};
pub use reader::{READER_LEAF_KEY, ReaderSpecimen};
pub use state::{SeedRole, WorkshopState};
pub use stylesheet::{APPLICATION_SOURCE, PreviewScene, STYLESHEET_LEAF_KEY, StylesheetSpecimen};
pub use surface::{
    WORKSHOP_CODE_SAMPLE, WORKSHOP_CSS, WorkshopView, embedded_workshop_view, workshop_view,
    workshop_view_with_captions,
};

/// What a host's preferences ask of a theme.
pub fn system_look(preferences: cambium::preferences::Preferences) -> tabard::SystemLook {
    use cambium::preferences::{Motion, Scheme};
    tabard::SystemLook {
        high_contrast: preferences.contrast.is_high(),
        dark: preferences.scheme.map(|scheme| scheme == Scheme::Dark),
        reduced_motion: preferences.motion == Motion::Reduced,
    }
}

pub fn workshop_stylesheet() -> String {
    let registry = tabard::theme::registry::ThemeRegistry::default();
    let neutral = registry
        .theme_def(tabard::theme::registry::THEME_ID_DEFAULT)
        .expect("built-in frame theme")
        .palette_for_mode(&tabard::theme::registry::Mode::Light)
        .expect("built-in frame palette")
        .css_custom_properties();
    workshop_stylesheet_with_frame(&neutral)
}

pub fn workshop_stylesheet_with_frame(frame_stylesheet: &str) -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}",
        cambium::TITLE_BAR_CSS,
        cambium::GRAPH_CANVAS_SWATCH_CSS,
        cambium::SYNTAX_HIGHLIGHT_CSS,
        WORKSHOP_CSS,
        frame_stylesheet,
        cambium::INSTRUMENT_CSS,
        include_str!(concat!(env!("OUT_DIR"), "/instrument.css"))
    )
}

pub const GRAPH_LEAF_KEY: u64 = graph::GRAPH_LEAF_KEY;
