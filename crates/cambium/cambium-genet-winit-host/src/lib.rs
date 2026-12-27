use std::sync::Arc;

use cambium_winit_a11y::A11yHost;
use genet_render_host::{RenderCore, WindowSurface};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::ModifiersState;
use winit::window::{Window, WindowId};

use genet_scripted_dom::ScriptedDom;
use std::{cell::RefCell, rc::Rc};

mod caption_controls;
mod mere_button;
pub use mere_button::{mere_button, mere_button_action, open_mere_panel};
mod clipboard;
mod decorations;
mod files;
mod harness;
#[cfg(test)]
mod headed_tests;
mod key_admission;
#[cfg(not(target_arch = "wasm32"))]
mod native_diagnostics;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod placement;
mod redraw_turn;
mod scene_producer;
mod text_input;
mod windows;
#[cfg(target_os = "windows")]
mod windows_snap;
#[cfg(target_os = "windows")]
pub use windows_snap::SnapLayoutBridge;
#[cfg(target_os = "linux")]
mod x11_frame;

pub use cambium_rootstock::{
    AppCtx, AppFrameInsets, AppHook, AppPreferences, AppRegion, CaptureFn, CaptureFrame,
    CloseDisposition, CloseRequest, CloseRequestHook, Contrast, Direction, FocusedTextHook,
    FocusedTextSlot, Frame, FrameHook, FrameProfile, HOST_WHEEL_LINE_PX, Host, HostFont, HostHooks,
    HostImage, HostOptions, HostPointer, HostWake, HostWindow, IdlePolicy, Init, Key,
    KeyInterceptHook, KeyPress, Modifiers, Motion, NamedKey, PaintCaptureFn, PreferenceChoices,
    Preferences, PreparedPresentationObserver, RelayoutCause, RelayoutProfile, RelayoutWork,
    Runner, Scheme, ScrollAlign, ScrollAxis, ScrollIntoView, ScrollTarget, ScrollbarGeometry,
    Surface, VectorImage, VectorImageSource, WheelUnit, WindowCommand, WindowCommands, WindowFrame,
    WindowGeometry, WindowTree, ZOOM_LADDER, fit_zoom, ladder_step, read_frame,
};
pub use caption_controls::{
    CaptionLabels, caption_controls_for_frame, desktop_window, platform_caption_controls,
    platform_window_frame, window_caption_controls, window_caption_controls_with_state,
};
pub use clipboard::system_clipboard;
pub use files::{DialogFileChooser, choose_save_path, read_file};
pub use harness::{Harness, inert_hooks};
pub use scene_producer::SceneProducer;
pub use windows::{WindowHooks, WindowHost, WindowsInit, run_windows};

pub use cambium_rootstock::Instant;
use cambium_rootstock::meristem_bounds::RootView;
use cambium_rootstock::{Hook, HostState, HostTree, env_size};
pub use cambium_rootstock::{
    ProducedTexture, ProducerContext, ProducerError, ProducerFrameInfo, ProducerFrameStats,
    ProducerRegistrationError, ProducerRegistry, ResolvedAppearance, SourceAlpha, SourceEncoding,
    TextureProducer,
};
pub use decorations::{ClickCadence, frame_window_attributes};

fn frame_trace() -> bool {
    std::env::var_os("CAMBIUM_HOST_FRAME_TRACE").is_some_and(|value| value != "0")
}

#[cfg(target_os = "macos")]
fn trace_owned_macos_window(window: &dyn Window, stage: &str) {
    use objc2_app_kit::NSRunningApplication;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if !frame_trace() {
        return;
    }
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    let view: &objc2_app_kit::NSView = unsafe { handle.ns_view.cast().as_ref() };
    let Some(native) = view.window() else {
        return;
    };
    let app = NSRunningApplication::currentApplication();
    eprintln!(
        "[cambium-host] {stage} macos app_active={} app_hidden={} policy={:?} launched={} window_visible={} key={} can_key={} active_space={} occlusion={:?} frame={:?}",
        app.isActive(),
        app.isHidden(),
        app.activationPolicy(),
        app.isFinishedLaunching(),
        native.isVisible(),
        native.isKeyWindow(),
        native.canBecomeKeyWindow(),
        native.isOnActiveSpace(),
        native.occlusionState(),
        native.frame()
    );
}

fn perf_trace() -> bool {
    std::env::var_os("CAMBIUM_HOST_PERF_TRACE").is_some_and(|value| value != "0")
}

fn env_ui_zoom() -> Option<f32> {
    std::env::var("CAMBIUM_UI_ZOOM")
        .ok()?
        .parse::<f32>()
        .ok()
        .filter(|zoom| *zoom > 0.0)
}

fn usable_restored_geometry(
    geometry: Option<WindowGeometry>,
    monitors: &[(f64, f64, f64, f64)],
    size_overridden: bool,
) -> Option<WindowGeometry> {
    if size_overridden {
        return None;
    }
    geometry.filter(|geometry| geometry.is_reachable_on(monitors))
}

