use std::cell::RefCell;
use std::rc::Rc;

use cambium::{AnyView, GenetCtx, GenetElement, el, text};

use super::*;

#[cfg(not(target_os = "macos"))]
mod input_snapshot;

type Child = Box<dyn AnyView<(), (), GenetCtx, GenetElement>>;
type Logic = fn(&()) -> Child;

fn root(_: &()) -> Child {
    Box::new(el("div", text("one render core")))
}

#[derive(Debug, Default)]
struct Readings {
    boots_before: u32,
    boots_after: u32,
    presents_before: u64,
    presents_after: u64,
    surface_dropped: bool,
    core_kept: bool,
    tenant_device_is_surface_device: bool,
}

struct Driver {
    host: WinitHost<(), Logic, Child>,
    tenant: Rc<RefCell<Option<Arc<RenderCore>>>>,
    drop_core: bool,
    resumed: Option<Readings>,
    deadline: std::time::Instant,
    readings: Rc<RefCell<Option<Readings>>>,
}

impl ApplicationHandler for Driver {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.host.can_create_surfaces(event_loop);
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.host.proxy_wake_up(event_loop);
    }

    fn window_event(&mut self, event_loop: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.host.window_event(event_loop, id, event);
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.host.about_to_wait(event_loop);
        if self.readings.borrow().is_some() {
            return;
        }
        let presents = self.host.s.presentation_sequence;
        assert!(
            std::time::Instant::now() < self.deadline,
            "no new frame was shown after {presents}, resumed {:?}",
            self.resumed
        );
        event_loop.set_control_flow(ControlFlow::wait_duration(
            std::time::Duration::from_millis(16),
        ));
        if let Some(readings) = self.resumed.as_mut() {
            if presents > readings.presents_before {
                readings.presents_after = presents;
                *self.readings.borrow_mut() = self.resumed.take();
                event_loop.exit();
            }
            return;
        }
        if presents == 0 {
            return;
        }
        let before = self
            .host
            .s
            .shared
            .render_core
            .clone()
            .expect("a core was booted");
        let mut readings = Readings {
            boots_before: self.host.core_boots,
            presents_before: presents,
            ..Readings::default()
        };
        self.host.destroy_surfaces(event_loop);
        readings.surface_dropped = self.host.s.surface.is_none();
        if self.drop_core {
            self.host.s.shared.render_core = None;
            self.host.s.shared.render_recovery = None;
        }
        self.host.can_create_surfaces(event_loop);
        let after = self
            .host
            .s
            .shared
            .render_core
            .clone()
            .expect("a core after resume");
        readings.boots_after = self.host.core_boots;
        readings.core_kept = Arc::ptr_eq(&before, &after);
        readings.tenant_device_is_surface_device = self
            .tenant
            .borrow()
            .as_ref()
            .zip(self.host.s.surface.as_ref())
            .is_some_and(|(tenant, surface)| std::ptr::eq(tenant.device(), surface.device()));
        self.resumed = Some(readings);
    }
}

fn headed_event_loop() -> EventLoop {
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "windows")]
    {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        builder.with_any_thread(true);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        builder.with_any_thread(true);
    }
    builder.build().expect("an event loop")
}

