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
