//! The desktop portal, which speaks for GNOME, KDE and others.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, Once, PoisonError};
use std::time::Duration;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

use cambium::preferences::{Contrast, Motion, Preferences, Scheme};

const APPEARANCE: &str = "org.freedesktop.appearance";
const INTERFACE: &str = "org.gnome.desktop.interface";
const ACCESSIBILITY: &str = "org.gnome.desktop.a11y.interface";

/// How long a window waits for the first answer. A later one reaches it as a change.
const PATIENCE: Duration = Duration::from_millis(100);

static SAID: Mutex<Option<Preferences>> = Mutex::new(None);
static ANSWERED: Condvar = Condvar::new();

pub(super) fn read() -> Preferences {
    listen();
    let said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
    let waits = |said: &mut Option<Preferences>| said.is_none();
    let answer = ANSWERED.wait_timeout_while(said, PATIENCE, waits);
    let (said, _) = answer.unwrap_or_else(PoisonError::into_inner);
    said.unwrap_or_default()
}

pub(super) fn region() -> Option<String> {
    let set = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
    super::tag_of(&["LC_ALL", "LC_TIME", "LANG"].into_iter().find_map(set)?)
}

pub(super) fn listen() {
    static ASKS: Once = Once::new();
    ASKS.call_once(|| {
        let asks = || {
            if let Err(error) = follow() {
                eprintln!("[cambium-winit] no system preferences from the portal: {error}");
                keep(Preferences::default());
            }
        };
        let thread = std::thread::Builder::new().name("system preferences".into());
        if let Err(error) = thread.spawn(asks) {
            eprintln!("[cambium-winit] system preferences go unread: {error}");
        }
    });
}

fn follow() -> zbus::Result<()> {
    let bus = Connection::session()?;
    let portal = Proxy::new(
        &bus,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )?;
    let changes = portal.receive_signal("SettingChanged")?;
    keep(ask(&portal)?);
    for change in changes {
        let of: Option<(String, String, OwnedValue)> = change.body().deserialize().ok();
        if of.is_none_or(|(of, ..)| [APPEARANCE, INTERFACE, ACCESSIBILITY].contains(&&*of)) {
            keep(ask(&portal)?);
        }
    }
    Ok(())
}

type Settings = HashMap<String, HashMap<String, OwnedValue>>;

fn ask(portal: &Proxy<'_>) -> zbus::Result<Preferences> {
    let of = [APPEARANCE, INTERFACE, ACCESSIBILITY];
    let settings: Settings = portal.call("ReadAll", &(&of[..],))?;
    Ok(preferences(&settings))
}

fn keep(now: Preferences) {
    let before = SAID
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(now);
    ANSWERED.notify_all();
    if before != Some(now) {
        super::changed();
    }
}

fn preferences(settings: &Settings) -> Preferences {
    let said = |of: &str, name: &str| settings.get(of)?.get(name).map(|value| &**value);
    let number = |name| match said(APPEARANCE, name) {
        Some(Value::U32(number)) => *number,
        _ => 0,
    };
    let is =
        |of, name, wanted: bool| matches!(said(of, name), Some(Value::Bool(it)) if *it == wanted);
    let calm = number("reduced-motion") == 1 || is(INTERFACE, "enable-animations", false);
    let strong = number("contrast") == 1 || is(ACCESSIBILITY, "high-contrast", true);
    Preferences {
        motion: if calm { Motion::Reduced } else { Motion::Full },
        contrast: if strong {
            Contrast::More
        } else {
            Contrast::Normal
        },
        scheme: match number("color-scheme") {
            1 => Some(Scheme::Dark),
            2 => Some(Scheme::Light),
            _ => None,
        },
        text_scale: match said(INTERFACE, "text-scaling-factor") {
            Some(Value::F64(scale)) if scale.is_finite() => scale.clamp(0.5, 3.0) as f32,
            _ => 1.0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said<const N: usize>(settings: [(&str, &str, Value<'static>); N]) -> Preferences {
        let mut all = Settings::new();
        for (of, name, value) in settings {
            let value = OwnedValue::try_from(value).unwrap();
            all.entry(of.into()).or_default().insert(name.into(), value);
        }
        preferences(&all)
    }

    #[test]
    fn the_portals_words_come_first_and_gnomes_fill_in() {
        assert_eq!(said([]), Preferences::default());
        let portal = said([
            (APPEARANCE, "color-scheme", Value::U32(1)),
            (APPEARANCE, "contrast", Value::U32(1)),
            (APPEARANCE, "reduced-motion", Value::U32(1)),
        ]);
        assert_eq!(
            portal,
            Preferences {
                motion: Motion::Reduced,
                contrast: Contrast::More,
                scheme: Some(Scheme::Dark),
                text_scale: 1.0,
            }
        );
        let gnome = said([
            (APPEARANCE, "color-scheme", Value::U32(2)),
            (INTERFACE, "enable-animations", Value::Bool(false)),
            (INTERFACE, "text-scaling-factor", Value::F64(1.25)),
            (ACCESSIBILITY, "high-contrast", Value::Bool(true)),
        ]);
        assert_eq!(
            gnome,
            Preferences {
                scheme: Some(Scheme::Light),
                text_scale: 1.25,
                ..portal
            }
        );
    }

    #[test]
    fn a_value_of_another_kind_says_nothing() {
        let odd = said([
            (APPEARANCE, "contrast", Value::Str("1".into())),
            (INTERFACE, "enable-animations", Value::U32(0)),
            (INTERFACE, "text-scaling-factor", Value::F64(f64::NAN)),
        ]);
        assert_eq!(odd, Preferences::default());
    }
}
