#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacosCALayerPresentSmokeOutcome {
    pub width: u32,
    pub height: u32,
    pub frames_presented: u32,
    pub created_window: bool,
}

#[cfg(feature = "macos-present")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacosCALayerPresentSmokeConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub declare_subsurface: bool,
}

#[cfg(feature = "macos-present")]
impl Default for MacosCALayerPresentSmokeConfig {
    fn default() -> Self {
        Self {
            title: "pelt — macos-calayer present smoke".into(),
            width: 800,
            height: 600,
            frames: 60,
            declare_subsurface: false,
        }
    }
}

#[cfg(feature = "macos-present")]
pub fn run_macos_calayer_present_smoke(
    config: MacosCALayerPresentSmokeConfig,
) -> Result<MacosCALayerPresentSmokeOutcome, String> {
    #[cfg(not(target_vendor = "apple"))]
    {
        let _ = config;
        return Err("macos-present requires target_vendor = \"apple\"".into());
    }

    #[cfg(target_vendor = "apple")]
    {
        let mut event_loop = winit::event_loop::EventLoop::new()
            .map_err(|error| format!("could not create event loop: {error}"))?;
        let mut app = MacosCALayerPresentApp::new(config);
        event_loop
            .run_on_demand_ext()
            .ok_or_else(|| "this platform has no run-on-demand event loop".to_string())?
            .run_app_on_demand(&mut app)
            .map_err(|error| format!("present-smoke event loop failed: {error}"))?;
        if let Some(error) = app.error.take() {
            return Err(error);
        }
        Ok(app.outcome())
    }
}

#[cfg(all(feature = "macos-present", target_vendor = "apple"))]
struct MacosCALayerPresentApp {
    config: MacosCALayerPresentSmokeConfig,
    window: Option<Box<dyn winit::window::Window>>,
    window_id: Option<winit::window::WindowId>,
    state: Option<MacosPresentState>,
    frames_presented: u32,
    error: Option<String>,
}

#[cfg(all(feature = "macos-present", target_vendor = "apple"))]
struct MacosPresentState {
    renderer: netrender::Renderer,
    compositor: Box<dyn paint::PaintCompositor>,
}

#[cfg(all(feature = "macos-present", target_vendor = "apple"))]
fn build_metal_handles() -> Result<netrender::WgpuHandles, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::METAL,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        backend_options: wgpu::BackendOptions::default(),
        display: None,
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|err| format!("request_adapter: {err}"))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("pelt macos-present device"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits {
            max_inter_stage_shader_variables: 28,
            ..Default::default()
        },
        ..Default::default()
    }))
    .map_err(|err| format!("request_device: {err}"))?;
    Ok(netrender::WgpuHandles {
        instance,
        adapter,
        device,
        queue,
    })
}

#[cfg(all(feature = "macos-present", target_vendor = "apple"))]
impl MacosCALayerPresentApp {
    fn new(config: MacosCALayerPresentSmokeConfig) -> Self {
        Self {
            config,
            window: None,
            window_id: None,
            state: None,
            frames_presented: 0,
            error: None,
        }
    }

    fn outcome(&self) -> MacosCALayerPresentSmokeOutcome {
        MacosCALayerPresentSmokeOutcome {
            width: self.config.width,
            height: self.config.height,
            frames_presented: self.frames_presented,
            created_window: self.window_id.is_some(),
        }
    }

    fn fail(&mut self, event_loop: &dyn winit::event_loop::ActiveEventLoop, message: String) {
        self.error = Some(message);
        event_loop.exit();
    }
}

