use wasm_bindgen::prelude::wasm_bindgen;

use super::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(message: &str);
}

pub(super) fn schedule_frames<State, Logic, V>(
    host: &Rc<RefCell<Host<State, Logic, V>>>,
    mirror: MirrorHandle,
    window: &WebWindow,
    bridge: Rc<WakeBridge>,
    lifetime: &MountLifetime,
    lost_pending: Rc<Cell<bool>>,
    restore_pending: Rc<Cell<bool>>,
    generation: Rc<Cell<cambium_rootstock::ContextGeneration>>,
) -> Result<(), String>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let browser = web_sys::window().ok_or("no window")?;
    let frame: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let next = frame.clone();
    let request = Rc::new(std::cell::Cell::new(None::<i32>));
    let cleanup_request = request.clone();
    let cleanup_frame = frame.clone();
    let cleanup_browser = browser.clone();
    let cleanup_lifetime = lifetime.clone();
    lifetime.on_dispose(move || {
        if let Some(id) = cleanup_request.take() {
            let _ = cleanup_browser.cancel_animation_frame(id);
        }
        cleanup_lifetime.raf_pending(false);
        drop(cleanup_frame.borrow_mut().take());
    });
    let initial_request = request.clone();
    let frame_lifetime = lifetime.clone();
    let host = host.clone();
    let window = window.clone();
    let mut last_size = window.physical_size();
    let mut attempts = 0u64;
    let mut stands_still = false;

    *next.borrow_mut() = Some(Closure::new(move |timestamp_ms: f64| {
        request.set(None);
        frame_lifetime.raf_pending(false);
        if !frame_lifetime.admitted() {
            return;
        }
        let _keep_bridge = &bridge;
        recovery::drain(&host, &window);
        if let Ok(mut host) = host.try_borrow_mut() {
            if lost_pending.replace(false) {
                host.lose_presentation_context();
            }
            if restore_pending.get()
                && let Some(driver) = host.s.presentation_driver.as_mut()
            {
                match driver.restore() {
                    Ok(true) => {
                        generation.set(driver.generation());
                        restore_pending.set(false);
                        window.request_redraw();
                    },
                    Ok(false) => {},
                    Err(error) => {
                        restore_pending.set(false);
                        host.refuse_presentation(error);
                    },
                }
            }
            let size = window.physical_size();
            if size != last_size {
                last_size = size;
                resize(&mut host, &window, size);
                window.request_redraw();
            }
            host.run_wakes(cambium_rootstock::Instant::now());
            if !host.s.hidden && poll_quality(&mut host) && window.take_pending_frame() {
                draw_at(&mut host, timestamp_ms);
                let refused = host.s.last_presentation_failure.as_ref();
                if let Some(reason) = refused.filter(|_| !stands_still) {
                    console_error(&format!(
                        "Cambium could not draw this page, so its last picture stays: {reason}"
                    ));
                }
                stands_still = refused.is_some();
                mirror.show(&host);
                if window
                    .canvas()
                    .has_attribute("data-presentation-diagnostics")
                {
                    attempts = attempts.saturating_add(1);
                    let _ = window
                        .canvas()
                        .set_attribute("data-redraw-attempts", &attempts.to_string());
                    let _ = window.canvas().set_attribute(
                        "data-last-presentation-failure",
                        &host
                            .s
                            .last_presentation_failure
                            .as_ref()
                            .map_or_else(|| "None".to_owned(), ToString::to_string),
                    );
                    let _ = window.canvas().set_attribute(
                        "data-last-producer-profile",
                        &format!("{:?}", host.frame_profile().map(|p| p.producers)),
                    );
                }
            }
        }
        if let Some(browser) = web_sys::window()
            && let Some(callback) = frame.borrow().as_ref()
        {
            if frame_lifetime.admitted() {
                if let Ok(id) = browser.request_animation_frame(callback.as_ref().unchecked_ref()) {
                    request.set(Some(id));
                    frame_lifetime.raf_pending(true);
                }
            }
        }
    }));

    let callback = next.borrow();
    let callback = callback.as_ref().ok_or("frame closure")?;
    let id = browser
        .request_animation_frame(callback.as_ref().unchecked_ref())
        .map_err(|_| "could not schedule frames".to_string())?;
    initial_request.set(Some(id));
    lifetime.raf_pending(true);
    Ok(())
}

fn poll_quality<State, Logic, V>(host: &mut Host<State, Logic, V>) -> bool
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    if host.s.presentation_driver.is_some() {
        return true;
    }
    let quality = host.s.shared.render_core.as_ref().map(|core| {
        core.try_renderer().and_then(|renderer| {
            renderer.poll_vello_curve_quality().map_err(|error| {
                genet_render_host::RasterizeFailure::ProviderError(std::sync::Arc::new(error))
            })
        })
    });
    match quality {
        Some(Ok(Some((pending, _)))) => pending == 0,
        Some(Err(error)) => {
            host.refuse_rasterization(error, None);
            false
        },
        _ => true,
    }
}

pub(crate) fn draw<State, Logic, V>(host: &mut Host<State, Logic, V>)
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let timestamp_ms = web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |performance| performance.now());
    draw_at(host, timestamp_ms);
}

fn draw_at<State, Logic, V>(host: &mut Host<State, Logic, V>, timestamp_ms: f64)
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    if host.s.hidden {
        let (width, height) = host.logical_size();
        host.relayout(width, height);
        host.sync_a11y();
        return;
    }
    if !poll_quality(host) {
        host.sync_a11y();
        if let Some(window) = &host.s.window {
            window.request_redraw();
        }
        return;
    }
    let timestamp =
        std::time::Duration::try_from_secs_f64(timestamp_ms / 1000.0).unwrap_or_default();
    host.redraw_at(timestamp);
    host.sync_a11y();
    host.with_ctx(cambium_rootstock::Hook::AfterFrame);
}

pub(crate) fn resize<State, Logic, V>(
    host: &mut Host<State, Logic, V>,
    window: &WebWindow,
    size: (u32, u32),
) where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    if size.0 > 0
        && size.1 > 0
        && let Some(surface) = host.s.surface.as_mut()
    {
        window.canvas().set_width(size.0);
        window.canvas().set_height(size.1);
        surface.resize(size.0, size.1);
    }
    if size.0 > 0
        && size.1 > 0
        && let Some(driver) = host.s.presentation_driver.as_mut()
    {
        if driver.backend() == cambium_rootstock::PresentationBackend::Wgpu {
            window.canvas().set_width(size.0);
            window.canvas().set_height(size.1);
        }
        if let Err(error) = driver.resize(size.0, size.1) {
            host.refuse_presentation(error);
        }
    }
}
