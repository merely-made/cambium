pub use document_session_api::DocumentA11yProjection;
pub use genet_render_host::RasterizeFailure;
pub use genet_scripted_dom::{NodeId, ScriptedDom};
pub use sceno::SourceRef;
pub use sprigging::LeafRegistry;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod native_receiving_control;
#[cfg(test)]
mod projection_tests;
#[cfg(test)]
mod test_graphics;

mod a11y_publication;
mod work_attribution;
pub use work_attribution::{
    NativeGpuWork, NativePreparationWork, NativeWorkAttribution, NativeWorkCall,
    NativeWorkCallKind, NativeWorkPacket, NativeWorkSpan, NativeWorkerWork,
};
mod semantics;
pub use a11y_provenance::SemanticNodeIdentity;
pub use a11y_publication::{
    A11yAdapterState, A11yPublication, A11yPublicationOutcome, A11yPublicationRefusal,
    A11yPublicationSkip, A11yPublicationSnapshot, A11ySync,
};
pub use semantics::{
    ComposedSemantics, ProducerSemanticIssue, PublicationIssue, SemanticChanges, SemanticEnvelope,
    SemanticProjection, SemanticPublication, project_semantics, project_semantics_retaining_list,
};

pub mod conformance;
pub mod cover;
mod files;
pub use files::{FileAnswer, FileChooser};
mod button_shapes;
mod leaf_presence;
mod presentation;
#[cfg(not(target_arch = "wasm32"))]
pub use presentation::NativePresentedImage;
pub use presentation::{
    ContextGeneration, FrameContentMode, NativePresentationFailure, PendingPresentationCapture,
    PortableMaterializer, PortableSceneCache, PreparedFrame, PreparedPaint,
    PreparedPresentationObserver, PresentationBackend, PresentationChoice, PresentationDriver,
    PresentationFailure, PresentationLifetime, PresentationState, WgpuDriver, WgpuSurfaceFactory,
    backend_attempts,
};
mod owned_layout;
/// How [`A11yAction::SetTextSelection`] says what to select.
pub use cambium::{CaretAffinity, CaretPosition, CaretSelection};
pub use genet_livery::VectorImage;
pub use owned_layout::{
    HostVectors, Interaction, LayoutUpdate, OwnedLayout, PaintPlanes, ScrollAlign, ScrollAxis,
    ScrollTarget, ScrollbarGeometry, SemanticStamp,
};
pub mod producer;
mod scene_producer;
pub use producer::{
    CheckedCapture, PortableCaptureError, PortablePaintCapture, PortableProducerError,
    PortableSceneUpdate, ProducedAction, ProducedScene, ProducedTexture, ProducerAction,
    ProducerActionDispatch, ProducerChildLifetime, ProducerChildToken, ProducerContext,
    ProducerError, ProducerFrameInfo, ProducerFramePurpose, ProducerFrameStats,
    ProducerGpuRemapError, ProducerImageIdentity, ProducerLabelRevision, ProducerNode,
    ProducerRegistrationError, ProducerRegistry, ProducerRenderFailure, ProducerRole,
    ProducerSemanticGeometry, ProducerSemantics, ProducerSource, ResolvedAppearance, SourceAlpha,
    SourceEncoding, TextureProducer,
};
pub use scene_producer::SceneProducer;

pub use web_time::{Duration, Instant};

pub trait HostWindow {
    fn request_redraw(&self);

    fn placement_on_exit(&self, snapshot: WindowGeometry) -> WindowGeometry {
        snapshot
    }

    fn inner_size(&self) -> (u32, u32);

    fn scale_factor(&self) -> f64;

    /// Readies the platform's text input for the focused field, or rests it. It rests between
    /// two fields, and whatever was being composed is given up then.
    fn set_text_input(&self, purpose: Option<TextPurpose>);

    fn set_ime_cursor_area(&self, x: f64, y: f64, width: f64, height: f64);

    fn titlebar_insets(&self) -> TitlebarInsets {
        TitlebarInsets::default()
    }