#[cfg(all(feature = "macos-present", target_vendor = "apple"))]
impl winit::application::ApplicationHandler for MacosCALayerPresentApp {
    fn can_create_surfaces(&mut self, event_loop: &dyn winit::event_loop::ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attributes = winit::window::WindowAttributes::default()
            .with_title(self.config.title.clone())
            .with_surface_size(winit::dpi::LogicalSize::new(
                self.config.width as f64,
                self.config.height as f64,
            ));
        let window = match event_loop.create_window(attributes) {
            Ok(w) => w,
            Err(err) => return self.fail(event_loop, format!("create_window: {err}")),
        };
        self.window_id = Some(window.id());

        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        let display_handle = match window.display_handle() {
            Ok(h) => h.as_raw(),
            Err(err) => return self.fail(event_loop, format!("display_handle: {err}")),
        };
        let window_handle = match window.window_handle() {
            Ok(h) => h.as_raw(),
            Err(err) => return self.fail(event_loop, format!("window_handle: {err}")),
        };

        let handles = match build_metal_handles() {
            Ok(h) => h,
            Err(err) => return self.fail(event_loop, format!("wgpu Metal boot: {err}")),
        };
        let device = handles.device.clone();
        let queue = handles.queue.clone();
        let renderer = match netrender::create_netrender_instance(
            handles,
            netrender::NetrenderOptions {
                tile_cache_size: Some(64),
                enable_vello: true,
                ..Default::default()
            },
        ) {
            Ok(r) => r,
            Err(err) => {
                return self.fail(event_loop, format!("create_netrender_instance: {err:?}"));
            },
        };

        let host = paint::HostWgpuContext::new(device, queue);
        let compositor =
            match paint::default_compositor_for_window(host, display_handle, window_handle) {
                Ok(c) => c,
                Err(err) => {
                    return self.fail(event_loop, format!("default_compositor_for_window: {err}"));
                },
            };
        if compositor.presentation_route() != paint::PresentationRoute::Display {
            return self.fail(
                event_loop,
                "CALayer factory selected capture instead of display".into(),
            );
        }

        self.state = Some(MacosPresentState {
            renderer,
            compositor,
        });

        window.request_redraw();
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &dyn winit::event_loop::ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        if Some(window_id) != self.window_id {
            return;
        }

        match event {
            winit::event::WindowEvent::CloseRequested => event_loop.exit(),
            winit::event::WindowEvent::SurfaceResized(_) => {
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            },
            winit::event::WindowEvent::RedrawRequested => {
                let Some(state) = self.state.as_mut() else {
                    return;
                };
                let Some(window) = self.window.as_ref() else {
                    return;
                };

                if self.config.frames > 0 && self.frames_presented >= self.config.frames {
                    return;
                }

                let inner = window.surface_size();
                let backing_w = inner.width.max(1);
                let backing_h = inner.height.max(1);
                let mut scene = netrender::Scene::new(backing_w, backing_h);
                scene.push_rect(
                    0.0,
                    0.0,
                    backing_w as f32,
                    backing_h as f32,
                    [1.0, 0.0, 0.0, 1.0],
                );
                if self.config.declare_subsurface {
                    let half_w = backing_w as f32 / 2.0;
                    let half_h = backing_h as f32 / 2.0;
                    scene.push_rect(0.0, 0.0, half_w, half_h, [0.0, 1.0, 0.0, 1.0]);
                    let mut surface = netrender::CompositorSurface::new(
                        netrender::SurfaceKey(1),
                        [0.0, 0.0, half_w, half_h],
                    );
                    surface.opacity = 0.5;
                    scene.declare_compositor_surface(surface);
                }

                let pc: &mut dyn paint::PaintCompositor = &mut *state.compositor;
                let _ = pc.take_presentation_outcome();
                state.renderer.render_with_compositor(
                    &scene,
                    wgpu::TextureFormat::Rgba8Unorm,
                    pc,
                    netrender::peniko::Color::new([0.0, 0.0, 0.0, 0.0]),
                );

                let outcome = pc.take_presentation_outcome();
                if !matches!(outcome, Some(paint::PresentationOutcome::DisplayHandoff)) {
                    return self.fail(
                        event_loop,
                        format!("CALayer display handoff failed: {outcome:?}"),
                    );
                }

                self.frames_presented += 1;

                if self.config.frames > 0 && self.frames_presented >= self.config.frames {
                    event_loop.exit();
                } else if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            },
            _ => {},
        }
    }
}
