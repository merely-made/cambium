//! What a person has set for every app: less motion, more contrast, light or dark, larger text.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};

use cambium::preferences::Preferences;

#[cfg_attr(windows, path = "preferences/windows.rs")]
#[cfg_attr(target_os = "macos", path = "preferences/macos.rs")]
#[cfg_attr(target_os = "linux", path = "preferences/linux.rs")]
#[cfg_attr(target_arch = "wasm32", path = "preferences/web.rs")]
#[cfg_attr(
    not(any(
        windows,
        target_os = "macos",
        target_os = "linux",
        target_arch = "wasm32"
    )),
    path = "preferences/silent.rs"
)]
mod platform;

/// What the system says now. What it doesn't say stays at its default.
pub fn of_the_system() -> Preferences {
    platform::read()
}

/// The language and the place that a person wants dates written for, as a tag of BCP 47 such as
/// `de-CH`. `DateFormat::of_locale` takes it. None where the system doesn't say.
pub fn region() -> Option<String> {
    platform::region().filter(|tag| !tag.is_empty())
}

/// The tag for a name such as `de_CH.UTF-8`.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn tag_of(name: &str) -> Option<String> {
    let name = name.split(['.', '@']).next()?;
    (!matches!(name, "" | "C" | "POSIX")).then(|| name.replace('_', "-"))
}

type Notify = Arc<dyn Fn() + Send + Sync>;

static WATCHES: Mutex<Vec<(u64, Notify)>> = Mutex::new(Vec::new());

fn watches() -> MutexGuard<'static, Vec<(u64, Notify)>> {
    WATCHES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends the watch when it is dropped.
#[derive(Debug)]
#[must_use]
pub struct Watch(u64);

/// Calls `notify` when the system's preferences may have changed, on whatever thread hears of it.
pub fn watch(notify: Notify) -> Watch {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    static LISTENS: Once = Once::new();
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    watches().push((id, notify));
    LISTENS.call_once(platform::listen);
    Watch(id)
}

impl Drop for Watch {
    fn drop(&mut self) {
        watches().retain(|(id, _)| *id != self.0);
    }
}

#[cfg_attr(
    not(any(
        windows,
        target_os = "macos",
        target_os = "linux",
        target_arch = "wasm32"
    )),
    expect(dead_code, reason = "nothing listens here")
)]
fn changed() {
    let told: Vec<Notify> = watches().iter().map(|(_, notify)| notify.clone()).collect();
    for notify in told {
        notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn the_region_is_a_tag() {
        assert_eq!(tag_of("de_CH.UTF-8@euro").as_deref(), Some("de-CH"));
        assert_eq!(tag_of("en_US@rg=dezzzz").as_deref(), Some("en-US"));
        assert_eq!(tag_of("fr").as_deref(), Some("fr"));
        for nothing in ["", "C", "C.UTF-8", "POSIX"] {
            assert_eq!(tag_of(nothing), None, "{nothing:?}");
        }
        if let Some(region) = region() {
            let mut parts = region.split('-');
            assert!(parts.all(|part| !part.is_empty()), "{region}");
        }
    }

    #[test]
    fn a_watch_ends_when_it_is_dropped() {
        let counter = || {
            let heard = Arc::new(AtomicUsize::new(0));
            let counts = heard.clone();
            let watch = watch(Arc::new(move || {
                counts.fetch_add(1, Ordering::SeqCst);
            }));
            (heard, watch)
        };
        let (first, first_watch) = counter();
        let (second, _second_watch) = counter();
        changed();
        assert!(first.load(Ordering::SeqCst) > 0);
        drop(first_watch);
        let (at_drop, before) = (first.load(Ordering::SeqCst), second.load(Ordering::SeqCst));
        changed();
        assert_eq!(first.load(Ordering::SeqCst), at_drop);
        assert!(second.load(Ordering::SeqCst) > before);
    }

    #[test]
    fn the_system_answers_with_something_an_app_can_use() {
        let said = of_the_system();
        assert!((0.5..=4.0).contains(&said.text_scale), "{said:?}");
    }
}
