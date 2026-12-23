use cambium::{Clipboard, ClipboardError, SharedClipboard};
use genet_clipboard::{Clipboard as _, ClipboardError as Refusal, SystemClipboard, TextClipboard};

/// The system's clipboard, opened at its first use.
///
/// An app keeps it as long as it runs, because on X11 and Wayland the program that copied a text
/// is also the one that hands it out.
pub fn system_clipboard() -> SharedClipboard {
    SharedClipboard::new(System(None))
}

struct System(Option<SystemClipboard>);

impl System {
    fn open(&mut self) -> Result<&mut SystemClipboard, ClipboardError> {
        if self.0.is_none() {
            self.0 = Some(SystemClipboard::new().map_err(refused)?);
        }
        self.0.as_mut().ok_or(ClipboardError::Unavailable)
    }
}

impl Clipboard for System {
    fn read_text(&mut self) -> Result<String, ClipboardError> {
        self.open()?.read_text().map_err(refused)
    }

    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.open()?.set_text(text).map_err(refused)
    }
}

fn refused(error: Refusal) -> ClipboardError {
    match error {
        Refusal::Empty => ClipboardError::Empty,
        Refusal::Unavailable(_) => ClipboardError::Unavailable,
        Refusal::Unsupported(_) | Refusal::Backend(_) => ClipboardError::Refused,
    }
}
