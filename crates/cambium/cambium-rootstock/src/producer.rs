use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

pub use netrender::SourceAlpha;

mod bridge;
mod child_lifetime;
mod semantic_geometry;
mod submission;
pub use child_lifetime::{ProducerChildLifetime, ProducerChildToken};
pub use semantic_geometry::ProducerSemanticGeometry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProducerActionDispatch {
    Dispatched,
    Declined,
    StaleTarget,
}
pub(crate) mod registry;
pub use paint_list_render::bundle::{CheckedCapture, PortablePaintCapture, ProducerSource};
pub use registry::PortableCaptureError;
pub use registry::{
    ProducerGpuRemapError, ProducerImageIdentity, ProducerLabelRevision, ProducerRegistry,
};

#[derive(Clone, Debug)]
pub struct ProducedScene {
    pub scene: netrender::Scene,
    pub source_identity: u64,
    pub source_revision: u64,
    pub alpha: SourceAlpha,
    pub encoding: SourceEncoding,
}

pub enum PortableSceneUpdate {
    Produced(ProducedScene),
    Retain {
        source_identity: u64,
        source_revision: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortableProducerError {
    Unsupported,
    InvalidSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceEncoding {
    Srgb,
    LinearSrgb,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolvedAppearance {
    pub(crate) color: Option<[f32; 4]>,
    pub(crate) values: BTreeMap<String, String>,
}

impl ResolvedAppearance {
    pub fn color(&self) -> Option<[f32; 4]> {
        self.color
    }

    pub fn css(&self, property: &str) -> Option<&str> {
        self.values.get(property).map(String::as_str)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProducerFramePurpose {
    Presentation,
    Export,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProducerFrameInfo {
    pub purpose: ProducerFramePurpose,
    pub logical_size: (f32, f32),
    pub physical_size: [u32; 2],
    pub layout_scale: f32,
    pub needs_frame: bool,
    pub timestamp: Option<std::time::Duration>,
    pub appearance: ResolvedAppearance,
}

pub struct ProducerContext<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub frame: &'a ProducerFrameInfo,
    pub core: &'a genet_render_host::RenderCore,
    #[cfg(not(target_arch = "wasm32"))]
    pub native_submission: Option<&'a genet_render_host::NativeFrameSubmission>,
}

#[derive(Clone, Debug)]
pub struct ProducedTexture {
    pub view: wgpu::TextureView,
    pub generation: u64,
    pub alpha: SourceAlpha,
    pub encoding: SourceEncoding,
}

pub trait TextureProducer {
    fn supports_native_staging(&self) -> bool {
        false
    }

    fn render_staged(
        &mut self,
        _cx: &ProducerContext<'_>,
    ) -> Result<Option<ProducedTexture>, genet_render_host::RasterizeFailure> {
        Err(genet_render_host::RasterizeFailure::SourceError(
            "producer does not support native staging".into(),
        ))
    }

    fn publish_staged(&mut self) {}
    fn discard_staged(&mut self) {}
    fn staged_is_live(&self) -> bool {
        true
    }

    fn render(&mut self, cx: &ProducerContext<'_>) -> Option<ProducedTexture>;

    fn render_checked(
        &mut self,
        cx: &ProducerContext<'_>,
    ) -> Result<Option<ProducedTexture>, genet_render_host::RasterizeFailure> {
        Ok(self.render(cx))
    }

    fn portable_scene(
        &mut self,
        _frame: &ProducerFrameInfo,
    ) -> Result<ProducedScene, PortableProducerError> {
        Err(PortableProducerError::Unsupported)
    }

    fn portable_scene_update(
        &mut self,
        frame: &ProducerFrameInfo,
        _admitted_source: Option<(u64, u64)>,
    ) -> Result<PortableSceneUpdate, PortableProducerError> {
        self.portable_scene(frame)
            .map(PortableSceneUpdate::Produced)
    }

    fn suspend(&mut self) {}

    fn retire(&mut self) {
        self.suspend();
    }

    fn semantics(&self) -> Option<ProducerSemantics> {
        None
    }

    fn semantic_revision(&self) -> Option<u64> {
        None
    }

    fn semantic_geometry(&self) -> Option<ProducerSemanticGeometry> {
        None
    }

    fn semantic_label_changes(&self, _base: u64) -> Option<Vec<(u64, String)>> {
        None
    }

    fn child_lifetime(&self, _key: u64) -> Option<ProducerChildToken> {
        None
    }

    fn act(&mut self, key: u64, id: &str) -> bool {
        let _ = (key, id);
        false
    }

    fn act_checked(
        &mut self,
        key: u64,
        id: &str,
        expected: Option<&ProducerChildToken>,
    ) -> ProducerActionDispatch {
        if !ProducerChildToken::matches_current(expected, self.child_lifetime(key).as_ref()) {
            return ProducerActionDispatch::StaleTarget;
        }
        if self.act(key, id) {
            ProducerActionDispatch::Dispatched
        } else {
            ProducerActionDispatch::Declined
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProducerSemantics {
    pub role: Option<ProducerRole>,
    pub name: Option<String>,
    pub children: Vec<ProducerNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProducerNode {
    pub key: u64,
    pub domain_ref: Option<crate::SourceRef>,
    pub role: ProducerRole,
    pub name: String,
    pub rect: [f32; 4],
    pub actions: Vec<ProducerAction>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProducerAction {
    pub id: String,
    pub label: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProducedAction {
    pub slot: u64,
    pub key: u64,
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProducerRole {
    List,
    ListItem,
    Group,
    Image,
    GraphicsObject,
}

impl ProducerRole {
    pub fn aria(self) -> &'static str {
        match self {
            ProducerRole::List => "list",
            ProducerRole::ListItem => "listitem",
            ProducerRole::Group => "group",
            ProducerRole::Image => "img",
            ProducerRole::GraphicsObject => "graphics-object",
        }
    }
}

impl<P: TextureProducer> TextureProducer for Rc<RefCell<P>> {
    fn supports_native_staging(&self) -> bool {
        self.borrow().supports_native_staging()
    }
    fn render_staged(
        &mut self,
        cx: &ProducerContext<'_>,
    ) -> Result<Option<ProducedTexture>, genet_render_host::RasterizeFailure> {
        self.borrow_mut().render_staged(cx)
    }
    fn publish_staged(&mut self) {
        self.borrow_mut().publish_staged();
    }
    fn discard_staged(&mut self) {
        self.borrow_mut().discard_staged();
    }
    fn staged_is_live(&self) -> bool {
        self.borrow().staged_is_live()
    }
    fn render(&mut self, cx: &ProducerContext<'_>) -> Option<ProducedTexture> {
        self.borrow_mut().render(cx)
    }
    fn render_checked(
        &mut self,
        cx: &ProducerContext<'_>,
    ) -> Result<Option<ProducedTexture>, genet_render_host::RasterizeFailure> {
        self.borrow_mut().render_checked(cx)
    }
    fn portable_scene(
        &mut self,
        frame: &ProducerFrameInfo,
    ) -> Result<ProducedScene, PortableProducerError> {
        self.borrow_mut().portable_scene(frame)
    }
    fn portable_scene_update(
        &mut self,
        frame: &ProducerFrameInfo,
        admitted_source: Option<(u64, u64)>,
    ) -> Result<PortableSceneUpdate, PortableProducerError> {
        self.borrow_mut()
            .portable_scene_update(frame, admitted_source)
    }
    fn suspend(&mut self) {
        self.borrow_mut().suspend();
    }
    fn retire(&mut self) {
        self.borrow_mut().retire();
    }
    fn semantics(&self) -> Option<ProducerSemantics> {
        self.borrow().semantics()
    }
    fn semantic_revision(&self) -> Option<u64> {
        self.borrow().semantic_revision()
    }
    fn semantic_geometry(&self) -> Option<ProducerSemanticGeometry> {
        self.borrow().semantic_geometry()
    }
    fn semantic_label_changes(&self, base: u64) -> Option<Vec<(u64, String)>> {
        self.borrow().semantic_label_changes(base)
    }
    fn child_lifetime(&self, key: u64) -> Option<ProducerChildToken> {
        self.borrow().child_lifetime(key)
    }
    fn act(&mut self, key: u64, id: &str) -> bool {
        self.borrow_mut().act(key, id)
    }
    fn act_checked(
        &mut self,
        key: u64,
        id: &str,
        expected: Option<&ProducerChildToken>,
    ) -> ProducerActionDispatch {
        self.borrow_mut().act_checked(key, id, expected)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProducerRegistrationError {
    KeyOutOfRange,
    AlreadyRegistered,
    IdentityExhausted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProducerError {
    InvalidExtent,
    InvalidTexture,
    UnsupportedEncoding,
    DuplicateDomKey,
    RenderRefused,
}

#[derive(Clone, Debug)]
pub struct ProducerRenderFailure {
    pub source_key: u64,
    pub failure: genet_render_host::RasterizeFailure,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProducerFrameStats {
    pub render_us: u64,
    pub stage_us: u64,
    pub render_calls: u64,
    pub stages: u64,
    pub suspensions: u64,
    pub retirements: u64,
    pub invalid_frames: u64,
}

#[cfg(test)]
mod tests;
