use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Registry::{
    KEY_ALL_ACCESS, REG_DWORD, RegCreateKeyW, RegLoadAppKeyW, RegSetValueExW,
};

use super::*;

/// A registry in a file of its own, which nothing but this test sees.
struct Hive {
    root: HKEY,
    file: std::path::PathBuf,
}

impl Hive {
    fn new(name: &str) -> Self {
        let file = std::env::temp_dir().join(format!("{name}-{}.dat", std::process::id()));
        let path: Vec<u16> = file.to_str().unwrap().encode_utf16().chain([0]).collect();
        let mut root: HKEY = null_mut();
        let error = unsafe { RegLoadAppKeyW(path.as_ptr(), &raw mut root, KEY_ALL_ACCESS, 0, 0) };
        assert_eq!(error, 0, "{}", file.display());
        Self { root, file }
    }

    fn set(&self, path: PCWSTR, name: PCWSTR, value: u32) {
        let mut key: HKEY = null_mut();
        let bytes = value.to_le_bytes();
        unsafe {
            assert_eq!(RegCreateKeyW(self.root, path, &raw mut key), 0);
            assert_eq!(
                RegSetValueExW(key, name, 0, REG_DWORD, bytes.as_ptr(), 4),
                0
            );
            RegCloseKey(key);
        }
    }
}

impl Drop for Hive {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.root) };
        for end in ["", ".LOG1", ".LOG2"] {
            let mut file = self.file.clone().into_os_string();
            file.push(end);
            let _ = std::fs::remove_file(file);
        }
    }
}

fn is_set(armed: &Armed) -> bool {
    unsafe { WaitForSingleObject(armed.event, 1_000) == WAIT_OBJECT_0 }
}

fn is_silent(armed: &Armed) -> bool {
    unsafe { WaitForSingleObject(armed.event, 50) != WAIT_OBJECT_0 }
}

#[test]
fn a_change_under_any_of_the_keys_gives_notice_once() {
    let hive = Hive::new("cambium-preferences");
    assert!(Armed::new(hive.root).is_none(), "no key is there yet");
    let desktop = w!("Control Panel\\Desktop");
    hive.set(ABOVE_TEXT_SIZE, w!("Something"), 1);
    hive.set(COLORS, w!("AppsUseLightTheme"), 1);
    hive.set(desktop, w!("UserPreferencesMask"), 1);
    let armed = || Armed::new(hive.root).expect("keys to watch");

    let first = armed();
    assert!(is_silent(&first));
    hive.set(TEXT_SIZE, w!("TextScaleFactor"), 150);
    assert!(is_set(&first), "the key for the text size was made");

    let next = armed();
    assert!(is_silent(&next), "an old change gives no notice again");
    hive.set(TEXT_SIZE, w!("TextScaleFactor"), 175);
    assert!(is_set(&next), "and then changed");

    for (path, name) in [
        (COLORS, w!("AppsUseLightTheme")),
        (desktop, w!("UserPreferencesMask")),
        (
            w!("Control Panel\\Accessibility\\HighContrast"),
            w!("Flags"),
        ),
    ] {
        let armed = armed();
        assert!(is_silent(&armed));
        hive.set(path, name, 0);
        assert!(is_set(&armed));
    }
}

#[test]
fn text_is_as_large_as_the_slider_goes() {
    assert_eq!(text_scale(None), 1.0);
    assert_eq!(text_scale(Some(100)), 1.0);
    assert_eq!(text_scale(Some(225)), 2.25);
    assert_eq!(text_scale(Some(0)), 1.0);
}

#[test]
fn a_contrast_theme_is_as_dark_as_its_windows() {
    assert_eq!(scheme_of(0x00_00_00), Scheme::Dark);
    assert_eq!(scheme_of(0xff_ff_ff), Scheme::Light);
    assert_eq!(scheme_of(0xff_00_00), Scheme::Dark, "blue");
    assert_eq!(scheme_of(0x00_ff_ff), Scheme::Light, "yellow");
}