#[cfg(test)]
mod geometry_tests {
    use super::*;

    const PRIMARY: (f64, f64, f64, f64) = (0.0, 0.0, 1920.0, 1040.0);

    fn geometry(position: (f64, f64)) -> WindowGeometry {
        WindowGeometry {
            position,
            size: (900.0, 640.0),
            maximized: true,
        }
    }

    #[test]
    fn reachable_restored_geometry_is_used() {
        assert_eq!(
            usable_restored_geometry(Some(geometry((120.0, 80.0))), &[PRIMARY], false),
            Some(geometry((120.0, 80.0)))
        );
    }

    #[test]
    fn unreachable_restored_geometry_is_discarded() {
        assert_eq!(
            usable_restored_geometry(Some(geometry((2400.0, 80.0))), &[PRIMARY], false),
            None
        );
    }

    #[test]
    fn receipt_size_override_wins_over_restored_geometry() {
        assert_eq!(
            usable_restored_geometry(Some(geometry((120.0, 80.0))), &[PRIMARY], true),
            None
        );
    }
}

#[cfg(test)]
mod occlusion_tests;

#[derive(Clone)]
pub struct WinitWindow(pub Arc<dyn Window>);
impl HostWindow for WinitWindow {
    fn request_redraw(&self) {
        self.0.request_redraw();
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn placement_on_exit(&self, snapshot: WindowGeometry) -> WindowGeometry {
        placement::on_exit(self.0.as_ref()).unwrap_or(snapshot)
    }

    fn inner_size(&self) -> (u32, u32) {
        let size = self.0.surface_size();
        (size.width, size.height)
    }

    fn scale_factor(&self) -> f64 {
        self.0.scale_factor()
    }

    fn set_text_input(&self, purpose: Option<cambium_rootstock::TextPurpose>) {
        text_input::set(self.0.as_ref(), purpose);
    }

    fn set_ime_cursor_area(&self, x: f64, y: f64, width: f64, height: f64) {
        self.0.set_ime_cursor_area(
            winit::dpi::LogicalPosition::new(x, y).into(),
            winit::dpi::LogicalSize::new(width, height).into(),
        );
    }

    fn titlebar_insets(&self) -> cambium_rootstock::TitlebarInsets {
        crate::decorations::titlebar_insets(self.0.as_ref())
    }

    fn system_preferences(&self) -> Option<Preferences> {
        Some(cambium_winit::preferences::of_the_system())
    }
}
pub struct WinitSurface {
    core: Arc<RenderCore>,
    surface: WindowSurface,
}
impl Surface for WinitSurface {
    fn shared_core(&self) -> Option<Arc<RenderCore>> {
        Some(self.core.clone())
    }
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
fn named_from_winit(named: &winit::keyboard::NamedKey) -> NamedKey {
    use winit::keyboard::NamedKey as N;
    match named {
        N::Backspace => NamedKey::Backspace,
        N::Enter => NamedKey::Enter,
        N::Tab => NamedKey::Tab,
        N::Escape => NamedKey::Escape,
        N::ArrowLeft => NamedKey::ArrowLeft,
        N::ArrowRight => NamedKey::ArrowRight,
        N::ArrowUp => NamedKey::ArrowUp,
        N::ArrowDown => NamedKey::ArrowDown,
        N::Delete => NamedKey::Delete,
        N::Home => NamedKey::Home,
        N::End => NamedKey::End,
        N::F2 => NamedKey::F2,
        N::F10 => NamedKey::F10,
        N::ContextMenu => NamedKey::ContextMenu,
        N::Alt => NamedKey::Alt,
        N::PageUp => NamedKey::PageUp,
        N::PageDown => NamedKey::PageDown,
        N::Insert => NamedKey::Insert,
        _ => NamedKey::Other,
    }
}
pub(crate) fn modifiers_from_winit_state(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        ctrl: state.control_key(),
        alt: state.alt_key(),
        meta: state.meta_key(),
    }
}
pub(crate) fn key_from_winit(key: &winit::keyboard::Key) -> Key {
    use winit::keyboard::Key as W;
    match key {
        W::Character(c) if c.as_str() == " " => Key::Named(NamedKey::Space),
        W::Character(c) => Key::Character(c.to_string()),
        W::Named(named) => Key::Named(named_from_winit(named)),
        W::Dead(_) => Key::Dead,
        W::Unidentified(_) => Key::Unidentified,
    }
}
fn key_press_from_winit(event: &winit::event::KeyEvent, modifiers: Modifiers) -> KeyPress {
    KeyPress {
        key: key_from_winit(&event.logical_key),
        text: event.text.as_ref().map(|t| t.to_string()),
        modifiers,
        repeat: event.repeat,
    }
    .with_letter_at(letter_at(event.physical_key))
}
fn letter_at(place: winit::keyboard::PhysicalKey) -> Option<char> {
    use winit::keyboard::{KeyCode as C, PhysicalKey};
    #[rustfmt::skip]
    const LETTERS: [C; 26] = [
        C::KeyA, C::KeyB, C::KeyC, C::KeyD, C::KeyE, C::KeyF, C::KeyG, C::KeyH, C::KeyI,
        C::KeyJ, C::KeyK, C::KeyL, C::KeyM, C::KeyN, C::KeyO, C::KeyP, C::KeyQ, C::KeyR,
        C::KeyS, C::KeyT, C::KeyU, C::KeyV, C::KeyW, C::KeyX, C::KeyY, C::KeyZ,
    ];
    let PhysicalKey::Code(code) = place else {
        return None;
    };
    ('a'..='z')
        .zip(LETTERS)
        .find_map(|(letter, key)| (key == code).then_some(letter))
}

#[cfg(test)]
mod menu_entry_key_tests {
    use super::*;