fn drive(drop_core: bool) -> Readings {
    let event_loop = headed_event_loop();
    let s = HostState::new();
    let proxy = event_loop.create_proxy();
    let wake = HostWake::new(
        s.wake_pending.clone(),
        Arc::new(move || {
            proxy.wake_up();
        }),
    );
    let tenant = Rc::new(RefCell::new(None));
    let mut hooks: HostHooks<(), Logic, Child> = inert_hooks();
    hooks.frame = Box::new({
        let tenant = tenant.clone();
        move |ctx| {
            if tenant.borrow().is_none() {
                *tenant.borrow_mut() = ctx.render_core.cloned();
            }
            false
        }
    });
    let options = HostOptions {
        title: "cambium one render core".into(),
        ..Default::default()
    };
    let init = |_: &dyn HostWindow, _: &WindowCommands, _: &HostWake| Init {
        state: (),
        logic: root as Logic,
        sheet: String::new(),
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let readings = Rc::new(RefCell::new(None));
    let driver = Driver {
        host: WinitHost::new(Host::new(options, Some(Box::new(init)), hooks, s, wake)),
        tenant,
        drop_core,
        resumed: None,
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(12),
        readings: readings.clone(),
    };
    event_loop.run_app(Box::new(driver)).expect("the event loop ran");
    let readings = readings
        .borrow_mut()
        .take()
        .expect("the driver read the host");
    eprintln!("[headed] drop_core={drop_core} {readings:?}");
    readings
}

#[test]
#[ignore = "headed: opens a window on a GPU"]
#[cfg(not(target_os = "macos"))]
fn one_core() {
    let r = drive(false);
    assert!(r.surface_dropped, "the suspend dropped the surface");
    assert_eq!(r.boots_before, 1, "one core booted for the first frame");
    assert_eq!(r.boots_after, 1, "the resume booted no core");
    assert!(r.core_kept, "the same core before and after");
    assert!(
        r.presents_after > r.presents_before,
        "the resumed surface presented"
    );
    assert!(
        r.tenant_device_is_surface_device,
        "the tenant shares the device"
    );
}

#[test]
#[ignore = "headed: opens a window on a GPU"]
#[cfg(not(target_os = "macos"))]
fn control() {
    let r = drive(true);
    assert_eq!(r.boots_after, 2, "forgetting the core boots another");
    assert!(!r.core_kept);
    assert!(
        !r.tenant_device_is_surface_device,
        "the tenant is on the old device"
    );
    assert!(r.presents_after > r.presents_before);
}

use std::cell::Cell;

use cambium::{ProjectionId, clickable};
use cambium_rootstock::WindowDom;
use genet_scripted_dom::NodeId;
use layout_dom_api::LayoutDom as _;

use crate::windows::{WindowHooks, WindowsInit, WinitWindows};

#[derive(Default)]
struct Shared {
    clicks: u32,
}

type WChild = Box<dyn AnyView<Shared, (), GenetCtx, GenetElement>>;
type WLogic = Box<dyn FnMut(&Shared) -> WChild>;

const WSHEET: &str = "div { display: block; height: 20px; } \
                      button { display: block; width: 120px; height: 30px; }";

fn window_lens(label: &'static str) -> WLogic {
    Box::new(move |shared: &Shared| {
        Box::new(el(
            "div",
            (
                el("div", text(format!("window {label}"))),
                clickable(
                    el("button", text(format!("count {label}"))),
                    |s: &mut Shared, _| s.clicks += 1,
                ),
                el("div", text(format!("clicks:{}", shared.clicks))),
            ),
        )) as WChild
    })
}

fn find(dom: &ScriptedDom, root: NodeId, needle: &str) -> Option<NodeId> {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if dom.dom_children(node).any(|c| dom.text(c) == Some(needle)) {
            return Some(node);
        }
        stack.extend(dom.dom_children(node));
    }
    None
}

fn text_under(dom: &ScriptedDom, root: NodeId) -> String {
    let mut out = String::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(t) = dom.text(node) {
            out.push_str(t);
            out.push('|');
        }
        stack.extend(dom.dom_children(node));
    }
    out
}

