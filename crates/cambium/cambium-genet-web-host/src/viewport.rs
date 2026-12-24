use crate::a11y::MirrorHandle;
use crate::events::{InputTarget, install_listeners};
use crate::mount::{draw, resize};
use crate::presentation::boot::{self, WebGpuFactory};
use crate::{DomAccessibility, MountLifetime, Mounted, WebFileChooser, WebSurface, WebWindow};
use cambium::RunnerProjection;
use cambium_rootstock::{
    Host, HostHooks, HostOptions, HostState, PresentationChoice, ScriptedDom,
    meristem_bounds::RootView,
};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::HtmlCanvasElement;

type Owner<State, Logic, V> = RefCell<Host<State, Logic, V>>;

struct View<State: 'static, Logic, V>
where
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    owner: Weak<Owner<State, Logic, V>>,
    host: Owner<State, Logic, V>,
    projection: RefCell<Option<RunnerProjection<State, Logic, V>>>,
    window: WebWindow,
    mirror: MirrorHandle,
    size: Cell<(u32, u32)>,
    timer: Cell<Option<i32>>,
    lifetime: MountLifetime,
}

pub struct WebViewport<State: 'static, Logic, V>
where
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    view: Rc<View<State, Logic, V>>,
}

impl<State, Logic, V> Mounted<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn viewport(
        &self,
        canvas: HtmlCanvasElement,
        label: String,
        logic: Logic,
        hooks: HostHooks<State, Logic, V>,
    ) -> impl Future<Output = Result<WebViewport<State, Logic, V>, String>> + use<State, Logic, V>
    {
        let owner = self.host().clone();
        let lifetime = self.lifetime().clone();
        let active = self.viewport_active.clone();
        let primary = self.window().canvas().clone();
        async move {
            lifetime.check()?;
            if primary == canvas || !canvas.is_connected() {
                return Err("A viewport needs its own attached canvas".into());
            }
            if active.replace(true) {
                return Err("A second viewport is already mounted".into());
            }
            let child = MountLifetime::with_liveness({
                let lifetime = lifetime.clone();
                let canvas = canvas.clone();
                move || lifetime.admitted() && canvas.is_connected()
            });
            child.on_dispose(move || active.set(false));
            let result = child
                .startup(View::open(
                    owner,
                    canvas,
                    label,
                    logic,
                    hooks,
                    child.clone(),
                ))
                .await?;
            match result {
                Ok(view) => {
                    let weak = Rc::downgrade(&view);
                    lifetime.on_dispose(move || {
                        if let Some(view) = weak.upgrade() {
                            view.lifetime.dispose();
                        }
                    });
                    Ok(WebViewport { view })
                },
                Err(error) => {
                    child.dispose();
                    Err(error)
                },
            }
        }
    }
}

