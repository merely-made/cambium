//! The window's input method.
use cambium_rootstock::TextPurpose;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::window::{
    ImeCapabilities, ImeEnableRequest, ImeHint, ImePurpose, ImeRequest, ImeRequestData, Window,
};

pub(crate) fn set(window: &dyn Window, purpose: Option<TextPurpose>) {
    let request = match purpose {
        None => None,
        Some(TextPurpose::Password) => keeps_passwords(window)
            .then(|| {
                let hints = ImeHint::HIDDEN_TEXT | ImeHint::SENSITIVE_DATA;
                enable(hints, ImePurpose::Password)
            })
            .flatten(),
        Some(purpose) => enable(ImeHint::NONE, ime_purpose(purpose)),
    };
    #[cfg(target_os = "windows")]
    if request.is_none() {
        give_up_composition(window);
    }
    // An error says that the input method is on already.
    let _ = window.request_ime_update(request.unwrap_or(ImeRequest::Disable));
}

fn ime_purpose(purpose: TextPurpose) -> ImePurpose {
    match purpose {
        TextPurpose::Plain | TextPurpose::Search => ImePurpose::Normal,
        TextPurpose::Password => ImePurpose::Password,
        TextPurpose::Number | TextPurpose::Digits => ImePurpose::Number,
        TextPurpose::Phone => ImePurpose::Phone,
        TextPurpose::Email => ImePurpose::Email,
        TextPurpose::Url => ImePurpose::Url,
    }
}

fn enable(hint: ImeHint, purpose: ImePurpose) -> Option<ImeRequest> {
    let can = ImeCapabilities::new()
        .with_hint_and_purpose()
        .with_cursor_area();
    // The next frame says where the caret is.
    let data = ImeRequestData::default()
        .with_hint_and_purpose(hint, purpose)
        .with_cursor_area(
            LogicalPosition::new(0, 0).into(),
            LogicalSize::new(0, 0).into(),
        );
    ImeEnableRequest::new(can, data).map(ImeRequest::Enable)
}

/// Whether an input method can be told to keep what is typed to itself. On Windows and X11 it
/// can't, and dead keys work there without one. On macOS they don't.
fn keeps_passwords(window: &dyn Window) -> bool {
    #[cfg(target_os = "linux")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        window
            .window_handle()
            .is_ok_and(|handle| matches!(handle.as_raw(), RawWindowHandle::Wayland(_)))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        cfg!(target_os = "macos")
    }
}

/// Before winit turns the input method off. It holds a lock while it does, which the messages
/// about the end of a composition would wait for.
#[cfg(target_os = "windows")]
fn give_up_composition(window: &dyn Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::Input::Ime::{
        CPS_CANCEL, ImmGetContext, ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR,
    };
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get() as _;
    // SAFETY: the window is alive, and its context is given back before returning.
    unsafe {
        let context = ImmGetContext(hwnd);
        if !context.is_null() {
            ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
            ImmReleaseContext(hwnd, context);
        }
    }
}
