use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipboardError {
    Unavailable,
    Refused,
    Empty,
}

impl fmt::Display for ClipboardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "the clipboard is unavailable",
            Self::Refused => "the clipboard refused the request",
            Self::Empty => "the clipboard holds no text",
        })
    }
}

impl std::error::Error for ClipboardError {}

pub trait Clipboard {
    fn read_text(&mut self) -> Result<String, ClipboardError>;

    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoClipboard;

impl Clipboard for NoClipboard {
    fn read_text(&mut self) -> Result<String, ClipboardError> {
        Err(ClipboardError::Refused)
    }

    fn write_text(&mut self, _text: &str) -> Result<(), ClipboardError> {
        Err(ClipboardError::Refused)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ClipboardRequest {
    Read,
    Write(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardEvent {
    Read(Result<String, ClipboardError>),
    Written(Result<(), ClipboardError>),
}

impl ClipboardRequest {
    pub fn fail(&self, error: ClipboardError) -> ClipboardEvent {
        match self {
            Self::Read => ClipboardEvent::Read(Err(error)),
            Self::Write(_) => ClipboardEvent::Written(Err(error)),
        }
    }

    pub fn serve(&self, clipboard: &mut dyn Clipboard) -> ClipboardEvent {
        match self {
            Self::Read => ClipboardEvent::Read(clipboard.read_text()),
            Self::Write(text) => ClipboardEvent::Written(clipboard.write_text(text)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_request_is_answered_by_its_own_event() {
        let write = ClipboardRequest::Write("x".into());
        assert_eq!(
            ClipboardRequest::Read.fail(ClipboardError::Refused),
            ClipboardEvent::Read(Err(ClipboardError::Refused))
        );
        assert_eq!(
            write.fail(ClipboardError::Unavailable),
            ClipboardEvent::Written(Err(ClipboardError::Unavailable))
        );
        assert_eq!(
            write.serve(&mut NoClipboard),
            ClipboardEvent::Written(Err(ClipboardError::Refused))
        );
        assert_eq!(
            ClipboardRequest::Read.serve(&mut NoClipboard),
            ClipboardEvent::Read(Err(ClipboardError::Refused))
        );
    }

    #[test]
    fn no_clipboard_refuses_both_ways() {
        let mut clipboard = NoClipboard;
        assert_eq!(clipboard.read_text(), Err(ClipboardError::Refused));
        assert_eq!(clipboard.write_text("x"), Err(ClipboardError::Refused));
    }

    #[test]
    fn the_trait_is_object_safe() {
        struct Memory(Option<String>);
        impl Clipboard for Memory {
            fn read_text(&mut self) -> Result<String, ClipboardError> {
                self.0.clone().ok_or(ClipboardError::Empty)
            }
            fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
                self.0 = Some(text.to_owned());
                Ok(())
            }
        }
        let mut memory = Memory(None);
        let clipboard: &mut dyn Clipboard = &mut memory;
        assert_eq!(clipboard.read_text(), Err(ClipboardError::Empty));
        clipboard.write_text("copied").unwrap();
        assert_eq!(clipboard.read_text().as_deref(), Ok("copied"));
    }

    #[test]
    fn a_call_shaped_clipboard_serves_the_pair() {
        #[derive(Default)]
        struct Memory(Option<String>);
        impl Clipboard for Memory {
            fn read_text(&mut self) -> Result<String, ClipboardError> {
                self.0.clone().ok_or(ClipboardError::Empty)
            }
            fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
                self.0 = Some(text.to_owned());
                Ok(())
            }
        }
        let mut memory = Memory::default();
        assert_eq!(
            ClipboardRequest::Read.serve(&mut memory),
            ClipboardEvent::Read(Err(ClipboardError::Empty))
        );
        assert_eq!(
            ClipboardRequest::Write("copied".into()).serve(&mut memory),
            ClipboardEvent::Written(Ok(()))
        );
        assert_eq!(
            ClipboardRequest::Read.serve(&mut memory),
            ClipboardEvent::Read(Ok("copied".into()))
        );
    }
}