    /// `None` for a window that no system shows, such as one in a test.
    fn system_preferences(&self) -> Option<Preferences> {
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TitlebarInsets {
    pub left: f32,
    pub right: f32,
    pub height: f32,
}

impl TitlebarInsets {
    pub const NONE: Self = Self {
        left: 0.0,
        right: 0.0,
        height: 0.0,
    };

    pub fn titlebar_area(&self, width: f32) -> (f32, f32, f32, f32) {
        let available = (width - self.left - self.right).max(0.0);
        (self.left, 0.0, available, self.height)
    }

    pub fn declarations(&self, width: f32) -> String {
        let (x, y, w, h) = self.titlebar_area(width);
        format!(
            "--titlebar-area-x: {x}px; --titlebar-area-y: {y}px;              --titlebar-area-width: {w}px; --titlebar-area-height: {h}px;"
        )
    }
}

pub trait Surface {
    fn core(&self) -> &genet_render_host::RenderCore;

    #[cfg(not(target_arch = "wasm32"))]
    fn shared_core(&self) -> Option<std::sync::Arc<genet_render_host::RenderCore>> {
        None
    }

    fn format(&self) -> wgpu::TextureFormat;

    fn resize(&mut self, width: u32, height: u32);

    fn acquire(&self) -> Option<wgpu::SurfaceTexture>;
    fn acquire_status(&self) -> genet_render_host::SurfaceAcquire {
        if let Some(loss) = self.core().device_failure() {
            return genet_render_host::SurfaceAcquire::DeviceLost(loss);
        }
        match self.acquire() {
            Some(frame) => genet_render_host::SurfaceAcquire::Frame(frame),
            None => genet_render_host::SurfaceAcquire::Unavailable {
                reason: "custom surface unavailable".into(),
            },
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn renderer(&self) -> RendererAccess<'_> {
        self.core().renderer()
    }

    fn try_renderer(&self) -> Result<RendererAccess<'_>, genet_render_host::RasterizeFailure> {
        try_renderer(self.core())
    }

    fn device(&self) -> &wgpu::Device {
        self.core().device()
    }

    fn queue(&self) -> &wgpu::Queue {
        self.core().queue()
    }
}

#[cfg(target_arch = "wasm32")]
pub type RendererAccess<'a> = genet_render_host::RendererAccess<'a>;
#[cfg(not(target_arch = "wasm32"))]
pub type RendererAccess<'a> = &'a netrender::Renderer;

pub fn try_renderer(
    core: &genet_render_host::RenderCore,
) -> Result<RendererAccess<'_>, genet_render_host::RasterizeFailure> {
    #[cfg(target_arch = "wasm32")]
    return core.try_renderer();
    #[cfg(not(target_arch = "wasm32"))]
    return Ok(core.renderer());
}

pub(crate) fn retire_external_image(core: &genet_render_host::RenderCore, key: u64) {
    #[cfg(target_arch = "wasm32")]
    core.retire_owned_external_image(key);
    #[cfg(not(target_arch = "wasm32"))]
    core.renderer().unregister_external_image(key);
}

pub(crate) fn retire_fragment(core: &genet_render_host::RenderCore, id: u64) {
    #[cfg(target_arch = "wasm32")]
    core.retire_owned_fragment(id);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = core.renderer().remove_fragment(id);
}

#[derive(Clone, Debug, PartialEq)]
pub enum A11yAction {
    Click,
    Focus,
    Increment,
    Decrement,
    Expand,
    Collapse,
    SetValue(f64),
    SetText(String),
    ReplaceSelectedText(String),
    SetTextSelection(CaretSelection),
    ScrollIntoView(ScrollAlign),
    /// Scrolls a field so the character at `byte` of its text shows.
    ScrollTextIntoView {
        byte: usize,
        align: ScrollAlign,
    },
    ShowContextMenu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A11yDispatch {
    Handled,
    Unchanged,
    Unhandled,
    Rejected(A11yRejection),
    ProducerDeclined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A11yRejection {
    Unavailable,
    TargetAbsent,
    StaleTarget,
    Cancelled,
    Disabled,
    Unsupported,
    InvalidValue,
}

#[derive(Clone)]
pub struct A11yReceipt(std::rc::Rc<std::cell::Cell<Option<A11yDispatch>>>);
impl A11yReceipt {
    pub fn result(&self) -> Option<A11yDispatch> {
        self.0.get()
    }
}
mod a11y_owner;
pub use a11y_owner::A11yOwner;
mod a11y_provenance;
mod a11y_queue;
pub(crate) use a11y_queue::QueuedA11y;

#[derive(Clone, Debug, PartialEq)]
pub struct A11yRequest {
    pub action: A11yAction,
    pub target: A11yTarget,
    provenance: Option<a11y_provenance::A11yProvenance>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum A11yTarget {
    Node(NodeId),
    Produced(ProducedAction),
}

pub trait Accessibility {
    fn prepare_native_window(&mut self) {}

    fn adapter_state(&self) -> A11yAdapterState;

    fn drain_actions(&mut self, _owner: &A11yOwner) -> Option<Vec<A11yRequest>> {
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn sync(
        &mut self,
        owner: &A11yOwner,
        dom: &WindowDom<'_>,
        layout: &OwnedLayout,
        leaves: &LeafRegistry<u64>,
        producers: &ProducerRegistry,
        focus: Option<u64>,
        layout_scale: f64,
    ) -> A11ySync;

    fn wants_tree(&self) -> bool {
        true
    }

    fn consumes_changes(&self) -> bool {
        false
    }

    fn moving_interval(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }

    /// Whether the keyboard is with this window. An adapter that isn't told passes no focus on.
    fn set_window_focus(&mut self, _focused: bool) {}

    /// The window has another place or size on the screen.
    fn window_moved(&mut self) {}

    fn sync_composed(
        &mut self,
        _owner: &A11yOwner,
        _dom: &WindowDom<'_>,
        _composed: ComposedSemantics<'_>,
        _layout_scale: f64,
    ) -> A11ySync {
        A11ySync {
            requests: Vec::new(),
            publication: A11yPublication::refused(
                self.adapter_state(),
                A11yPublicationRefusal::InvalidTree,
            ),
        }
    }
}

mod document_projection;
pub use document_projection::document_projection;

const OFF_AXIS_COST: f32 = 2.0;

const NO_OVERLAP_PENALTY: f32 = 10_000.0;

pub fn score(from: Box2, candidate: Box2, dir: Direction) -> Option<f32> {
    let (fx, fy) = from.centre();
    let (cx, cy) = candidate.centre();
    const EPS: f32 = 0.5;
    let (along, off, overlaps) = match dir {
        Direction::Right => (
            cx - fx,
            (cy - fy).abs(),
            candidate.y < from.y + from.h && from.y < candidate.y + candidate.h,
        ),
        Direction::Left => (
            fx - cx,
            (cy - fy).abs(),
            candidate.y < from.y + from.h && from.y < candidate.y + candidate.h,
        ),
        Direction::Down => (
            cy - fy,
            (cx - fx).abs(),
            candidate.x < from.x + from.w && from.x < candidate.x + candidate.w,
        ),
        Direction::Up => (
            fy - cy,
            (cx - fx).abs(),
            candidate.x < from.x + from.w && from.x < candidate.x + candidate.w,
        ),
    };
    if along <= EPS {
        return None;
    }
    let penalty = if overlaps { 0.0 } else { NO_OVERLAP_PENALTY };
    Some(along + off * OFF_AXIS_COST + penalty)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "spatial_tests.rs"]
mod spatial_tests;

#[cfg(test)]
mod accessibility_tests;
mod capture;
mod frame;
mod host;
#[cfg(test)]
mod hover_tests;
mod input;
#[cfg(test)]
mod mount_probe_tests;
mod multi_host;
#[cfg(test)]
mod multi_host_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod native_a11y_tail_control;
mod recovery;
mod spatial;
mod tree;
mod wake;
mod window_dom;
mod window_verbs;

#[path = "meristem_bounds.rs"]
pub mod meristem_bounds;

pub use capture::{
    CaptureOwner, CaptureScope, Frame, PendingFrame, read_frame, start_frame_readback,
    start_presentation_readback,
};
pub use genet_livery::{BorrowedLayoutRoute, BoxSpliceRefusal};
pub use host::{
    AppCtx, AppFrameInsets, AppHook, AppPreferences, AppShared, CaptureFn, CaptureFrame,
    CaptureRefusal, CloseDisposition, CloseRequest, CloseRequestHook, Contrast, FocusedTextHook,
    FocusedTextSlot, FrameHook, FrameProfile, HOST_WHEEL_LINE_PX, Hook, Host, HostDisposal,
    HostFont, HostHooks, HostImage, HostOptions, HostPointer, HostState, IdlePolicy, Init,
    KeyInterceptHook, Motion, PaintCaptureFn, PreferenceChoices, Preferences, PresentationObserver,
    PresentedFrame, RelayoutCause, RelayoutProfile, RelayoutWork, Runner, Scheme, ScrollIntoView,
    ScrollRequest, StampedCaptureFn, StampedCaptureFrame, VectorImageSource, WheelUnit,
    WindowFrame, ZOOM_LADDER, env_size, fit_zoom, ladder_step,
};
pub use multi_host::{MultiHost, MultiRunner, WindowRequests, WindowSlot, WindowTree};
pub use tree::HostTree;
pub use wake::HostWake;
pub use window_dom::WindowDom;
pub use window_verbs::{AppRegion, WindowCommand, WindowCommands, WindowGeometry};

#[path = "input_types.rs"]
mod input_types;

pub use input::{FieldUse, FocusedField, PressCadence, TextPurpose, field_use};
pub use input_types::{Box2, Direction, Key, KeyPress, Modifiers, NamedKey};

#[path = "a11y_request.rs"]
mod a11y_request;
