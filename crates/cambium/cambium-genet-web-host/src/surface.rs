use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cambium_rootstock::{HostWindow, Preferences, Surface};
use genet_render_host::{RenderCore, WindowSurface};
use netrender::NetrenderOptions;
use web_sys::HtmlCanvasElement;

pub struct WebSurface {
    core: Arc<RenderCore>,
    surface: WindowSurface,
}

impl WebSurface {
    pub async fn boot(
        canvas: HtmlCanvasElement,
        width: u32,
        height: u32,
        options: NetrenderOptions,
    ) -> Result<Self, String> {
        let core = Arc::new(RenderCore::boot_async(options).await?);
        Self::from_core(canvas, core, width, height)
    }

    pub fn from_core(
        canvas: HtmlCanvasElement,
        core: Arc<RenderCore>,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let surface = core.create_surface(
            wgpu::SurfaceTarget::Canvas(canvas),
            width.max(1),
            height.max(1),
        )?;
        Ok(Self { core, surface })
    }

    pub fn shared_core(&self) -> Arc<RenderCore> {
        self.core.clone()
    }
}

impl Surface for WebSurface {
    fn core(&self) -> &RenderCore {
        &self.core
    }

    fn format(&self) -> wgpu::TextureFormat {
        self.surface.format()
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.surface.resize(&self.core, width, height);
    }

    fn acquire(&self) -> Option<wgpu::SurfaceTexture> {
        self.surface.acquire(&self.core)
    }

    fn acquire_status(&self) -> genet_render_host::SurfaceAcquire {
        self.surface.acquire_status(&self.core)
    }
}

#[derive(Clone)]
pub struct WebWindow {
    canvas: HtmlCanvasElement,
    pending_frame: Arc<AtomicBool>,
}

impl WebWindow {
    pub fn new(canvas: HtmlCanvasElement) -> Self {
        Self {
            canvas,
            pending_frame: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn canvas(&self) -> &HtmlCanvasElement {
        &self.canvas
    }

    pub fn take_pending_frame(&self) -> bool {
        self.pending_frame.swap(false, Ordering::Relaxed)
    }

    pub fn pending_frame_flag(&self) -> Arc<AtomicBool> {
        self.pending_frame.clone()
    }

    pub fn physical_size(&self) -> (u32, u32) {
        self.inner_size()
    }
}

impl HostWindow for WebWindow {
    fn request_redraw(&self) {
        self.pending_frame.store(true, Ordering::Relaxed);
    }

    fn inner_size(&self) -> (u32, u32) {
        let rect = self.canvas.get_bounding_client_rect();
        let scale = self.scale_factor();
        (
            (rect.width() * scale).round().max(0.0) as u32,
            (rect.height() * scale).round().max(0.0) as u32,
        )
    }

    fn scale_factor(&self) -> f64 {
        web_sys::window()
            .map(|w| w.device_pixel_ratio())
            .filter(|r| *r > 0.0)
            .unwrap_or(1.0)
    }

    fn set_text_input(&self, _: Option<cambium_rootstock::TextPurpose>) {}

    fn set_ime_cursor_area(&self, _x: f64, _y: f64, _width: f64, _height: f64) {}

    fn system_preferences(&self) -> Option<Preferences> {
        Some(cambium_winit::preferences::of_the_system())
    }
}
