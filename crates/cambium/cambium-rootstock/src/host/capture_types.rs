use super::*;

#[derive(Clone, Debug)]
pub enum CaptureRefusal {
    HostDisposed,
    ProducerResource {
        generation: u64,
        error: crate::ProducerGpuRemapError,
    },
    PresentationError {
        backend: crate::PresentationBackend,
        generation: crate::ContextGeneration,
        source_key: Option<u64>,
        error: String,
    },
    ContextLost {
        backend: crate::PresentationBackend,
        generation: crate::ContextGeneration,
    },
    DeviceLost(genet_render_host::DeviceLossNotice),
    SurfaceUnavailable {
        generation: u64,
        error: String,
    },
    ProviderError {
        generation: u64,
        source_key: Option<u64>,
        error: Arc<netrender::VelloError>,
    },
}

pub type CaptureFrame = Box<dyn crate::PendingPresentationCapture>;

pub type CaptureFn = Box<dyn FnOnce(Result<CaptureFrame, CaptureRefusal>) + 'static>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresentedFrame {
    pub context_generation: crate::ContextGeneration,
    pub host: u64,
    pub sequence: u64,
    pub width: u32,
    pub height: u32,
    pub layout_scale: f32,
}

pub type StampedCaptureFrame = CaptureFrame;

pub type StampedCaptureFn = Box<dyn FnOnce(Result<StampedCaptureFrame, CaptureRefusal>) + 'static>;

pub type PresentationObserver<State, Logic, V, T = Runner<State, Logic, V>> = Box<
    dyn FnOnce(
        &AppCtx<'_, State, Logic, V, T>,
        PresentedFrame,
    ) -> crate::PreparedPresentationObserver,
>;

pub type PaintCaptureFn =
    Box<dyn FnOnce(Result<paint_list_api::PaintEnvelope, CaptureRefusal>) + 'static>;

impl std::fmt::Display for CaptureRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "capture refused: {self:?}")
    }
}

impl std::error::Error for CaptureRefusal {}
