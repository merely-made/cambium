use crate::input::{
    CompositionKind, composition_from_dom, key_press_from_dom, wheel_delta_from_dom,
};
use crate::{
    MountLifetime, WHEEL_LINE_PX, WHEEL_PAGE_PX, a11y::MirrorHandle, menu::MenuGate, mount::draw,
    surface::WebWindow,
};
use cambium_rootstock::{
    A11yAction, A11yDispatch, A11yRequest, Host, HostWindow, Instant, PressCadence,
    meristem_bounds::RootView,
};
use std::rc::Rc;
use wasm_bindgen::prelude::Closure;
use web_sys::HtmlCanvasElement;

mod fields;
use fields::KeyGoes;

pub(crate) type InputTarget<State, Logic, V> =
    Rc<dyn Fn(&mut dyn FnMut(&mut Host<State, Logic, V>))>;

fn reader_act<State, Logic, V>(
    host: &InputTarget<State, Logic, V>,
    mirror: &MirrorHandle,
    request: A11yRequest,
) -> Option<A11yDispatch>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let mut said = None;
    host(&mut |host| {
        let results = host.apply_a11y_requests(std::slice::from_ref(&request));
        said = results.first().copied();
        draw(host);
        mirror.show(host);
    });
    said
}

fn on_key<State, Logic, V>(
    host: &InputTarget<State, Logic, V>,
    mirror: &MirrorHandle,
    window: &WebWindow,
    gate: &MenuGate,
) -> impl FnMut(web_sys::KeyboardEvent) + 'static
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let h = host.clone();
    let m = mirror.clone();
    let w = window.clone();
    let gate = gate.clone();
    move |e: web_sys::KeyboardEvent| {
        let press = key_press_from_dom(&e);
        let field = m.field_of(e.target()).map(|(_, field)| field);
        let goes = fields::key_goes(&e, &press, field.as_ref());
        if goes == KeyGoes::ToBrowser {
            return;
        }
        gate.reset();
        let mut leaves = None;
        h(&mut |host| {
            if let Some(runner) = &mut host.s.runner {
                runner.set_focus_exits(true);
            }
            host.key(&press);
            if let Some(runner) = &mut host.s.runner {
                leaves = runner.take_focus_exit();
            }
            m.show(host);
            if press.opens_context_menu() {
                gate.opened(host.took_context_menu(), e.time_stamp());
            }
        });
        // Past the last control, or back before the first, Tab goes on in the page.
        match leaves {
            Some(exit) => m.leave(exit),
            None if goes == KeyGoes::ToApp => e.prevent_default(),
            None => {},
        }
        w.request_redraw();
    }
}

