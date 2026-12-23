pub mod mirror;
#[cfg(feature = "portable")]
pub mod portable;

#[cfg(any(target_arch = "wasm32", test))]
mod field_text;
#[cfg(any(target_arch = "wasm32", test))]
mod lifetime;
#[cfg(target_arch = "wasm32")]
pub use lifetime::{MountLifetime, MountPhase, MountStatus, stopped_by_panic};

#[cfg(any(target_arch = "wasm32", test))]
mod menu;

#[cfg(any(target_arch = "wasm32", test))]
fn wheel_delta_pixels(x: f64, y: f64, mode: u32, line_px: f32, page_px: f32) -> (f32, f32) {
    let scale = match mode {
        1 => line_px,
        2 => page_px,
        _ => 1.0,
    };
    (x as f32 * scale, y as f32 * scale)
}

#[cfg(test)]
mod wheel_tests {
    use super::wheel_delta_pixels;

    #[test]
    fn browser_direction_and_units_match_host_scroll_offsets() {
        assert_eq!(wheel_delta_pixels(5.0, 40.0, 0, 20.0, 300.0), (5.0, 40.0));
        assert_eq!(
            wheel_delta_pixels(-5.0, -40.0, 0, 20.0, 300.0),
            (-5.0, -40.0)
        );
        assert_eq!(wheel_delta_pixels(1.0, 2.0, 1, 20.0, 300.0), (20.0, 40.0));
        assert_eq!(
            wheel_delta_pixels(-1.0, -2.0, 2, 20.0, 300.0),
            (-300.0, -600.0)
        );
    }
}

#[cfg(target_arch = "wasm32")]
mod a11y;
#[cfg(target_arch = "wasm32")]
mod capture;
#[cfg(target_arch = "wasm32")]
mod events;
#[cfg(target_arch = "wasm32")]
mod files;
#[cfg(target_arch = "wasm32")]
mod input;
#[cfg(target_arch = "wasm32")]
mod lane;
#[cfg(target_arch = "wasm32")]
mod mount;
#[cfg(target_arch = "wasm32")]
pub mod presentation;
#[cfg(target_arch = "wasm32")]
mod recovery;
#[cfg(target_arch = "wasm32")]
mod start;
#[cfg(target_arch = "wasm32")]
mod surface;
#[cfg(target_arch = "wasm32")]
mod viewport;
#[cfg(target_arch = "wasm32")]
pub use viewport::WebViewport;

#[cfg(target_arch = "wasm32")]
pub use a11y::DomAccessibility;
#[cfg(target_arch = "wasm32")]
pub use capture::{PendingFrame, capture_into};
#[cfg(target_arch = "wasm32")]
pub use files::WebFileChooser;
#[cfg(target_arch = "wasm32")]
pub use input::{
    CompositionKind, composition_from_dom, key_press_from_dom, modifiers_from_dom,
    wheel_delta_from_dom,
};
#[cfg(target_arch = "wasm32")]
pub use lane::WebCapture;
#[cfg(target_arch = "wasm32")]
pub use mount::{
    Mounted, mount, mount_with_core_future_and_lifetime, mount_with_lifetime,
    mount_with_render_core, mount_with_render_core_and_lifetime, mount_with_webgpu_factory,
};
#[cfg(target_arch = "wasm32")]
pub use start::run_static_constructors_once;
#[cfg(target_arch = "wasm32")]
pub use surface::{WebSurface, WebWindow};

pub const WHEEL_LINE_PX: f32 = 16.0;

pub const WHEEL_PAGE_PX: f32 = 400.0;
