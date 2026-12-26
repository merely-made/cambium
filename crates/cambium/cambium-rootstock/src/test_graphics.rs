//! Renderers for tests, all on one graphics device.
use std::sync::OnceLock;

use genet_render_host::RenderCore;
use netrender::NetrenderOptions;

/// A renderer with a cache of its own. NVIDIA's Vulkan driver for Windows can wait for itself for
/// good while it makes a device, when another thread ends just then, and test threads end all the
/// time. So the tests make one device, and not one each. A test that destroys its device has to
/// boot its own.
pub(crate) fn render_core(tile_cache_size: u32) -> RenderCore {
    static FIRST: OnceLock<RenderCore> = OnceLock::new();
    let options = |tile_cache_size| NetrenderOptions {
        enable_vello: true,
        tile_cache_size: Some(tile_cache_size),
        ..Default::default()
    };
    let first = FIRST.get_or_init(|| {
        let first = RenderCore::boot(options(8));
        first.expect("tests that draw need a graphics adapter")
    });
    let handles = first.renderer().wgpu_device.core.clone();
    let core = RenderCore::from_wgpu_handles(handles, options(tile_cache_size));
    core.expect("the adapter has made one renderer already")
}
