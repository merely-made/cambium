use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use cambium::ProjectionId;
use cambium_rootstock::meristem_bounds::RootView;
use cambium_rootstock::{
    AppShared, Host, HostFont, HostHooks, HostImage, HostOptions, HostState, HostWake, HostWindow,
    IdlePolicy, MultiHost, Preferences, TextPurpose, TitlebarInsets, WindowSlot, WindowTree,
};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::{WinitHost, WinitWindow, control_flow, env_ui_zoom};

mod turns;
use turns::FrameTurns;

struct PacedWindow {
    window: WinitWindow,
    wanted: Rc<Cell<bool>>,
}

impl HostWindow for PacedWindow {
    fn request_redraw(&self) {
        self.wanted.set(true);
    }

    fn inner_size(&self) -> (u32, u32) {
        self.window.inner_size()
    }

    fn scale_factor(&self) -> f64 {
        self.window.scale_factor()
    }

    fn set_text_input(&self, purpose: Option<TextPurpose>) {
        self.window.set_text_input(purpose);
    }

    fn set_ime_cursor_area(&self, x: f64, y: f64, width: f64, height: f64) {
        self.window.set_ime_cursor_area(x, y, width, height);
    }

    fn titlebar_insets(&self) -> TitlebarInsets {
        self.window.titlebar_insets()
    }

    fn system_preferences(&self) -> Option<Preferences> {
        self.window.system_preferences()
    }
}

pub type WindowHost<State, Logic, V> = WinitHost<State, Logic, V, WindowTree<State, Logic, V>>;

pub type WindowHooks<State, Logic, V> = HostHooks<State, Logic, V, WindowTree<State, Logic, V>>;

pub struct WindowsInit<State, Logic> {
    pub state: State,
    pub sheet: String,
    pub fonts: Vec<HostFont>,
    pub images: Vec<HostImage>,
    pub windows: Vec<(Logic, HostOptions)>,
}

impl<State, Logic, V> WindowSlot<State, Logic, V> for WindowHost<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    fn host(&self) -> &Host<State, Logic, V, WindowTree<State, Logic, V>> {
        &self.core
    }

    fn host_mut(&mut self) -> &mut Host<State, Logic, V, WindowTree<State, Logic, V>> {
        &mut self.core
    }
}

pub fn run_windows<State, Logic, V>(
    init: impl FnOnce(&HostWake) -> WindowsInit<State, Logic> + 'static,
    hooks: WindowHooks<State, Logic, V>,
) -> Result<(), winit::error::EventLoopError>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let windows = WinitWindows::new(&event_loop, Box::new(init), hooks);
    event_loop.run_app(Box::new(windows))
}

type WindowsInitFn<State, Logic> = Box<dyn FnOnce(&HostWake) -> WindowsInit<State, Logic>>;

pub(crate) struct WinitWindows<State: 'static, Logic, V>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub(crate) multi: Option<MultiHost<State, Logic, V, WindowHost<State, Logic, V>>>,
    init: Option<WindowsInitFn<State, Logic>>,
    hooks: Option<WindowHooks<State, Logic, V>>,
    wake: HostWake,
    by_native: HashMap<WindowId, ProjectionId>,
    turns: FrameTurns,
}

