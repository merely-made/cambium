use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{EventTarget, HtmlElement, MediaQueryList, Window};

use cambium::preferences::{Contrast, Motion, Preferences, Scheme};

const CALM: &str = "(prefers-reduced-motion: reduce)";
const STRONG: &str = "(prefers-contrast: more)";
const FORCED: &str = "(forced-colors: active)";
const DARK: &str = "(prefers-color-scheme: dark)";

pub(super) fn read() -> Preferences {
    let Some(window) = web_sys::window() else {
        return Preferences::default();
    };
    let is = |query| asked(&window, query).is_some_and(|list| list.matches());
    Preferences {
        motion: if is(CALM) {
            Motion::Reduced
        } else {
            Motion::Full
        },
        contrast: if is(FORCED) {
            Contrast::Forced
        } else if is(STRONG) {
            Contrast::More
        } else {
            Contrast::Normal
        },
        scheme: Some(if is(DARK) {
            Scheme::Dark
        } else {
            Scheme::Light
        }),
        text_scale: text_scale(&window).unwrap_or(1.0),
    }
}

pub(super) fn region() -> Option<String> {
    web_sys::window()?.navigator().language()
}

fn asked(window: &Window, query: &str) -> Option<MediaQueryList> {
    window.match_media(query).ok().flatten()
}

/// `medium` is the size that a person sets in the browser. It is 16 px until then.
fn text_scale(window: &Window) -> Option<f32> {
    let document = window.document()?;
    let probe: HtmlElement = document.create_element("span").ok()?.dyn_into().ok()?;
    probe
        .set_attribute("style", "all:initial;position:absolute;font-size:medium")
        .ok()?;
    document.body()?.append_child(&probe).ok()?;
    let style = window.get_computed_style(&probe).ok().flatten();
    let size = style.and_then(|style| style.get_property_value("font-size").ok());
    probe.remove();
    let size: f32 = size?.strip_suffix("px")?.parse().ok()?;
    Some((size / 16.0).clamp(0.5, 4.0))
}

pub(super) fn listen() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let hears: Closure<dyn FnMut()> = Closure::new(super::changed);
    let hear = |target: &EventTarget, event| {
        let _ = target.add_event_listener_with_callback(event, hears.as_ref().unchecked_ref());
    };
    for query in [CALM, STRONG, FORCED, DARK] {
        // A list that nothing holds may be gone before it hears of anything.
        if let Some(list) = asked(&window, query) {
            hear(&list, "change");
            std::mem::forget(list);
        }
    }
    // The text size has no event. Whoever changed it comes back to the page.
    hear(&window, "focus");
    hears.forget();
}
