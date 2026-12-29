mod appearance;
mod appearance_measures;
#[cfg(feature = "livery")]
mod appearance_controls;
#[cfg(feature = "livery")]
mod appearance_preferences;
#[cfg(feature = "livery")]
pub use appearance_preferences::{PreferenceStore, preference_store_path};
#[cfg(feature = "livery")]
mod appearance_tokens;
#[cfg(feature = "livery")]
pub use appearance_tokens::{
    TOKEN_STORE_FILE, TokenOverrideFile, token_references, token_sheets, token_store_path,
};
#[cfg(feature = "livery")]
mod appearance_editor;
#[cfg(feature = "livery")]
pub use appearance::{
    default_appearance_store_path, default_theme_library_path, load_appearance_store,
};
#[cfg(all(feature = "livery", target_os = "windows"))]
mod dx12_surface;
#[cfg(feature = "livery")]
mod frisket_surface;
#[cfg(all(target_os = "macos", feature = "macos-present"))]
#[cfg(feature = "livery")]
mod macos_surface;
#[cfg(all(target_os = "macos", feature = "macos-present"))]
#[cfg(feature = "livery")]
pub use macos_surface::OpaqueIOSurfaceFrame;
#[cfg(feature = "gemini")]
mod document_viewer;
#[cfg(feature = "gemini")]
pub use document_viewer::{DocumentHost, run_document_viewer};
mod profile;
#[cfg(feature = "present")]
mod receipt_capture;
#[cfg(all(feature = "livery", target_os = "windows"))]
mod scrying_receipt;
mod static_viewer;
#[cfg(feature = "livery")]
mod workspace_viewer;

pub(crate) fn url_host(url: &str) -> Option<&str> {
    let authority = url.split_once("://")?.1.split(['/', '\\']).next()?;
    let authority = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = if authority.starts_with('[') {
        authority.split_inclusive(']').next().unwrap_or(authority)
    } else {
        authority
            .split_once(':')
            .map_or(authority, |(host, _)| host)
    };
    (!host.is_empty()).then_some(host)
}

#[cfg(any(feature = "scripted", feature = "smolweb"))]
pub(crate) mod href {
    pub use genet_documents::resolve_href;
}

#[cfg(feature = "smolweb")]
mod smolweb_glue;
#[cfg(feature = "smolweb")]
pub use mere_document_lanes::SmolwebDocument;
#[cfg(feature = "smolweb")]
pub use mere_document_lanes::{SmolwebPalette, SmolwebTheme};
#[cfg(feature = "smolweb")]
pub use smolweb_glue::{run_smolweb_receipt, run_smolweb_viewer};

#[cfg(feature = "scripted")]
mod scripted;

#[cfg(all(feature = "present", feature = "scripted"))]
mod scripted_viewer;

#[cfg(feature = "macos-present")]
mod smoke_macos;
#[cfg(feature = "netrender")]
mod smoke_netrender;
#[cfg(feature = "linux-present")]
mod smoke_wayland;
#[cfg(feature = "netrender")]
mod smoke_webgl;
#[cfg(feature = "windows-present")]
mod smoke_windows;

pub use appearance::{
    APPEARANCE_REFERENCE, AppearanceSettingsProvider, AppearanceTheme, CHROME_THEME_SETTING,
};
#[cfg(any(feature = "scripted", feature = "smolweb"))]
pub use href::resolve_href;
pub use pelt_core::{
    PeltClock, PeltController, PeltControllerConfig, PeltDocumentState, PeltHostEffect,
};
pub use profile::{DesktopHostProfile, WindowingMode};
#[cfg(feature = "macos-present")]
pub use smoke_macos::{
    MacosCALayerPresentSmokeConfig, MacosCALayerPresentSmokeOutcome,
    run_macos_calayer_present_smoke,
};
#[cfg(feature = "netrender")]
pub use smoke_netrender::{NetrenderSmokeOutcome, run_netrender_smoke};
#[cfg(feature = "linux-present")]
pub use smoke_wayland::{
    WaylandPresentSmokeConfig, WaylandPresentSmokeOutcome, run_wayland_subsurface_present_smoke,
};
#[cfg(feature = "netrender")]
pub use smoke_webgl::{WebGlWgpuSmokeOutcome, run_webgl_wgpu_smoke};
#[cfg(feature = "windows-present")]
pub use smoke_windows::{
    WindowsDxgiPresentSmokeConfig, WindowsDxgiPresentSmokeOutcome, run_windows_dxgi_present_smoke,
};
#[cfg(feature = "livery")]
pub use static_viewer::run_livery_viewer;
#[cfg(feature = "reader")]
pub use static_viewer::run_reader_viewer;
pub use static_viewer::{
    ProductReceipt, ProductReceiptOutcome, StaticProductReceipt, StaticProductReceiptOutcome,
    StaticViewerConfig, StaticViewerOutcome, run_static_viewer,
};
pub use tabard::theme::choice::{
    FileThemeChoiceStore, InMemoryThemeChoiceStore, ThemeChoice, ThemeChoiceStore,
};
#[cfg(feature = "livery")]
pub use workspace_viewer::{
    WorkspaceReceipt, WorkspaceReceiptOutcome, WorkspaceViewerConfig, WorkspaceViewerOutcome,
    run_livery_workspace_viewer,
};
#[cfg(feature = "scripted")]
pub use scripted::{ScriptResourceFetcher, ScriptedDocument, ScriptedEngine};
#[cfg(feature = "scripted")]
pub use script_runtime_api::CookieProvider;
#[cfg(feature = "scripted")]
pub use gather::{Article, Block as ArticleBlock, Heading, Inline, Link, Metadata, PageExtract};
#[cfg(all(feature = "present", feature = "scripted"))]
pub use scripted_viewer::run_scripted_viewer;