impl<State, Logic, V> WinitWindows<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub(crate) fn new(
        event_loop: &EventLoop,
        init: WindowsInitFn<State, Logic>,
        hooks: WindowHooks<State, Logic, V>,
    ) -> Self {
        let proxy = event_loop.create_proxy();
        let wake = HostWake::new(
            Arc::new(AtomicBool::new(false)),
            Arc::new(move || {
                proxy.wake_up();
            }),
        );
        Self {
            multi: None,
            init: Some(init),
            hooks: Some(hooks),
            wake,
            by_native: HashMap::new(),
            turns: FrameTurns::default(),
        }
    }

    fn multi(&mut self) -> &mut MultiHost<State, Logic, V, WindowHost<State, Logic, V>> {
        self.multi.as_mut().expect("the windows opened")
    }

    fn window_host(&self, mut options: HostOptions) -> WindowHost<State, Logic, V> {
        if let Some(zoom) = env_ui_zoom() {
            options.ui_zoom = zoom;
        }
        WinitHost::new(Host::new(
            options,
            None,
            HostHooks::inert(),
            HostState::new(),
            self.wake.clone(),
        ))
    }

    fn show(&mut self, event_loop: &dyn ActiveEventLoop, id: ProjectionId) {
        let native = self.multi().with_window(id, |window| {
            let (native, restored) = window.open_native_window(event_loop);
            let native_id = native.id();
            window
                .install_window(native.clone(), restored)
                .expect("boot genet host");
            let wanted = Rc::new(Cell::new(false));
            window.s.window = Some(Box::new(PacedWindow {
                window: WinitWindow(native),
                wanted: wanted.clone(),
            }));
            window.paced = Some(wanted);
            window.first_frame(restored);
            native_id
        });
        if let Some(native_id) = native {
            self.by_native.insert(native_id, id);
        }
    }

    fn close(&mut self, id: ProjectionId) {
        if let Some(window) = self.multi().close(id)
            && let Some(native) = window.native_window.as_ref()
        {
            self.by_native.remove(&native.id());
        }
    }

    fn want_frame(&mut self, id: ProjectionId) {
        if let Some(wanted) = self.multi().slot(id).and_then(|w| w.paced.as_ref()) {
            wanted.set(true);
        }
    }

    pub(crate) fn after_turn(&mut self, event_loop: &dyn ActiveEventLoop, acting: &[ProjectionId]) {
        let mut closing = Vec::new();
        for _ in 0..64 {
            let requests = self.multi().take_requests();
            closing.extend(requests.closed);
            for id in requests.redraws {
                self.want_frame(id);
            }
            if requests.opened.is_empty() {
                break;
            }
            for (id, options) in requests.opened {
                let window = self.window_host(options);
                self.multi().attach(id, window);
                self.show(event_loop, id);
            }
        }
        let multi = self.multi();
        closing.extend(multi.windows().filter(|id| {
            multi
                .slot(*id)
                .is_some_and(|window| window.s.close_requested)
        }));
        for id in closing {
            self.close(id);
        }
        let multi = self.multi();
        let mut owed: Vec<ProjectionId> = multi
            .touched_windows()
            .into_iter()
            .filter(|id| !acting.contains(id))
            .collect();
        owed.extend(multi.behind_on_looks());
        for id in owed {
            self.want_frame(id);
        }
        if self.multi().windows().next().is_none() {
            event_loop.exit();
        }
    }

    fn poll_shared_device_recovery(&mut self) {
        let multi = self.multi();
        for id in multi.windows().collect::<Vec<_>>() {
            multi.with_window(id, |window| window.core.poll_device_recovery());
        }
    }

    fn process_wake_turns(&mut self, event_loop: &dyn ActiveEventLoop) -> Vec<ProjectionId> {
        let first = self.multi().windows().next();
        let application = first
            .and_then(|id| {
                self.multi()
                    .with_window(id, |window| window.application_wake_turn())
            })
            .unwrap_or(false);
        if application {
            for id in self.multi().windows().collect::<Vec<_>>() {
                self.want_frame(id);
            }
            self.after_turn(event_loop, &[]);
        }
        let mut collected = Vec::new();
        for id in self.multi().windows().collect::<Vec<_>>() {
            if self
                .multi()
                .with_window(id, |window| {
                    if window.waits_for_frame() {
                        window.settle_before_presentation();
                        false
                    } else {
                        window.presentation_wake_turn()
                    }
                })
                .unwrap_or(false)
            {
                collected.push(id);
            }
        }
        collected
    }

    fn draw_waiting(&mut self) -> Vec<ProjectionId> {
        let multi = self.multi.as_mut().expect("the windows opened");
        let waiting = multi
            .windows()
            .filter(|id| multi.slot(*id).is_some_and(|w| w.waits_for_frame()))
            .collect::<Vec<_>>();
        let mut drew = Vec::new();
        for id in self.turns.order(&waiting) {
            if multi.with_window(id, |window| window.draw_if_its_turn()) == Some(true) {
                drew.push(id);
            }
        }
        drew
    }

    fn launch(&mut self, event_loop: &dyn ActiveEventLoop) {
        let init = self.init.take().expect("launched once");
        let WindowsInit {
            state,
            sheet,
            fonts,
            images,
            windows,
        } = init(&self.wake);
        let mut shared = AppShared::default();
        shared.sheet = sheet;
        shared.fonts = fonts;
        shared.images = images
            .into_iter()
            .map(|image| (image.url, image.bytes))
            .collect();
        let hooks = self.hooks.take().expect("launched once");
        self.multi = Some(MultiHost::new(state, shared, hooks));
        for (logic, options) in windows {
            let window = self.window_host(options);
            let id = self.multi().open(logic, window);
            self.show(event_loop, id);
        }
        self.after_turn(event_loop, &[]);
    }
}