    #[test]
    fn a_place_on_the_keyboard_has_a_latin_letter_or_none() {
        use winit::keyboard::{KeyCode, PhysicalKey};
        let letter = |code| letter_at(PhysicalKey::Code(code));
        assert_eq!(letter(KeyCode::KeyA), Some('a'));
        assert_eq!(letter(KeyCode::KeyV), Some('v'));
        assert_eq!(letter(KeyCode::KeyZ), Some('z'));
        assert_eq!(letter(KeyCode::Digit1), None);
    }

    #[test]
    fn winit_menu_entry_keys_reach_the_runner_through_host_press() {
        for (source, expected) in [
            (winit::keyboard::NamedKey::F2, cambium::NamedKey::F2),
            (winit::keyboard::NamedKey::F10, cambium::NamedKey::F10),
            (winit::keyboard::NamedKey::Alt, cambium::NamedKey::Alt),
        ] {
            let key = key_from_winit(&winit::keyboard::Key::Named(source));
            let press = KeyPress::new(key);
            assert_eq!(press.key, Key::Named(named_from_winit(&source)));
            let lowered = press.to_runner_key().expect("host press reaches runner");
            assert!(matches!(lowered.key, cambium::Key::Named(actual) if actual == expected));
        }
    }
}
pub struct WinitHost<State: 'static, Logic, V, T = Runner<State, Logic, V>>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub(crate) core: Host<State, Logic, V, T>,
    #[cfg(target_os = "windows")]
    pub(crate) snap_layout: Option<windows_snap::SnapLayoutBridge>,
    pub(crate) native_window: Option<Arc<dyn Window>>,
    reveal_on_present: bool,
    pub(crate) resize_hint: Option<winit::window::ResizeDirection>,
    pub(crate) cadence: ClickCadence,
    pub(crate) presses: cambium_rootstock::PressCadence,
    pub(crate) restored_geometry: Option<WindowGeometry>,
    #[cfg(target_os = "linux")]
    pub(crate) published_frame_scale: Option<f64>,
    pub(crate) performed: Vec<WindowCommand>,
    pub(crate) core_boots: u32,
    pub(crate) paced: Option<std::rc::Rc<std::cell::Cell<bool>>>,
    pub(crate) preference_watch: Option<cambium_winit::preferences::Watch>,
}
impl<State, Logic, V, T> std::ops::Deref for WinitHost<State, Logic, V, T>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    type Target = Host<State, Logic, V, T>;

    fn deref(&self) -> &Self::Target {
        &self.core
    }
}
impl<State, Logic, V, T> std::ops::DerefMut for WinitHost<State, Logic, V, T>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.core
    }
}
impl<State, Logic, V, T> WinitHost<State, Logic, V, T>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
    T: HostTree<State>,
{
    pub(crate) fn new(core: Host<State, Logic, V, T>) -> Self {
        Self {
            core,
            #[cfg(target_os = "windows")]
            snap_layout: None,
            native_window: None,
            reveal_on_present: false,
            resize_hint: None,
            cadence: ClickCadence::new(),
            presses: Default::default(),
            restored_geometry: None,
            #[cfg(target_os = "linux")]
            published_frame_scale: None,
            performed: Vec::new(),
            core_boots: 0,
            paced: None,
            preference_watch: None,
        }
    }

    fn render_core(&mut self) -> Result<Arc<RenderCore>, String> {
        if let Some(owner) = self.s.shared.render_recovery.clone() {
            self.core.attach_shared_recovery(owner.clone());
            return owner
                .current()
                .map_err(|status| format!("shared render core unavailable: {status:?}"));
        }
        if let Some(core) = self.s.shared.render_core.as_ref() {
            let core = core.clone();
            self.core.attach_shared_recovery(core.shared_recovery());
            return Ok(core);
        }
        let options = (self.options.netrender)();
        #[cfg(not(target_arch = "wasm32"))]
        let gpu_timing =
            native_diagnostics::requested(std::env::var_os("CAMBIUM_NATIVE_GPU_TIMING").as_deref());
        #[cfg(not(target_arch = "wasm32"))]
        let options = native_diagnostics::with_gpu_timing(options, gpu_timing);
        let core = Arc::new(RenderCore::boot(options)?);
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(error) = core.enable_native_worker_diagnostics() {
            eprintln!("[cambium-host] native worker attribution unavailable: {error}");
        }
        #[cfg(not(target_arch = "wasm32"))]
        if gpu_timing {
            eprintln!(
                "[cambium-host] native GPU timing requested=true device-enabled={}",
                core.device()
                    .features()
                    .contains(wgpu::Features::TIMESTAMP_QUERY)
            );
        }
        self.core_boots += 1;
        self.s.shared.render_core = Some(core.clone());
        self.core.attach_shared_recovery(core.shared_recovery());
        Ok(core)
    }

    fn boot_surface(
        &mut self,
        window: Arc<dyn Window>,
        width: u32,
        height: u32,
    ) -> Result<WinitSurface, String> {
        let core = self.render_core()?;
        let surface = core.create_surface_with_transparency(
            window,
            width,
            height,
            self.options.app_frame_is_transparent(),
        )?;
        Ok(WinitSurface { core, surface })
    }

    fn redraw(&mut self) {
        let status = self.core.poll_device_recovery();
        let genet_render_host::RecoveryStatus::Ready { generation } = status else {
            return;
        };
        if self.s.needs_recovery_surface {
            let Some(window) = self.native_window.clone() else {
                return;
            };
            let size = window.surface_size();
            match self.boot_surface(window, size.width.max(1), size.height.max(1)) {
                Ok(surface) => {
                    self.s.surface = Some(Box::new(surface));
                    self.s.needs_recovery_surface = false;
                },
                Err(error) => {
                    self.core.refuse_recovery_surface(generation, error);
                    return;
                },
            }
        }
        self.core.redraw();
        #[cfg(target_os = "windows")]
        self.refresh_snap_layout_rect();
    }

    #[cfg(target_os = "windows")]
    fn refresh_snap_layout_rect(&mut self) {
        let logical = (|| {
            let runner = self.s.runner.as_ref()?;
            let layout = self.s.layout.as_ref()?;
            let dom = runner.dom();
            let dom_ref = dom.borrow();
            decorations::window_control_rect(
                &cambium_rootstock::WindowDom::new(
                    &dom_ref,
                    cambium_rootstock::HostTree::mount(runner),
                ),
                runner.root(),
                layout,
                &self.options.maximize_control_label,
            )
        })();
        let scale = self.layout_scale();
        let Some(bridge) = self.snap_layout.as_ref() else {
            return;
        };
        let Some(changed) = bridge.update(logical, scale) else {
            return;
        };
        if frame_trace() {
            match changed {
                Some([left, top, right, bottom]) => eprintln!(
                    "[cambium-winit] snap-layout hit=HTMAXBUTTON rect=[{left},{top},{right},{bottom}] scale={scale}"
                ),
                None => eprintln!("[cambium-winit] snap-layout hit=absent scale={scale}"),
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn publish_x11_frame_extents(&self, window: &dyn Window) {
        let insets = self.options.effective_app_frame_insets();
        let scale = self.layout_scale();
        match x11_frame::publish_gtk_frame_extents(window, insets, scale) {
            Ok(Some(extents)) if frame_trace() => eprintln!(
                "[cambium-winit] _GTK_FRAME_EXTENTS left={} right={} top={} bottom={}",
                extents[0], extents[1], extents[2], extents[3]
            ),
            Ok(_) => {},
            Err(error) => eprintln!("[cambium-winit] could not publish X11 frame extents: {error}"),
        }
    }

    #[cfg(target_os = "linux")]
    fn sync_app_frame_extents(&mut self) {
        let scale = self.layout_scale();
        if self.published_frame_scale == Some(scale) {
            return;
        }
        let Some(window) = self.native_window.clone() else {
            return;
        };
        self.publish_x11_frame_extents(window.as_ref());
        self.published_frame_scale = Some(scale);
    }

    #[cfg(not(target_os = "linux"))]
    fn sync_app_frame_extents(&mut self) {}

    pub fn request_close(&mut self, request: CloseRequest) {
        match self.core.decide_close(request) {
            Some(CloseDisposition::KeepVisible) => {
                if let Some(window) = self.core.s.window.as_ref() {
                    window.request_redraw();
                }
            },
            Some(CloseDisposition::Hide) => {
                if let Some(window) = self.native_window.as_ref() {
                    window.set_visible(false);
                }
                self.core.s.hidden = true;
                self.core.suspend_producers();
            },
            Some(CloseDisposition::Exit) | None => {},
        }
    }
}

impl<State, Logic, V> WinitHost<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn with_shared_render_core(
        options: HostOptions,
        init: impl FnOnce(&dyn HostWindow, &WindowCommands, &HostWake) -> Init<State, Logic> + 'static,
        hooks: HostHooks<State, Logic, V>,
        render_core: Arc<RenderCore>,
        wake_event_loop: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let mut state = HostState::new();
        state.shared.render_core = Some(render_core);
        let wake = HostWake::new(state.wake_pending.clone(), wake_event_loop);
        Self::new(Host::new(options, Some(Box::new(init)), hooks, state, wake))
    }

    pub fn open(&mut self, event_loop: &dyn ActiveEventLoop) -> Result<Arc<dyn Window>, String> {
        if self.resume_surface() {
            return Ok(self.native_window.as_ref().expect("resumed window").clone());
        }
        let (window, restored) = self.open_native_window(event_loop);
        self.render_core()?;
        let runner = self.first_runner(&window)?;
        self.install_window(window.clone(), restored)?;
        self.s.runner = Some(runner);
        self.first_frame(restored);
        Ok(window)
    }

    /// Lets the app begin. In a debug build that takes several copies of its state on the stack, which
    /// are gone when this returns and would otherwise lie under the first frame.
    #[inline(never)]
    fn first_runner(
        &mut self,
        window: &Arc<dyn Window>,
    ) -> Result<Runner<State, Logic, V>, String> {
        let init = self
            .init
            .take()
            .ok_or("window initialization was already consumed")?;
        let Init {
            state,
            logic,
            sheet,
            fonts,
            images,
        } = init(
            &WinitWindow(window.clone()),
            &self.s.commands.clone(),
            &self.wake,
        );
        self.s.shared.sheet = sheet;
        self.s.set_resources(fonts, images);
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        Ok(Runner::new(dom, logic, state))
    }

    pub fn native_window(&self) -> Option<&Arc<dyn Window>> {
        self.native_window.as_ref()
    }
}
pub fn run<State, Logic, V>(
    options: HostOptions,
    init: impl FnOnce(&dyn HostWindow, &WindowCommands, &HostWake) -> Init<State, Logic> + 'static,
    hooks: HostHooks<State, Logic, V>,
) -> Result<(), winit::error::EventLoopError>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let wake = Arc::new(move || {
        proxy.wake_up();
    });
    event_loop.run_app(boxed_host(options, init, hooks, wake))
}

/// The host of the one window. `run` stays on the stack as long as the app does, so the copies that a
/// debug build makes of the host are left behind in here.
#[inline(never)]
fn boxed_host<State, Logic, V>(
    mut options: HostOptions,
    init: impl FnOnce(&dyn HostWindow, &WindowCommands, &HostWake) -> Init<State, Logic> + 'static,
    hooks: HostHooks<State, Logic, V>,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> Box<WinitHost<State, Logic, V>>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    if let Some(zoom) = env_ui_zoom() {
        options.ui_zoom = zoom;
    }
    let state = HostState::new();
    let wake = HostWake::new(state.wake_pending.clone(), wake);
    Box::new(WinitHost::new(Host::new(
        options,
        Some(Box::new(init)),
        hooks,
        state,
        wake,
    )))
}

pub fn resize_edge(x: f32, y: f32, w: f32, h: f32) -> Option<winit::window::ResizeDirection> {
    use winit::window::ResizeDirection as R;
    const M: f32 = 8.0;
    let left = x <= M;
    let right = x >= w - M;
    let top = y <= M;
    let bottom = y >= h - M;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(R::NorthWest),
        (_, true, true, _) => Some(R::NorthEast),
        (true, _, _, true) => Some(R::SouthWest),
        (_, true, _, true) => Some(R::SouthEast),
        (true, ..) => Some(R::West),
        (_, true, ..) => Some(R::East),
        (_, _, true, _) => Some(R::North),
        (_, _, _, true) => Some(R::South),
        _ => None,
    }
}
pub fn edge_cursor(dir: winit::window::ResizeDirection) -> winit::cursor::CursorIcon {
    use winit::{cursor::CursorIcon as C, window::ResizeDirection as R};
    match dir {
        R::East | R::West => C::EwResize,
        R::North | R::South => C::NsResize,
        R::NorthEast | R::SouthWest => C::NeswResize,
        R::NorthWest | R::SouthEast => C::NwseResize,
    }
}
impl<State, Logic, V, T> WinitHost<State, Logic, V, T>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
    T: HostTree<State>,
{
    fn edge_under_cursor(&self) -> Option<winit::window::ResizeDirection> {
        if self.options.effective_window_frame() == WindowFrame::Host {
            return None;
        }
        let window = self.native_window.as_ref()?;
        if window.is_maximized() {
            return None;
        }
        let size = window.surface_size();
        let s = window.scale_factor() as f32;
        let zoom = self.ui_zoom();
        resize_edge(
            self.s.cursor.0 * zoom,
            self.s.cursor.1 * zoom,
            size.width as f32 / s,
            size.height as f32 / s,
        )
    }

    fn update_resize_cursor(&mut self) {
        if self.options.effective_window_frame() == WindowFrame::Host {
            return;
        }
        let dir = self.edge_under_cursor();
        if dir != self.resize_hint {
            self.resize_hint = dir;
            if let Some(window) = self.native_window.as_ref() {
                window.set_cursor(
                    dir.map(edge_cursor)
                        .unwrap_or(winit::cursor::CursorIcon::Default)
                        .into(),
                );
            }
        }
    }

    fn note_resize(&mut self) {
        if let Some(window) = self.s.window.as_ref() {
            window.request_redraw();
        }
    }
}
impl<State, Logic, V, T> WinitHost<State, Logic, V, T>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
    T: HostTree<State>,
{
    pub fn resume_surface(&mut self) -> bool {
        let Some(window) = self.native_window.clone() else {
            return false;
        };
        if !matches!(
            self.core.poll_device_recovery(),
            genet_render_host::RecoveryStatus::Ready { .. }
        ) {
            return true;
        }
        if self.s.surface.is_none() {
            let size = window.surface_size();
            match self.boot_surface(window.clone(), size.width.max(1), size.height.max(1)) {
                Ok(surface) => {
                    self.s.surface = Some(Box::new(surface));
                    self.s.needs_recovery_surface = false;
                    self.redraw();
                },
                Err(error) => {
                    let generation = self
                        .s
                        .shared
                        .render_core
                        .as_ref()
                        .map_or(0, |core| core.generation());
                    self.core.refuse_recovery_surface(generation, error);
                },
            }
        }
        true
    }

    pub(crate) fn open_native_window(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
    ) -> (Arc<dyn Window>, Option<WindowGeometry>) {
        let size_overridden = self
            .options
            .size_env
            .as_ref()
            .is_some_and(|(w_key, h_key)| env_size(w_key).is_some() || env_size(h_key).is_some());
        let want = self
            .options
            .size_env
            .as_ref()
            .map(|(w_key, h_key)| {
                (
                    env_size(w_key).unwrap_or(self.options.initial_logical_size.0),
                    env_size(h_key).unwrap_or(self.options.initial_logical_size.1),
                )
            })
            .unwrap_or(self.options.initial_logical_size);
        let monitors = event_loop
            .available_monitors()
            .filter_map(|monitor| {
                let scale = monitor.scale_factor();
                let size = monitor.current_video_mode()?.size();
                let pos = monitor.position()?;
                Some((
                    pos.x as f64 / scale,
                    pos.y as f64 / scale,
                    size.width as f64 / scale,
                    size.height as f64 / scale,
                ))
            })
            .collect::<Vec<_>>();
        let restored =
            usable_restored_geometry(self.options.initial_geometry, &monitors, size_overridden);
        let (initial_pos, initial_size) = match restored {
            Some(geometry) => (
                winit::dpi::LogicalPosition::new(geometry.position.0, geometry.position.1),
                winit::dpi::LogicalSize::new(geometry.size.0, geometry.size.1),
            ),
            None => event_loop
                .primary_monitor()
                .and_then(|monitor| {
                    let scale = monitor.scale_factor();
                    let size = monitor.current_video_mode()?.size();
                    let pos = monitor.position()?;
                    let logical_w = size.width as f64 / scale;
                    let logical_h = size.height as f64 / scale;
                    let width = want.0.min((logical_w - 48.0).max(480.0));
                    let height = want.1.min((logical_h - 48.0).max(360.0));
                    let x = pos.x as f64 / scale + ((logical_w - width) / 2.0).max(8.0);
                    let y = pos.y as f64 / scale + ((logical_h - height) / 2.0).max(8.0);
                    Some((
                        winit::dpi::LogicalPosition::new(x, y),
                        winit::dpi::LogicalSize::new(width, height),
                    ))
                })
                .unwrap_or((
                    winit::dpi::LogicalPosition::new(40.0, 8.0),
                    winit::dpi::LogicalSize::new(want.0, want.1),
                )),
        };
        let attributes = frame_window_attributes(self.options.effective_window_frame());
        let window: Arc<dyn Window> = Arc::from(
            event_loop
                .create_window(
                    attributes
                        .with_title(self.options.title.clone())
                        .with_transparent(self.options.app_frame_is_transparent())
                        .with_visible(false)
                        .with_position(initial_pos)
                        .with_surface_size(initial_size),
                )
                .expect("create window"),
        );
        #[cfg(target_os = "windows")]
        if self.options.effective_window_frame() == WindowFrame::App {
            match windows_snap::SnapLayoutBridge::attach(window.as_ref()) {
                Ok(bridge) => self.snap_layout = Some(bridge),
                Err(error) => {
                    eprintln!("[cambium-winit] could not install Snap Layout hit test: {error}")
                },
            }
        }
        #[cfg(target_os = "linux")]
        {
            self.publish_x11_frame_extents(window.as_ref());
            self.published_frame_scale = Some(self.layout_scale());
        }
        if frame_trace() {
            #[cfg(target_os = "linux")]
            let backend = {
                use winit::platform::wayland::ActiveEventLoopExtWayland;
                if event_loop.is_wayland() {
                    "wayland"
                } else {
                    "x11"
                }
            };
            #[cfg(not(target_os = "linux"))]
            let backend = std::env::consts::OS;
            eprintln!(
                "[cambium-winit] window-frame backend={backend} policy={:?} decorated={} transparent={}",
                self.options.effective_window_frame(),
                window.is_decorated(),
                self.options.app_frame_is_transparent(),
            );
        }
        (window, restored)
    }

    pub(crate) fn install_window(
        &mut self,
        window: Arc<dyn Window>,
        restored: Option<WindowGeometry>,
    ) -> Result<(), String> {
        let size = window.surface_size();
        let surface = self.boot_surface(window.clone(), size.width.max(1), size.height.max(1))?;
        let mut a11y = A11yHost::new(self.a11y_waker());
        a11y.attach(window.clone())?;
        #[cfg(target_os = "linux")]
        {
            self.reveal_on_present = x11_frame::is_x11(window.as_ref());
            a11y.set_auto_show(!self.reveal_on_present);
        }
        self.s.a11y = Some(Box::new(a11y));
        self.s.files = Some(Box::new(DialogFileChooser));
        self.s.shared.clipboard.get_or_insert_with(system_clipboard);
        self.native_window = Some(window.clone());
        self.s.window = Some(Box::new(WinitWindow(window)));
        let notice = self.core.preference_notice();
        self.preference_watch = Some(cambium_winit::preferences::watch(notice));
        self.core.ask_for_preferences();
        self.restored_geometry = restored;
        self.refresh_geometry();
        self.refresh_fit_zoom();
        self.sync_app_frame_extents();
        self.s.surface = Some(Box::new(surface));
        Ok(())
    }

    pub(crate) fn first_frame(&mut self, restored: Option<WindowGeometry>) {
        self.redraw();
        self.sync_after_redraw();
        #[cfg(target_os = "macos")]
        if let Some(window) = self.native_window.as_ref() {
            trace_owned_macos_window(window.as_ref(), "initial reveal");
        }
        if let Some(window) = self.native_window.as_ref() {
            if restored.is_some_and(|geometry| geometry.maximized) && !window.is_maximized() {
                window.set_maximized(true);
            }
            window.request_redraw();
        }
    }

    pub fn suspend_surface(&mut self) {
        self.suspend_producers();
        self.s.surface = None;
    }

    pub fn idle_turn(&mut self) -> IdlePolicy {
        let policy = self.idle_policy(cambium_rootstock::Instant::now());
        if matches!(policy, IdlePolicy::A11yWake | IdlePolicy::Animate(_)) {
            if let Some(window) = self.s.window.as_ref() {
                window.request_redraw();
            }
        }
        policy
    }

    pub fn wake_turn(&mut self) {
        let recovery = self.core.poll_device_recovery();
        if matches!(recovery, genet_render_host::RecoveryStatus::Ready { .. })
            && self.s.needs_recovery_surface
            && !self.s.hidden
            && let Some(window) = self.s.window.as_ref()
        {
            window.request_redraw();
        }
        self.application_wake_turn();
        self.presentation_wake_turn();
    }

    pub fn handle_window_event(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.refresh_geometry();
                self.request_close(CloseRequest::Native);
            },
            WindowEvent::Moved(_) => self.moved(),
            WindowEvent::Occluded(false) => {
                if !self.s.hidden {
                    self.note_resize();
                }
            },
            WindowEvent::SurfaceResized(size) => {
                if let Some(surface) = self.s.surface.as_mut() {
                    surface.resize(size.width.max(1), size.height.max(1));
                }
                self.moved();
                self.refresh_fit_zoom();
                self.note_resize();
            },
            WindowEvent::ScaleFactorChanged { .. } => {
                self.moved();
                self.refresh_fit_zoom();
                self.note_resize();
            },
            WindowEvent::ModifiersChanged(mods) => {
                self.s.modifiers = modifiers_from_winit_state(mods.state());
            },
            WindowEvent::PointerMoved {
                source: winit::event::PointerSource::Mouse,
                position,
                ..
            } => {
                let (x, y) = self.layout_point(position.x, position.y);
                self.pointer_moved(x, y);
                self.update_resize_cursor();
            },
            // It can come in without moving, when what lay over the window goes away.
            WindowEvent::PointerEntered {
                kind: winit::event::PointerKind::Mouse,
                position,
                ..
            } => {
                let (x, y) = self.layout_point(position.x, position.y);
                self.pointer_moved(x, y);
            },
            WindowEvent::PointerLeft {
                kind: winit::event::PointerKind::Mouse,
                ..
            } => self.pointer_left(),
            WindowEvent::PointerMoved {
                source: winit::event::PointerSource::Touch { finger_id, .. },
                position,
                ..
            } => {
                let (x, y) = self.layout_point(position.x, position.y);
                let now_ms = self.core.s.anim_base.elapsed().as_secs_f64() * 1000.0;
                self.core
                    .touch_move(finger_id.into_raw() as i32, x, y, now_ms);
            },
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                button: winit::event::ButtonSource::Touch { finger_id, .. },
                position,
                ..
            } => {
                let (x, y) = self.layout_point(position.x, position.y);
                let now_ms = self.core.s.anim_base.elapsed().as_secs_f64() * 1000.0;
                self.core
                    .touch_start(finger_id.into_raw() as i32, x, y, now_ms);
            },
            WindowEvent::PointerButton {
                state: ElementState::Released,
                button: winit::event::ButtonSource::Touch { finger_id, .. },
                position,
                ..
            } => {
                let (x, y) = self.layout_point(position.x, position.y);
                let now_ms = self.core.s.anim_base.elapsed().as_secs_f64() * 1000.0;
                self.core
                    .touch_end(finger_id.into_raw() as i32, x, y, now_ms);
            },
            WindowEvent::PointerLeft {
                kind: winit::event::PointerKind::Touch(finger_id),
                ..
            } => {
                self.core.touch_cancel(finger_id.into_raw() as i32);
            },
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                button: winit::event::ButtonSource::Mouse(MouseButton::Left),
                ..
            } => match self.edge_under_cursor() {
                Some(dir) => {
                    if let Some(w) = self.native_window.as_ref() {
                        let _ = w.drag_resize_window(dir);
                    }
                },
                None => self.press_left(),
            },
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                button: winit::event::ButtonSource::Mouse(MouseButton::Right),
                ..
            } => self.press_right(),
            WindowEvent::PointerButton {
                state: ElementState::Released,
                button: winit::event::ButtonSource::Mouse(MouseButton::Left),
                ..
            } => self.release(),
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                button: winit::event::ButtonSource::Mouse(MouseButton::Middle),
                ..
            } => self.pointer_press(cambium::PointerButton::Auxiliary),
            WindowEvent::PointerButton {
                state: ElementState::Released,
                button: winit::event::ButtonSource::Mouse(MouseButton::Middle),
                ..
            } => self.release_button(cambium::PointerButton::Auxiliary),
            WindowEvent::PointerButton {
                state: ElementState::Released,
                button: winit::event::ButtonSource::Mouse(MouseButton::Right),
                ..
            } => self.release_button(cambium::PointerButton::Secondary),
            WindowEvent::Focused(focused) => {
                // winit mixes up the order when a window opens behind another app on macOS.
                let window = self.native_window.as_ref();
                let window = window.filter(|_| cfg!(target_os = "macos"));
                let focused = window.map_or(focused, |window| window.has_focus());
                if !focused {
                    self.cancel_pointer();
                }
                self.set_window_focus(focused);
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) =
                    genet_winit_host::wheel_delta_from_winit_logical(delta, self.input_scale());
                self.wheel(dx, dy);
            },
            WindowEvent::Ime(ime) => {
                if let Some(event) = cambium_winit::composition_from_winit(&ime) {
                    self.ime(event);
                }
            },
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => match event.state {
                ElementState::Pressed if !key_admission::fresh_key_press(is_synthetic) => {},
                ElementState::Pressed => {
                    let press = key_press_from_winit(&event, self.core.s.modifiers);
                    self.key(&press);
                },
                ElementState::Released => {
                    self.core.key_released(&key_from_winit(&event.logical_key));
                },
            },
            WindowEvent::RedrawRequested => {
                #[cfg(not(target_arch = "wasm32"))]
                if self.core.coalesce_presentation_redraw() {
                    self.drain_a11y_action_turn();
                    return;
                }

                self.refresh_geometry();
                self.redraw();
                self.finish_redraw_attempt();
                return;
            },
            _ => {},
        }
        self.sync_app_frame_extents();
        self.run_window_commands();
    }
}

