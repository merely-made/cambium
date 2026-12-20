use backstep::ClipboardEvent;
use document_session_api::SessionInput;
#[derive(Clone, Debug, PartialEq)]
pub enum OwnerInput {
    Session(SessionInput),
    Wheel { position: [f32; 2], delta: [f32; 2] },
    Clipboard(ClipboardEvent),
}
#[derive(Clone, Copy, Debug)]
pub struct ScrollUnits {
    pub line: [f32; 2],
    pub page: [f32; 2],
}
impl ScrollUnits {
    pub fn validate(self) -> Result<Self, &'static str> {
        if self
            .line
            .iter()
            .chain(self.page.iter())
            .all(|v| v.is_finite() && *v >= 0.)
        {
            Ok(self)
        } else {
            Err("finite nonnegative caller scroll units required")
        }
    }
}
