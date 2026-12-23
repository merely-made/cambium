//! Copy, cut and paste from the keyboard through Windows' own clipboard, which here is not that
//! of whoever sits at the machine: every window station has one of its own.
#![cfg(windows)]

use cambium::{AnyView, GenetCtx, GenetElement, TextInput, el, lens, text_field};
use cambium_genet_winit_host::{
    Harness, HostHooks, Init, Modifiers, inert_hooks, system_clipboard,
};
use genet_clipboard::{Clipboard, SystemClipboard, TextClipboard};
use std::ffi::c_void;
use std::fs::File;
use std::io::Error;
use std::ptr::null;

// By hand, because one more feature of `windows-sys` has everything above it built anew.
#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowStationW(
        name: *const u16,
        flags: u32,
        access: u32,
        security: *const c_void,
    ) -> *mut c_void;
    fn SetProcessWindowStation(station: *mut c_void) -> i32;
    fn CreateDesktopW(
        name: *const u16,
        device: *const u16,
        mode: *const c_void,
        flags: u32,
        access: u32,
        security: *const c_void,
    ) -> *mut c_void;
    fn SetThreadDesktop(desktop: *mut c_void) -> i32;
}

type Child = Box<dyn AnyView<TextInput, (), GenetCtx, GenetElement>>;
type Logic = fn(&TextInput) -> Child;

fn root(_: &TextInput) -> Child {
    Box::new(el(
        "div",
        lens(
            |text: &mut TextInput| text_field(text),
            |text: &mut TextInput| text,
        ),
    ))
}

/// Moves this process and thread to the session's other window station, until the file is closed.
///
/// The system gives it a name by the session, and browsers keep theirs open, so its clipboard may
/// hold what an earlier run left. Runs take turns.
fn leave_the_desktop() -> File {
    const ALL_ACCESS: u32 = 0x37f;
    const GENERIC_ALL: u32 = 0x1000_0000;
    let turn = File::create(std::env::temp_dir().join("cambium-system-clipboard.lock")).unwrap();
    turn.lock().unwrap();
    let name: Vec<u16> = "Default\0".encode_utf16().collect();
    // SAFETY: The pointers that are null may be, `name` ends in a zero, both handles stay open as
    // long as the process runs, and this thread has no windows.
    unsafe {
        let station = CreateWindowStationW(null(), 0, ALL_ACCESS, null());
        assert!(!station.is_null(), "{}", Error::last_os_error());
        assert_ne!(SetProcessWindowStation(station), 0);
        let desktop = CreateDesktopW(name.as_ptr(), null(), null(), 0, GENERIC_ALL, null());
        assert!(!desktop.is_null(), "{}", Error::last_os_error());
        assert_ne!(SetThreadDesktop(desktop), 0);
    }
    turn
}

#[test]
fn text_goes_to_the_systems_clipboard_and_back() {
    let _turn = leave_the_desktop();
    let mut outside = SystemClipboard::new().expect("a clipboard");
    outside.clear().unwrap();

    let mut clipboard = Some(system_clipboard());
    let hooks: HostHooks<TextInput, Logic, Child> = HostHooks {
        after_dispatch: Box::new(move |ctx| {
            if let Some(clipboard) = clipboard.take() {
                *ctx.clipboard = Some(clipboard);
            }
        }),
        ..inert_hooks()
    };
    let init = Init {
        state: TextInput::default(),
        logic: root as Logic,
        sheet: String::new(),
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let mut host = Harness::with_hooks(init, hooks);
    host.layout_at(300.0, 100.0);
    host.after_dispatch();
    host.tab(true);
    let ctrl = |host: &mut Harness<TextInput, Logic, Child>, letters: &str| {
        host.set_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        for letter in letters.chars() {
            host.key_char(&letter.to_string());
        }
        host.set_modifiers(Modifiers::NONE);
    };

    host.key_char("grüße 👋🏽");
    ctrl(&mut host, "ac");
    assert_eq!(outside.get_text().unwrap(), "grüße 👋🏽");
    outside.set_text("von draußen").unwrap();
    ctrl(&mut host, "v");
    assert_eq!(host.state().text(), "von draußen");
    outside.set_text("something else").unwrap();
    ctrl(&mut host, "ax");
    assert_eq!(host.state().text(), "");
    assert_eq!(outside.get_text().unwrap(), "von draußen");

    host.update(|text| text.set_secret(true));
    host.key_char("hunter2");
    ctrl(&mut host, "acx");
    assert_eq!(host.state().text(), "hunter2");
    assert_eq!(outside.get_text().unwrap(), "von draußen");
}