#[derive(Debug, Default)]
struct WindowsReadings {
    windows: usize,
    boots: u32,
    one_device: bool,
    sizes: Vec<(f32, f32)>,
    other_saw_click: bool,
    click_frames: u64,
    boots_after_resume: u32,
    animated_frames: u64,
    idle_frames: u64,
    idle_presents_held: bool,
    shared_frames: Vec<u64>,
    open_after_close: usize,
    other_still_shown: bool,
    late_boots: u32,
    late_on_its_own_device: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum AfterSettle {
    ClickNow,
    Click { a_before: u64 },
    Animate,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Launched,
    Settling {
        stable: u32,
        last: (u64, u64),
        next: AfterSettle,
    },
    Animating {
        a0: u64,
        b0: u64,
    },
    Done,
}

struct WindowsDriver {
    windows: WinitWindows<Shared, WLogic, WChild>,
    animate_a: Rc<Cell<bool>>,
    tenant: Rc<RefCell<Option<Arc<RenderCore>>>>,
    control: bool,
    before_animation: Vec<u64>,
    step: Step,
    turns: u32,
    readings: WindowsReadings,
    redraws: std::collections::HashMap<WindowId, u32>,
    out: Rc<RefCell<Option<(Step, WindowsReadings)>>>,
}

impl Drop for WindowsDriver {
    fn drop(&mut self) {
        *self.out.borrow_mut() = Some((self.step, std::mem::take(&mut self.readings)));
    }
}

const A: ProjectionId = ProjectionId(0);
const B: ProjectionId = ProjectionId(1);

impl WindowsDriver {
    fn boots(&self) -> u32 {
        let multi = self.windows.multi.as_ref().unwrap();
        multi
            .windows()
            .filter_map(|id| multi.slot(id).map(|w| w.core_boots))
            .sum()
    }

    fn presents(&self, id: ProjectionId) -> u64 {
        let multi = self.windows.multi.as_ref().unwrap();
        multi.slot(id).map_or(0, |w| w.s.presentation_sequence)
    }

    fn all_presents(&self) -> Vec<u64> {
        let multi = self.windows.multi.as_ref().unwrap();
        multi.windows().map(|id| self.presents(id)).collect()
    }

    fn device_of(&self, id: ProjectionId) -> Option<*const wgpu::Device> {
        let multi = self.windows.multi.as_ref().unwrap();
        multi
            .slot(id)
            .and_then(|w| w.s.surface.as_ref())
            .map(|s| s.device() as *const wgpu::Device)
    }

    fn launched(&mut self) {
        let multi = self.windows.multi.as_ref().unwrap();
        self.readings.windows = multi.windows().count();
        self.readings.boots = self.boots();
        let devices = [self.device_of(A), self.device_of(B)];
        let tenant = self
            .tenant
            .borrow()
            .as_ref()
            .map(|core| core.device() as *const wgpu::Device);
        self.readings.one_device =
            devices[0].is_some() && devices[0] == devices[1] && tenant == devices[0];

        self.step = Step::Settling {
            stable: 0,
            last: (self.presents(A), self.presents(B)),
            next: AfterSettle::ClickNow,
        };
    }

    fn click(&mut self, event_loop: &dyn ActiveEventLoop) {
        let a_before = self.presents(A);
        let multi = self.windows.multi.as_mut().unwrap();
        self.readings.sizes = multi
            .windows()
            .filter_map(|id| multi.slot(id).map(|w| w.s.layout_size))
            .collect();
        multi.with_window(A, |w| {
            let tree = w.s.runner.as_ref().unwrap();
            let (dom, root) = (HostTree::dom(tree), HostTree::mount(tree));
            let (x, y, bw, bh) = {
                let d = dom.borrow();
                let button = find(&d, root, "count A").expect("A's button");
                w.s.layout
                    .as_ref()
                    .unwrap()
                    .painted_rect(&WindowDom::new(&d, root), button)
                    .expect("A paints its button")
            };
            w.pointer_moved(x + bw / 2.0, y + bh / 2.0);
            w.press_left();
            w.release();
        });
        self.windows.after_turn(event_loop, &[A]);
        let multi = self.windows.multi.as_ref().unwrap();
        let dom = multi.dom();
        self.readings.other_saw_click =
            text_under(&dom.borrow(), multi.window_root(B).unwrap()).contains("clicks:1");

        self.step = Step::Settling {
            stable: 0,
            last: (self.presents(A), self.presents(B)),
            next: AfterSettle::Click { a_before },
        };
    }

