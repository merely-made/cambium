use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Globalization::{
    GetLocaleInfoEx, GetUserDefaultLocaleName, LOCALE_IFIRSTDAYOFWEEK, LOCALE_RETURN_NUMBER,
};
use windows_sys::Win32::Graphics::Gdi::{COLOR_WINDOW, GetSysColor};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
    RRF_RT_REG_DWORD, RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SystemParametersInfoW,
};
use windows_sys::core::{BOOL, PCWSTR, w};

use cambium::preferences::{Contrast, Motion, Preferences, Scheme};

/// Text size, under Accessibility. There is no such key until someone changes it.
const TEXT_SIZE: PCWSTR = w!("Software\\Microsoft\\Accessibility");
const ABOVE_TEXT_SIZE: PCWSTR = w!("Software\\Microsoft");
/// Light or dark, under Personalization.
const COLORS: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
/// Animation effects, contrast themes and their colours.
const CONTROL_PANEL: PCWSTR = w!("Control Panel");

/// One change is written as several values, and the values a moment after the first notice.
const SETTLES: Duration = Duration::from_millis(150);

pub(super) fn read() -> Preferences {
    let forced = has_contrast_theme();
    let scheme = if forced {
        // SAFETY: takes no pointers.
        scheme_of(unsafe { GetSysColor(COLOR_WINDOW) })
    } else if number(COLORS, w!("AppsUseLightTheme")) == Some(0) {
        Scheme::Dark
    } else {
        Scheme::Light
    };
    Preferences {
        motion: if animates() {
            Motion::Full
        } else {
            Motion::Reduced
        },
        contrast: if forced {
            Contrast::Forced
        } else {
            Contrast::Normal
        },
        scheme: Some(scheme),
        text_scale: text_scale(number(TEXT_SIZE, w!("TextScaleFactor"))),
    }
}

pub(super) fn region() -> Option<String> {
    // The longest name that there can be, with the zero at its end.
    let mut name = [0_u16; 85];
    // SAFETY: the length is that of the buffer.
    let length = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    let length = usize::try_from(length).ok()?.checked_sub(1)?;
    let mut tag = String::from_utf16(&name[..length]).ok()?;
    if let Some(day) = first_day() {
        tag.push_str("-u-fw-");
        tag.push_str(day);
    }
    Some(tag)
}

/// The day that a week begins with, which can be set apart from the region.
fn first_day() -> Option<&'static str> {
    let mut day = 0_u32;
    let kind = LOCALE_IFIRSTDAYOFWEEK | LOCALE_RETURN_NUMBER;
    let length = (size_of::<u32>() / size_of::<u16>()) as i32;
    // SAFETY: a number is as long as two characters, and no name means the person's own region.
    let read = unsafe { GetLocaleInfoEx(null(), kind, (&raw mut day).cast(), length) };
    let days = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    days.get(day as usize).copied().filter(|_| read > 0)
}

fn animates() -> bool {
    let mut animates: BOOL = 1;
    // SAFETY: this action writes one BOOL. When it fails, the value stays.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animates).cast(), 0) };
    animates != 0
}

fn has_contrast_theme() -> bool {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut said = HIGHCONTRASTW {
        cbSize: size,
        ..Default::default()
    };
    // SAFETY: this action fills in the struct, whose size it is told twice.
    let done =
        unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, (&raw mut said).cast(), 0) };
    done != 0 && said.dwFlags & HCF_HIGHCONTRASTON != 0
}

fn number(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut value = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: both names end in a zero, and `size` is that of `value`, which the flag allows only
    // a number of that size for.
    let error = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &raw mut size,
        )
    };
    (error == 0).then_some(value)
}

fn text_scale(percent: Option<u32>) -> f32 {
    percent.map_or(1.0, |percent| percent.clamp(100, 225) as f32 / 100.0)
}

/// Blue is in the third byte.
fn scheme_of(color: u32) -> Scheme {
    let [red, green, blue, _] = color.to_le_bytes().map(u32::from);
    if red * 299 + green * 587 + blue * 114 < 128_000 {
        Scheme::Dark
    } else {
        Scheme::Light
    }
}

pub(super) fn listen() {
    let listens = || {
        let mut armed = Armed::new(HKEY_CURRENT_USER);
        while let Some(waits) = armed {
            waits.wait();
            std::thread::sleep(SETTLES);
            // From here on the next change gives notice, and this one is read below.
            armed = Armed::new(HKEY_CURRENT_USER);
            super::changed();
        }
    };
    let thread = std::thread::Builder::new().name("system preferences".into());
    if let Err(error) = thread.spawn(listens) {
        eprintln!("[cambium-winit] changed system preferences go unnoticed: {error}");
    }
}

/// An event that is set as soon as something changes under one of the keys.
struct Armed {
    event: HANDLE,
    keys: Vec<HKEY>,
}

impl Armed {
    /// `None` when no key can be watched.
    fn new(root: HKEY) -> Option<Self> {
        // SAFETY: an event without a name and with the default rights.
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return None;
        }
        let mut armed = Self {
            event,
            keys: Vec::new(),
        };
        if !armed.add(root, TEXT_SIZE, REG_NOTIFY_CHANGE_LAST_SET, false) {
            armed.add(root, ABOVE_TEXT_SIZE, REG_NOTIFY_CHANGE_NAME, false);
        }
        armed.add(root, COLORS, REG_NOTIFY_CHANGE_LAST_SET, false);
        armed.add(root, CONTROL_PANEL, REG_NOTIFY_CHANGE_LAST_SET, true);
        (!armed.keys.is_empty()).then_some(armed)
    }

    fn add(&mut self, root: HKEY, path: PCWSTR, of: u32, with_those_below: bool) -> bool {
        let mut key: HKEY = null_mut();
        // SAFETY: `path` ends in a zero, and `key` is closed in `drop`.
        if unsafe { RegOpenKeyExW(root, path, 0, KEY_NOTIFY, &raw mut key) } != 0 {
            return false;
        }
        self.keys.push(key);
        let below = BOOL::from(with_those_below);
        // SAFETY: key and event are open, and stay so until `drop`.
        unsafe { RegNotifyChangeKeyValue(key, below, of, self.event, 1) == 0 }
    }

    fn wait(&self) {
        // SAFETY: the event is open.
        unsafe { WaitForSingleObject(self.event, INFINITE) };
    }
}

impl Drop for Armed {
    fn drop(&mut self) {
        for key in &self.keys {
            // SAFETY: opened in `add`, and closed only here.
            unsafe { RegCloseKey(*key) };
        }
        // SAFETY: opened in `new`, and closed only here.
        unsafe { CloseHandle(self.event) };
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