pub(crate) fn control_flow(policy: IdlePolicy) -> ControlFlow {
    match policy {
        IdlePolicy::A11yWake => ControlFlow::Poll,
        IdlePolicy::Animate(after) | IdlePolicy::WakeAfter(after) => {
            ControlFlow::wait_duration(after)
        },
        IdlePolicy::Wait => ControlFlow::Wait,
    }
}

impl<State, Logic, V> ApplicationHandler for WinitHost<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.open(event_loop).expect("boot genet host");
    }

    fn destroy_surfaces(&mut self, _event_loop: &dyn ActiveEventLoop) {
        self.suspend_surface();
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        event_loop.set_control_flow(control_flow(self.idle_turn()));
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.wake_turn();
        if self.s.close_requested {
            event_loop.exit();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        _id: WindowId,
        event: WindowEvent,
    ) {
        self.handle_window_event(event);
        if self.s.close_requested {
            event_loop.exit();
        }
    }
}

pub fn available_font_families(fonts: &[HostFont]) -> Vec<String> {
    let mut context = parley::FontContext::new();
    for font in fonts {
        context.collection.register_fonts(
            parley::fontique::Blob::new(std::sync::Arc::new(font.bytes.clone())),
            font.family
                .as_deref()
                .map(|family| parley::fontique::FontInfoOverride {
                    family_name: Some(family),
                    ..Default::default()
                }),
        );
    }
    let mut families: Vec<_> = context
        .collection
        .family_names()
        .map(str::to_owned)
        .collect();
    families.sort_by_key(|name| name.to_lowercase());
    families.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    families
}

pub fn installed_font_families() -> Vec<String> {
    available_font_families(&[])
}