    fn settling(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        stable: u32,
        last: (u64, u64),
        next: AfterSettle,
    ) {
        event_loop.set_control_flow(ControlFlow::wait_duration(
            std::time::Duration::from_millis(16),
        ));
        let now = (self.presents(A), self.presents(B));
        if now != last || stable < 20 {
            let stable = if now == last { stable + 1 } else { 0 };
            self.step = Step::Settling {
                stable,
                last: now,
                next,
            };
            return;
        }
        if next == AfterSettle::ClickNow {
            self.click(event_loop);
            return;
        }
        if let AfterSettle::Click { a_before } = next {
            self.readings.click_frames = now.0 - a_before;
            self.windows.destroy_surfaces(event_loop);
            self.windows.can_create_surfaces(event_loop);
            self.readings.boots_after_resume = self.boots();
            self.step = Step::Settling {
                stable: 0,
                last: (self.presents(A), self.presents(B)),
                next: AfterSettle::Animate,
            };
            return;
        }
        let b = now.1;
        self.animate_a.set(true);
        self.before_animation = self.all_presents();
        let multi = self.windows.multi.as_ref().unwrap();
        for id in multi.windows().filter(|id| self.control || *id == A) {
            if let Some(native) = multi.slot(id).and_then(|w| w.native_window.as_ref()) {
                native.request_redraw();
            }
        }
        self.step = Step::Animating {
            a0: self.presents(A),
            b0: b,
        };
    }

    fn animating(&mut self, event_loop: &dyn ActiveEventLoop, a0: u64, b0: u64) {
        let frames = self.presents(A).saturating_sub(a0);
        let idle_frames = self.presents(B).saturating_sub(b0);
        let shared = self
            .all_presents()
            .iter()
            .zip(&self.before_animation)
            .map(|(now, before)| now - before)
            .collect::<Vec<_>>();
        let shown = shared.iter().sum::<u64>();
        if shown < if self.control { 90 } else { 8 } {
            return;
        }
        self.readings.shared_frames = shared;
        self.animate_a.set(false);
        self.readings.animated_frames = frames;
        self.readings.idle_frames = idle_frames;
        self.readings.idle_presents_held = self.presents(B) == b0;
        if self.control {
            let multi = self.windows.multi.as_mut().unwrap();
            let late = multi
                .with_window(B, |w| {
                    w.s.shared.render_core = None;
                    w.s.shared.render_recovery = None;
                    w.s.runner.as_mut().unwrap().open(
                        window_lens("D"),
                        HostOptions {
                            title: "cambium window D".into(),
                            initial_logical_size: (360.0, 240.0),
                            ..Default::default()
                        },
                    )
                })
                .unwrap();
            self.windows.after_turn(event_loop, &[B]);
            self.readings.late_boots = self.boots();
            self.readings.late_on_its_own_device =
                self.device_of(late).is_some() && self.device_of(late) != self.device_of(B);
        }
        let multi = self.windows.multi.as_mut().unwrap();
        multi.with_window(A, |w| w.request_close(crate::CloseRequest::Native));
        self.windows.after_turn(event_loop, &[A]);
        let multi = self.windows.multi.as_ref().unwrap();
        self.readings.open_after_close = multi.windows().count();
        self.readings.other_still_shown = multi.slot(B).is_some_and(|w| w.native_window.is_some());
        self.step = Step::Done;
        event_loop.exit();
    }
}

impl ApplicationHandler for WindowsDriver {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.windows.can_create_surfaces(event_loop);
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.windows.proxy_wake_up(event_loop);
    }

    fn window_event(&mut self, event_loop: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) {
            *self.redraws.entry(id).or_default() += 1;
        }
        self.windows.window_event(event_loop, id, event);
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.windows.about_to_wait(event_loop);
        if self.step == Step::Done {
            return;
        }
        self.turns += 1;
        if self.turns > 5_000 {
            let multi = self.windows.multi.as_ref().unwrap();
            for id in multi.windows() {
                let w = multi.slot(id).unwrap();
                let native = w.native_window.as_ref().map(|n| n.id());
                eprintln!(
                    "[headed] window {:?}: presents {} redraw events {:?} last frame {:?}",
                    id,
                    w.s.presentation_sequence,
                    native.and_then(|n| self.redraws.get(&n)),
                    w.s.last_frame_profile.map(|p| (p.acquire_us, p.total_us)),
                );
            }
            eprintln!("[headed] gave up at {:?}", self.step);
            event_loop.exit();
            return;
        }
        match self.step {
            Step::Launched => self.launched(),
            Step::Settling { stable, last, next } => self.settling(event_loop, stable, last, next),
            Step::Animating { a0, b0 } => self.animating(event_loop, a0, b0),
            Step::Done => {},
        }
    }
}