pub(crate) fn install_listeners<State, Logic, V>(
    canvas: &HtmlCanvasElement,
    mirror: &MirrorHandle,
    host: &InputTarget<State, Logic, V>,
    window: &WebWindow,
    lifetime: &MountLifetime,
) -> Result<(), String>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    fn local(canvas: &HtmlCanvasElement, x: i32, y: i32, zoom: f32) -> (f32, f32) {
        let rect = canvas.get_bounding_client_rect();
        (
            ((x as f64 - rect.x()) as f32) / zoom,
            ((y as f64 - rect.y()) as f32) / zoom,
        )
    }

    macro_rules! listen {
        ($target:expr, $name:literal, $ty:ty, $handler:expr) => {{
            let listener_lifetime = lifetime.clone();
            #[allow(unused_mut)]
            let mut handler = $handler;
            let closure = Closure::<dyn FnMut($ty)>::new(move |event| {
                if listener_lifetime.admitted() {
                    handler(event);
                }
            });
            let callback = closure.as_ref().clone();
            lifetime.listen($target.as_ref(), $name, &callback, move || drop(closure))?;
        }};
    }

    let gate = MenuGate::default();
    let h = host.clone();
    let c = canvas.clone();
    let w = window.clone();
    let g = gate.clone();
    let mut presses = PressCadence::default();
    listen!(
        canvas,
        "pointerdown",
        web_sys::PointerEvent,
        move |e: web_sys::PointerEvent| {
            g.reset();
            h(&mut |host| {
                host.s.pointer_id = e.pointer_id();
                host.s.modifiers = cambium_rootstock::Modifiers {
                    shift: e.shift_key(),
                    ctrl: e.ctrl_key(),
                    alt: e.alt_key(),
                    meta: e.meta_key(),
                };
                let (x, y) = local(&c, e.client_x(), e.client_y(), host.ui_zoom());
                if e.pointer_type() == "touch" {
                    e.prevent_default();
                    let _ = c.set_pointer_capture(e.pointer_id());
                    host.touch_start(e.pointer_id(), x, y, e.time_stamp());
                    w.request_redraw();
                    return;
                }
                host.pointer_moved(x, y);
                match e.button() {
                    0 => host.press_again(presses.press((x, y), Instant::now())),
                    1 => host.pointer_press(cambium::PointerButton::Auxiliary),
                    2 => {
                        host.secondary_press();
                        g.opened(host.took_context_menu(), e.time_stamp());
                    },
                    _ => return,
                }
                let _ = c.set_pointer_capture(e.pointer_id());
                w.request_redraw();
            });
        }
    );

    let h = host.clone();
    let c = canvas.clone();
    let w = window.clone();
    listen!(
        canvas,
        "pointermove",
        web_sys::PointerEvent,
        move |e: web_sys::PointerEvent| {
            h(&mut |host| {
                host.s.pointer_id = e.pointer_id();
                host.s.modifiers = cambium_rootstock::Modifiers {
                    shift: e.shift_key(),
                    ctrl: e.ctrl_key(),
                    alt: e.alt_key(),
                    meta: e.meta_key(),
                };
                let (x, y) = local(&c, e.client_x(), e.client_y(), host.ui_zoom());
                if e.pointer_type() == "touch" {
                    e.prevent_default();
                    host.touch_move(e.pointer_id(), x, y, e.time_stamp());
                    w.request_redraw();
                    return;
                }
                host.pointer_moved(x, y);
                w.request_redraw();
            });
        }
    );

    let h = host.clone();
    let m = mirror.clone();
    let c = canvas.clone();
    let w = window.clone();
    listen!(
        canvas,
        "pointerup",
        web_sys::PointerEvent,
        move |e: web_sys::PointerEvent| {
            let touch = e.pointer_type() != "mouse" && e.button() == 0;
            h(&mut |host| {
                host.s.pointer_id = e.pointer_id();
                host.s.modifiers = cambium_rootstock::Modifiers {
                    shift: e.shift_key(),
                    ctrl: e.ctrl_key(),
                    alt: e.alt_key(),
                    meta: e.meta_key(),
                };
                let (x, y) = local(&c, e.client_x(), e.client_y(), host.ui_zoom());
                if e.pointer_type() == "touch" {
                    let _ = c.release_pointer_capture(e.pointer_id());
                    host.touch_end(e.pointer_id(), x, y, e.time_stamp());
                    w.request_redraw();
                    draw(host);
                    return;
                }
                host.pointer_moved(x, y);
                match e.button() {
                    0 => host.release(),
                    1 => host.release_button(cambium::PointerButton::Auxiliary),
                    2 => host.release_button(cambium::PointerButton::Secondary),
                    _ => return,
                }
                let _ = c.release_pointer_capture(e.pointer_id());
                w.request_redraw();
                if touch {
                    draw(host);
                }
            });
            if touch {
                m.call_keyboard();
            }
        }
    );

    let h = host.clone();
    let w = window.clone();
    listen!(
        canvas,
        "pointerleave",
        web_sys::PointerEvent,
        move |_: web_sys::PointerEvent| {
            h(&mut |host| host.pointer_left());
            w.request_redraw();
        }
    );

    let h = host.clone();
    let w = window.clone();
    listen!(
        canvas,
        "pointercancel",
        web_sys::PointerEvent,
        move |e: web_sys::PointerEvent| {
            h(&mut |host| {
                if e.pointer_type() == "touch" {
                    host.touch_cancel(e.pointer_id());
                    w.request_redraw();
                    return;
                }
                if host.holds_pointer(e.pointer_id()) {
                    host.cancel_pointer();
                    w.request_redraw();
                }
            });
        }
    );

    let h = host.clone();
    let c = canvas.clone();
    let w = window.clone();
    let g = gate.clone();
    listen!(
        canvas,
        "contextmenu",
        web_sys::MouseEvent,
        move |e: web_sys::MouseEvent| {
            let taken = g.follow(e.time_stamp()).unwrap_or_else(|| {
                let mut taken = false;
                h(&mut |host| {
                    let (x, y) = local(&c, e.client_x(), e.client_y(), host.ui_zoom());
                    host.pointer_moved(x, y);
                    host.secondary_press();
                    host.release_button(cambium::PointerButton::Secondary);
                    taken = host.took_context_menu();
                    w.request_redraw();
                });
                taken
            });
            if taken {
                e.prevent_default();
            }
        }
    );

    macro_rules! listen_non_passive {
        ($target:expr, $name:literal, $ty:ty, $handler:expr) => {{
            let listener_lifetime = lifetime.clone();
            #[allow(unused_mut)]
            let mut handler = $handler;
            let closure = Closure::<dyn FnMut($ty)>::new(move |event| {
                if listener_lifetime.admitted() {
                    handler(event);
                }
            });
            let callback = closure.as_ref().clone();
            lifetime.listen_non_passive($target.as_ref(), $name, &callback, move || {
                drop(closure)
            })?;
        }};
    }

    let h = host.clone();
    let c = canvas.clone();
    let w = window.clone();
    listen_non_passive!(
        canvas,
        "wheel",
        web_sys::WheelEvent,
        move |e: web_sys::WheelEvent| {
            e.prevent_default();
            let (dx, dy) = wheel_delta_from_dom(&e, WHEEL_LINE_PX, WHEEL_PAGE_PX);
            h(&mut |host| {
                host.s.modifiers = cambium_rootstock::Modifiers {
                    shift: e.shift_key(),
                    ctrl: e.ctrl_key(),
                    alt: e.alt_key(),
                    meta: e.meta_key(),
                };
                let (x, y) = local(&c, e.client_x(), e.client_y(), host.ui_zoom());
                host.wheel_at(x, y, dx, dy);
                w.request_redraw();
            });
        }
    );

    let root = &mirror.root;
    listen!(
        canvas,
        "keydown",
        web_sys::KeyboardEvent,
        on_key(host, mirror, window, &gate)
    );
    listen!(
        root,
        "keydown",
        web_sys::KeyboardEvent,
        on_key(host, mirror, window, &gate)
    );

    let key_targets: [&web_sys::EventTarget; 2] = [canvas.as_ref(), root.as_ref()];
    for target in key_targets {
        let h = host.clone();
        let release_lifetime = lifetime.clone();
        let release =
            Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |e: web_sys::KeyboardEvent| {
                if !release_lifetime.admitted() {
                    return;
                }
                let key = key_press_from_dom(&e).key;
                h(&mut |host| {
                    host.key_released(&key);
                });
            });
        let callback = release.as_ref().clone();
        lifetime.listen(target, "keyup", &callback, move || drop(release))?;
    }

    let targets: [&web_sys::EventTarget; 2] = [canvas.as_ref(), root.as_ref()];
    for target in targets {
        for (name, kind) in [
            ("compositionstart", CompositionKind::Start),
            ("compositionupdate", CompositionKind::Update),
            ("compositionend", CompositionKind::End),
        ] {
            let h = host.clone();
            let m = mirror.clone();
            let w = window.clone();
            let listener_lifetime = lifetime.clone();
            let closure = Closure::<dyn FnMut(web_sys::CompositionEvent)>::new(
                move |e: web_sys::CompositionEvent| {
                    if !listener_lifetime.admitted() || m.field_of(e.target()).is_some() {
                        return;
                    }
                    h(&mut |host| {
                        host.ime(composition_from_dom(kind, e.data().unwrap_or_default()));
                    });
                    w.request_redraw();
                },
            );
            let callback = closure.as_ref().clone();
            lifetime.listen(target, name, &callback, move || drop(closure))?;
        }
    }

    let h = host.clone();
    let m = mirror.clone();
    listen!(
        root,
        "click",
        web_sys::MouseEvent,
        move |e: web_sys::MouseEvent| {
            if let Some(request) = m.press_of(e.target()) {
                reader_act(&h, &m, request);
            }
        }
    );
    let h = host.clone();
    let m = mirror.clone();
    listen!(
        root,
        "contextmenu",
        web_sys::MouseEvent,
        move |e: web_sys::MouseEvent| {
            let taken = gate.follow(e.time_stamp()).unwrap_or_else(|| {
                let request = m.request_of(e.target(), A11yAction::ShowContextMenu);
                let said = request.and_then(|request| reader_act(&h, &m, request));
                said == Some(A11yDispatch::Handled)
            });
            if taken {
                e.prevent_default();
            }
        }
    );
    let h = host.clone();
    let m = mirror.clone();
    let focus_lifetime = lifetime.clone();
    let focus_listener =
        Closure::<dyn Fn(web_sys::FocusEvent)>::new(move |e: web_sys::FocusEvent| {
            if !focus_lifetime.admitted() {
                return;
            }
            if m.moving.get() {
                return;
            }
            if let Some(request) = m.request_of(e.target(), A11yAction::Focus) {
                reader_act(&h, &m, request);
            }
        });
    let callback = focus_listener.as_ref().clone();
    lifetime.listen(root.as_ref(), "focusin", &callback, move || {
        drop(focus_listener)
    })?;

    let m = mirror.clone();
    listen!(
        canvas,
        "focus",
        web_sys::FocusEvent,
        move |_: web_sys::FocusEvent| m.take_focus()
    );

    fields::listen(mirror, host, window, lifetime)?;

    // The mirror beside it is where Tab stops. A press still has to give it the focus.
    let _ = canvas.set_attribute("tabindex", "-1");
    Ok(())
}