impl<State, Logic, V> View<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    async fn open(
        owner: Rc<Owner<State, Logic, V>>,
        canvas: HtmlCanvasElement,
        label: String,
        logic: Logic,
        hooks: HostHooks<State, Logic, V>,
        lifetime: MountLifetime,
    ) -> Result<Rc<Self>, String> {
        let (options, core, wake) = {
            let parent = owner.try_borrow().map_err(|_| "The owner is dispatching")?;
            let core = parent.s.shared.render_core.clone();
            let options = HostOptions {
                title: label.clone(),
                presentation_choice: if core.is_some() {
                    PresentationChoice::WebGpu
                } else {
                    PresentationChoice::WebGl2
                },
                wgpu_portable_scene: parent.options.wgpu_portable_scene,
                force_full_dom_layout: parent.options.force_full_dom_layout,
                ui_zoom: parent.user_zoom(),
                vector_images: parent.options.vector_images.clone(),
                spatial_focus: parent.options.spatial_focus,
                ..Default::default()
            };
            (options, core, parent.wake.clone())
        };
        let mut factory: WebGpuFactory = Box::new(move |canvas, width, height, _| {
            let core = core.clone();
            Box::pin(async move {
                let core = core.ok_or("The shared rendering device is unavailable")?;
                if width.max(height) > core.device().limits().max_texture_dimension_2d {
                    return Err("Viewport exceeds the shared device limit".into());
                }
                WebSurface::from_core(canvas, core, width, height)
            })
        });
        let mut selected = boot::select(
            canvas.clone(),
            options.presentation_choice,
            &*options.netrender,
            &mut factory,
            options.wgpu_portable_scene,
        )
        .await?;
        if let Err(error) = lifetime.check() {
            if let Some(driver) = &mut selected.driver {
                driver.dispose();
            }
            return Err(error);
        }
        let window = WebWindow::new(canvas.clone());
        let mut state = HostState::new();
        state.presentation_driver = selected.driver;
        state.window = Some(Box::new(window.clone()));
        let accessibility = DomAccessibility::new(canvas.clone(), label)?;
        let mirror = accessibility.handle();
        let cleanup = mirror.root.clone();
        lifetime.on_dispose(move || cleanup.remove());
        state.a11y = Some(Box::new(accessibility));
        state.files = Some(Box::new(WebFileChooser::new_with_lifetime(
            &canvas, &lifetime,
        )?));
        let projection = owner
            .try_borrow_mut()
            .map_err(|_| "The owner is dispatching")?
            .s
            .runner
            .as_mut()
            .ok_or("The owner has no active runner")?
            .project(Rc::new(RefCell::new(ScriptedDom::new())), logic);
        let view = Rc::new(Self {
            owner: Rc::downgrade(&owner),
            host: RefCell::new(Host::new(options, None, hooks, state, wake)),
            projection: RefCell::new(Some(projection)),
            size: Cell::new(window.physical_size()),
            timer: Cell::new(None),
            window,
            mirror: mirror.clone(),
            lifetime: lifetime.clone(),
        });
        let weak = Rc::downgrade(&view);
        let target: InputTarget<State, Logic, V> = Rc::new(move |handle| {
            if let Some(view) = weak.upgrade() {
                view.turn(true, |host| handle(host));
                view.come_back();
            }
        });
        install_listeners(&canvas, &mirror, &target, &view.window, &lifetime)?;
        lifetime.activate()?;
        Ok(view)
    }

    /// The page draws this view only when asked. What waits in it needs a timer of its own.
    fn come_back(self: &Rc<Self>) {
        let now = cambium_rootstock::Instant::now();
        let wait = self.turn(false, |host| host.run_wakes(now)).flatten();
        let Some(browser) = web_sys::window() else {
            return;
        };
        if let Some(timer) = self.timer.take() {
            browser.clear_timeout_with_handle(timer);
        }
        let Some(wait) = wait else {
            return;
        };
        let weak = Rc::downgrade(self);
        let due = Closure::once_into_js(move || {
            if let Some(view) = weak.upgrade() {
                view.turn(true, |host| {
                    host.run_wakes(cambium_rootstock::Instant::now())
                });
                view.come_back();
            }
        });
        let wait = wait.as_secs_f64() * 1000.0;
        let timer = browser.set_timeout_with_callback_and_timeout_and_arguments_0(
            due.unchecked_ref(),
            wait.ceil() as i32,
        );
        self.timer.set(timer.ok());
    }

    fn turn<R>(
        &self,
        input: bool,
        task: impl FnOnce(&mut Host<State, Logic, V>) -> R,
    ) -> Option<R> {
        self.lifetime.check().ok()?;
        let owner = self.owner.upgrade()?;
        let mut owner = owner.try_borrow_mut().ok()?;
        let mut viewport = self.host.try_borrow_mut().ok()?;
        let mut projection = self.projection.try_borrow_mut().ok()?;
        let result = owner.with_viewport(&mut viewport, projection.as_mut()?, task)?;
        if input {
            owner.s.runner.as_mut()?.update(|_| {});
            owner.s.window.as_ref()?.request_redraw();
        }
        Some(result)
    }
}

impl<State, Logic, V> WebViewport<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    pub fn draw(&self) -> Result<bool, String> {
        let view = &self.view;
        view.lifetime.check()?;
        let size = view.window.physical_size();
        if size.0 == 0 || size.1 == 0 {
            return Ok(false);
        }
        view.turn(false, |host| {
            if let Some(core) = &host.s.shared.render_core
                && size.0.max(size.1) > core.device().limits().max_texture_dimension_2d
            {
                return Err("Viewport exceeds the shared device limit".into());
            }
            if view.size.replace(size) != size {
                resize(host, &view.window, size);
            }
            host.s
                .runner
                .as_mut()
                .ok_or("Viewport unavailable")?
                .update(|_| {});
            draw(host);
            view.mirror.show(host);
            if let Some(error) = &host.s.last_presentation_failure {
                return Err(error.to_string());
            }
            Ok(host.s.last_redraw_presentation.is_some())
        })
        .ok_or("The viewport is unavailable")?
    }

    pub fn window(&self) -> &WebWindow {
        &self.view.window
    }
}

impl<State, Logic, V> Drop for View<State, Logic, V>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    fn drop(&mut self) {
        self.lifetime.dispose();
        if let Some(driver) = &mut self.host.get_mut().s.presentation_driver {
            driver.dispose();
        }
        if let Some(projection) = self.projection.get_mut().take() {
            projection.teardown();
        }
        let owner = self.owner.clone();
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(owner) = owner.upgrade()
                && let Ok(mut host) = owner.try_borrow_mut()
            {
                host.release_viewport();
            }
        });
    }
}