fn drive_windows(control: bool) -> WindowsReadings {
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "windows")]
    {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        builder.with_any_thread(true);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        builder.with_any_thread(true);
    }
    let event_loop = builder.build().expect("an event loop");
    let animate_a = Rc::new(Cell::new(false));
    let tenant = Rc::new(RefCell::new(None));
    let mut hooks: WindowHooks<Shared, WLogic, WChild> = HostHooks::inert();
    hooks.frame = Box::new({
        let (animate_a, tenant) = (animate_a.clone(), tenant.clone());
        move |ctx| {
            if tenant.borrow().is_none() {
                *tenant.borrow_mut() = ctx.render_core.cloned();
            }
            animate_a.get() && (control || ctx.runner.window() == A)
        }
    });
    let window = |label: &'static str, size: (f64, f64)| {
        (
            window_lens(label),
            HostOptions {
                title: format!("cambium window {label}"),
                initial_logical_size: size,
                ..Default::default()
            },
        )
    };
    let mut windows = vec![window("A", (480.0, 360.0)), window("B", (720.0, 480.0))];
    if control {
        windows.push(window("C", (400.0, 300.0)));
    }
    let init = move |_: &HostWake| WindowsInit {
        state: Shared::default(),
        sheet: WSHEET.into(),
        fonts: Vec::new(),
        images: Vec::new(),
        windows,
    };
    let out = Rc::new(RefCell::new(None));
    let driver = WindowsDriver {
        windows: WinitWindows::new(&event_loop, Box::new(init), hooks),
        animate_a,
        tenant,
        control,
        before_animation: Vec::new(),
        step: Step::Launched,
        turns: 0,
        readings: WindowsReadings::default(),
        redraws: Default::default(),
        out: out.clone(),
    };
    event_loop.run_app(Box::new(driver)).expect("the event loop ran");
    let (step, readings) = out
        .borrow_mut()
        .take()
        .expect("the event loop dropped the driver");
    eprintln!("[headed] windows control={control} {readings:?}");
    assert_eq!(step, Step::Done, "the driver finished");
    readings
}

#[test]
#[ignore = "headed: opens two windows on a GPU"]
#[cfg(not(target_os = "macos"))]
fn windows() {
    let r = drive_windows(false);
    assert_eq!(r.windows, 2);
    assert_eq!(r.boots, 1, "one core for both windows");
    assert!(
        r.one_device,
        "both surfaces and the tenant share one device"
    );
    assert_eq!(
        r.sizes,
        [(480.0, 360.0), (720.0, 480.0)],
        "the windows lay out at their own sizes"
    );
    assert!(r.other_saw_click, "B shows the click A took");
    assert_eq!(r.click_frames, 1, "A presented one frame for the click");
    assert_eq!(r.boots_after_resume, 1, "the resume booted nothing");
    assert!(r.animated_frames >= 8);
    assert!(r.idle_presents_held, "B presented nothing while A animated");
    assert_eq!(r.open_after_close, 1, "closing A left one window");
    assert!(r.other_still_shown, "B is still up");
}

#[test]
#[ignore = "headed: opens four windows on a GPU"]
#[cfg(not(target_os = "macos"))]
fn windows_control() {
    let r = drive_windows(true);
    assert_eq!(r.late_boots, 2, "forgetting the core boots another");
    assert!(r.late_on_its_own_device);
    let (least, most) = (r.shared_frames.iter().min(), r.shared_frames.iter().max());
    assert!(
        least.unwrap() + 2 >= *most.unwrap(),
        "three animating windows share the frames: {:?}",
        r.shared_frames
    );
    assert_eq!(r.open_after_close, 3);
}
