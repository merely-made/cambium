//! What a window shows, drawn without a graphics card, to measure colours in.
use cambium_rootstock::{PortableCaptureError, PortablePaintCapture};
use netrender::vello_backends::{CpuSession, SparseResourceLimits};

pub struct Picture {
    pub width: usize,
    bytes: Vec<u8>,
}

impl Picture {
    pub fn of(capture: Result<PortablePaintCapture, PortableCaptureError>) -> Self {
        let capture = capture.expect("captured");
        let checked = paint_list_render::bundle::CheckedCapture::new(capture).expect("checked");
        let scene = checked.translate().expect("translated").scene;
        let mut session = CpuSession::new(SparseResourceLimits::default());
        let frame = session.render(&scene).expect("drawn");
        Self {
            width: scene.viewport_width as usize,
            bytes: frame.data_as_u8_slice().to_vec(),
        }
    }

    pub fn at(&self, x: usize, y: usize) -> tinct::Srgb {
        let start = (y * self.width + x) * 4;
        tinct::Srgb::rgb(
            self.bytes[start],
            self.bytes[start + 1],
            self.bytes[start + 2],
        )
    }
}