impl<State, Logic, V> ApplicationHandler for WinitWindows<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.multi.is_none() {
            self.launch(event_loop);
            return;
        }
        let multi = self.multi();
        for id in multi.windows().collect::<Vec<_>>() {
            multi.with_window(id, |window| window.resume_surface());
        }
        self.after_turn(event_loop, &[]);
    }

    fn destroy_surfaces(&mut self, _event_loop: &dyn ActiveEventLoop) {
        let multi = self.multi();
        for id in multi.windows().collect::<Vec<_>>() {
            multi.with_window(id, |window| window.suspend_surface());
        }
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some(multi) = self.multi.as_mut() else {
            return;
        };
        let mut policy = IdlePolicy::Wait;
        for id in multi.windows().collect::<Vec<_>>() {
            let Some(window_policy) = multi.with_window(id, |window| window.idle_turn()) else {
                continue;
            };
            policy = policy.sooner(window_policy);
        }
        let asked = |multi: &MultiHost<State, Logic, V, WindowHost<State, Logic, V>>, id| {
            multi
                .slot(id)
                .and_then(|window| window.paced.as_ref())
                .is_some_and(|wanted| wanted.replace(false))
        };
        #[cfg(target_os = "windows")]
        let owed = {
            let mut drew = self.draw_waiting();
            let multi = self.multi();
            for id in multi.windows().collect::<Vec<_>>() {
                let showing = multi.slot(id).is_some_and(|window| {
                    !window.s.hidden
                        && window
                            .native_window
                            .as_ref()
                            .is_some_and(|native| native.is_minimized() != Some(true))
                });
                if showing && asked(multi, id) {
                    multi.with_window(id, |window| {
                        window.handle_window_event(WindowEvent::RedrawRequested)
                    });
                    drew.push(id);
                }
            }
            if !drew.is_empty() {
                self.after_turn(event_loop, &drew);
            }
            let multi = self.multi();
            multi.windows().any(|id| {
                multi.slot(id).is_some_and(|window| {
                    !window.s.hidden && window.paced.as_ref().is_some_and(|wanted| wanted.get())
                })
            })
        };
        #[cfg(not(target_os = "windows"))]
        let owed = {
            for id in multi.windows().collect::<Vec<_>>() {
                if asked(multi, id)
                    && let Some(window) = multi.slot(id)
                    && !window.waits_for_frame()
                    && let Some(native) = window.native_window.as_ref()
                {
                    native.request_redraw();
                }
            }
            false
        };
        event_loop.set_control_flow(if owed {
            ControlFlow::Poll
        } else {
            control_flow(policy)
        });
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.poll_shared_device_recovery();
        let mut acting = self.process_wake_turns(event_loop);
        acting.extend(self.draw_waiting());
        self.after_turn(event_loop, &acting);
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        native: WindowId,
        event: WindowEvent,
    ) {
        let Some(&id) = self.by_native.get(&native) else {
            return;
        };
        let mut acting = if matches!(event, WindowEvent::RedrawRequested) {
            self.draw_waiting()
        } else {
            Vec::new()
        };
        if !acting.contains(&id) {
            self.multi()
                .with_window(id, |window| window.handle_window_event(event));
            acting.push(id);
        }
        self.after_turn(event_loop, &acting);
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use cambium::{AnyView, GenetCtx, GenetElement, el, text};
    use genet_render_host::{DeviceLossNotice, RecoveryStatus, SharedRenderCore};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct App {
        draft: String,
    }
    type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
    type Logic = fn(&App) -> Child;
    fn root(app: &App) -> Child {
        Box::new(el("div", text(app.draft.clone())))
    }

    #[test]
    fn wake_recovery_polls_hidden_multiwindow_host_without_a_redraw() {
        let wake = HostWake::new(Arc::new(AtomicBool::new(false)), Arc::new(|| {}));
        let mut multi: MultiHost<App, Logic, Child, WindowHost<App, Logic, Child>> = MultiHost::new(
            App {
                draft: "retained authored draft".into(),
            },
            AppShared::default(),
            HostHooks::inert(),
        );
        let mut open = |hidden| {
            let mut state = HostState::new();
            state.hidden = hidden;
            multi.open(
                root as Logic,
                WinitHost::new(Host::new(
                    HostOptions::default(),
                    None,
                    HostHooks::inert(),
                    state,
                    wake.clone(),
                )),
            )
        };
        let visible = open(false);
        let hidden = open(true);
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = calls.clone();
        let owner = SharedRenderCore::from_detached_loss(
            DeviceLossNotice {
                generation: 903,
                reason: wgpu::DeviceLostReason::Unknown,
                message: "CPU-only actual multiwindow routing control".into(),
            },
            Arc::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Err("deliberate bounded replacement refusal".into())
            }),
        );
        for id in [visible, hidden] {
            multi.with_window(id, |window| {
                window.core.attach_shared_recovery(owner.clone())
            });
        }
        assert!(matches!(
            multi.with_window(visible, |window| window.core.poll_device_recovery()),
            Some(RecoveryStatus::Waiting {
                remaining_hosts: 1,
                ..
            })
        ));
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "first-window drain alone leaves the hidden host's barrier closed"
        );
        let mut windows = WinitWindows {
            multi: Some(multi),
            init: None,
            hooks: None,
            wake,
            by_native: HashMap::new(),
            turns: FrameTurns::default(),
        };
        windows.poll_shared_device_recovery();
        assert!(matches!(owner.status(), RecoveryStatus::Failed { .. }));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        windows.poll_shared_device_recovery();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let multi = windows.multi.as_ref().unwrap();
        assert!(multi.slot(hidden).unwrap().s.hidden);
        assert_eq!(multi.state().draft, "retained authored draft");
        for id in [visible, hidden] {
            let host = multi.slot(id).unwrap();
            assert!(host.s.surface.is_none());
            assert!(matches!(
                host.s.recovery_status,
                Some(RecoveryStatus::Failed { .. })
            ));
        }
    }
}
