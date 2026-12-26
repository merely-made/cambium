//! Whether the browser's keyboard is with the app, and what in it a reader or Tab gave it to.
use super::*;
use wasm_bindgen::JsCast;
use web_sys::{EventTarget, FocusEvent};

pub(super) fn listen<State, Logic, V>(
    canvas: &HtmlCanvasElement,
    mirror: &MirrorHandle,
    host: &InputTarget<State, Logic, V>,
    lifetime: &MountLifetime,
) -> Result<(), String>
where
    State: 'static,
    Logic: FnMut(&State) -> V + 'static,
    V: RootView<State>,
{
    let on = |target: &EventTarget, name: &str, mut act: Box<dyn FnMut(FocusEvent)>| {
        let admitted = lifetime.clone();
        let closure = Closure::<dyn FnMut(FocusEvent)>::new(move |event| {
            if admitted.admitted() {
                act(event);
            }
        });
        let callback = closure.as_ref().clone();
        lifetime.listen(target, name, &callback, move || drop(closure))
    };
    let here = {
        let host = host.clone();
        move |here| host(&mut |host| host.set_window_focus(here))
    };
    let holds = {
        let (canvas, root) = (canvas.clone(), mirror.root.clone());
        move |target: Option<EventTarget>| {
            let node = target.and_then(|target| target.dyn_into::<web_sys::Node>().ok());
            node.is_some_and(|node| canvas.is_same_node(Some(&node)) || root.contains(Some(&node)))
        }
    };
    let document = canvas.owner_document();
    here(holds(
        document
            .and_then(|document| document.active_element())
            .map(Into::into),
    ));

    let (h, m, now) = (host.clone(), mirror.clone(), here.clone());
    let into = move |event: FocusEvent| {
        if m.moving.get() {
            return;
        }
        now(true);
        if let Some(request) = m.request_of(event.target(), A11yAction::Focus) {
            reader_act(&h, &m, request);
        }
    };
    on(&mirror.root, "focusin", Box::new(into))?;

    let (m, now) = (mirror.clone(), here.clone());
    let out = move |event: FocusEvent| {
        if !m.moving.get() && !holds(event.related_target()) {
            now(false);
        }
    };
    on(&mirror.root, "focusout", Box::new(out))?;

    let m = mirror.clone();
    let press = move |_: FocusEvent| {
        m.take_focus();
        here(true);
    };
    on(canvas, "focus", Box::new(press))
}
