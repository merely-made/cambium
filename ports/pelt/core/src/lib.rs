#[cfg(feature = "genet")]
pub mod native;

mod content;
mod input;
mod pool;
mod pool_a11y;
#[cfg(feature = "genet")]
mod semantic_lookup;
#[cfg(feature = "genet")]
pub use semantic_lookup::{DocumentSemanticLookup, ScopedDocumentEnvelope};
pub use input::{PeltInput, mouse_pointer};
pub use pool::{PeltControllerPool, PeltDocumentWork, PeltPlacement};
pub use pool_a11y::PeltPlacementA11y;
mod surface_policy;
mod workspace;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use genet_host_api::{Asker, resolve_href};
use inker::{
    A11yCapability, ContentReport, DocumentA11yActionRequest, DocumentA11yClickTarget,
    DocumentA11yNodeId, DocumentA11yProjection, DocumentSession, DocumentZoomState, SessionEffect,
    SessionError, SessionFormMethod, SessionInput, SessionInputResult, SessionNavigationCommand,
    SessionRegistry, SessionScrollKey, SessionSpawnRequest, SurfaceEngineRegistry,
};

pub use content::{PeltContent, PeltLane, PeltLayer};
#[cfg(feature = "cue")]
pub mod cue;
pub use page_load::{
    FetchFailure, FetchOutcome, FetchRequestId, Fetched, LoadPhase, LoadedDocument, PageProgress,
    next_fetch_request_id,
};
use page_load::{LoadAnswer, PageLoad};
pub use surface_policy::SurfaceResourcePolicy;
use workspace::LoadRoute;
pub use workspace::{
    PeltRegistries, PeltRoute, PeltRouteSource, PeltRouteState, PeltSurfaceLayer, PeltTileFrame,
    PeltTileInspection, PeltTileRequest, PeltTileRoute, PeltWorkspace, PeltWorkspaceFrame,
    PeltWorkspaceOutcome, WorkspaceRect,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeltDocumentState {
    Ready,
    Loading {
        address: String,
    },
    Error {
        address: String,
        message: String,
    },
    Fetching {
        address: String,
        request: FetchRequestId,
    },
    Awaiting {
        address: String,
        failure: FetchFailure,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PeltLoadMode {
    #[default]
    Engine,
    Host,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PeltHistoryMode {
    #[default]
    Linear,
    Host,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeltNavigationCause {
    Link { modifiers: inker::SessionModifiers },
    FormGet,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeltNavigationRequest {
    pub request: SessionSpawnRequest,
    pub cause: PeltNavigationCause,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeltLoadCommand {
    Fetch {
        request: FetchRequestId,
        url: String,
    },
    Cancel { request: FetchRequestId },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeltReroute {
    pub request: SessionSpawnRequest,
    pub route: PeltRoute,
}

pub(crate) struct PeltRouter<F> {
    pub(crate) registries: PeltRegistries<F>,
    pub(crate) engine_override: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeltDownload {
    pub url: String,
    pub fetched: Fetched,
}

pub type PeltBodyReplacer<F> = fn(&mut dyn DocumentSession<F>, &str, &str) -> bool;

#[derive(Clone, Debug)]
struct PendingLoad {
    request: FetchRequestId,
    entry: SessionSpawnRequest,
    engine: Option<String>,
    commit: HistoryCommit,
    live: bool,
}

#[derive(Clone, Debug)]
struct HistoryEntry {
    engine_id: String,
    request: SessionSpawnRequest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HistoryCommit {
    Push,
    Replace,
    Traverse(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct PeltSessionIdentity {
    pub instance_id: u64,
    pub generation: u64,
}

static NEXT_CONTROLLER_INSTANCE_ID: AtomicU64 = AtomicU64::new(1);

fn next_controller_instance_id() -> u64 {
    NEXT_CONTROLLER_INSTANCE_ID
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .expect("Pelt controller instance IDs exhausted")
}

pub trait PeltClock: 'static {
    fn now_ms(&self) -> f64;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeltControllerConfig {
    pub engine_id: String,
    pub request: SessionSpawnRequest,
    pub load_mode: PeltLoadMode,
    pub history_mode: PeltHistoryMode,
}

impl PeltControllerConfig {
    pub fn new(
        engine_id: impl Into<String>,
        address: impl Into<String>,
        viewport: (u32, u32),
    ) -> Self {
        Self::from_request(
            engine_id,
            SessionSpawnRequest::new(address).with_viewport(viewport.0, viewport.1),
        )
    }

    pub fn from_request(engine_id: impl Into<String>, request: SessionSpawnRequest) -> Self {
        Self {
            engine_id: engine_id.into(),
            request,
            load_mode: PeltLoadMode::Engine,
            history_mode: PeltHistoryMode::Linear,
        }
    }

    pub fn with_host_loading(mut self) -> Self {
        self.load_mode = PeltLoadMode::Host;
        self
    }

    pub fn with_host_history(mut self) -> Self {
        self.history_mode = PeltHistoryMode::Host;
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PeltHostEffect {
    pub handled: bool,
    pub redraw: bool,
    pub cursor: Option<inker::SessionCursor>,
    pub pointer_capture: Option<bool>,
    pub editable: bool,
    pub navigated: bool,
    pub error: Option<String>,
    pub download: Option<PeltDownload>,
    pub reroute: Option<PeltReroute>,
    pub navigation: Option<PeltNavigationRequest>,
    pub submission: Option<inker::SessionFormSubmission>,
}

pub struct PeltController<F> {
    session_engines: Arc<SessionRegistry<F>>,
    surface_engines: Arc<SurfaceEngineRegistry>,
    engine_id: String,
    session: inker::cue::SessionSurface<F>,
    retired_surface_events: std::collections::VecDeque<inker::webcue::Envelope>,
    history: Vec<HistoryEntry>,
    history_index: usize,
    viewport: (u32, u32),
    framed: Option<(PeltSessionIdentity, (u32, u32))>,
    clock: Box<dyn PeltClock>,
    document_state: PeltDocumentState,
    instance_id: u64,
    session_generation: u64,
    pointer_buttons: HashMap<i32, u16>,
    load_mode: PeltLoadMode,
    history_mode: PeltHistoryMode,
    load: PageLoad,
    pending: Option<PendingLoad>,
    deferred_reader: Option<(FetchRequestId, HistoryCommit)>,
    load_commands: Vec<PeltLoadCommand>,
    body_replacer: Option<PeltBodyReplacer<F>>,
    router: Option<PeltRouter<F>>,
    route: Option<PeltRoute>,
}

impl<F: 'static> PeltController<F> {
    pub fn new(
        session_engines: SessionRegistry<F>,
        surface_engines: SurfaceEngineRegistry,
        config: PeltControllerConfig,
        clock: impl PeltClock,
    ) -> Result<Self, String> {
        Self::new_shared(
            Arc::new(session_engines),
            Arc::new(surface_engines),
            config,
            clock,
        )
    }

    pub fn new_shared(
        session_engines: Arc<SessionRegistry<F>>,
        surface_engines: Arc<SurfaceEngineRegistry>,
        config: PeltControllerConfig,
        clock: impl PeltClock,
    ) -> Result<Self, String> {
        Self::new_shared_boxed(session_engines, surface_engines, config, Box::new(clock))
    }

    pub(crate) fn new_shared_boxed(
        session_engines: Arc<SessionRegistry<F>>,
        surface_engines: Arc<SurfaceEngineRegistry>,
        config: PeltControllerConfig,
        clock: Box<dyn PeltClock>,
    ) -> Result<Self, String> {
        let engine_id = config.engine_id;
        let fetch_first = config.load_mode == PeltLoadMode::Host && config.request.body.is_none();
        let opening = if fetch_first {
            config.request.clone().with_body("")
        } else {
            config.request.clone()
        };
        let session = session_engines
            .spawn(&engine_id, &opening)
            .map_err(|error| format!("could not spawn engine {engine_id}: {error}"))?;
        let mut controller = Self::from_session_shared_boxed(
            session_engines,
            surface_engines,
            PeltControllerConfig {
                engine_id,
                ..config
            },
            clock,
            session,
        );
        if fetch_first {
            let entry = controller.history[0].clone();
            controller.begin_load(entry.request, Some(entry.engine_id), HistoryCommit::Replace);
        }
        Ok(controller)
    }

    pub fn from_session_shared(
        session_engines: Arc<SessionRegistry<F>>,
        surface_engines: Arc<SurfaceEngineRegistry>,
        config: PeltControllerConfig,
        clock: impl PeltClock,
        session: Box<dyn DocumentSession<F>>,
    ) -> Self {
        Self::from_session_shared_boxed(
            session_engines,
            surface_engines,
            config,
            Box::new(clock),
            session,
        )
    }

    fn from_session_shared_boxed(
        session_engines: Arc<SessionRegistry<F>>,
        surface_engines: Arc<SurfaceEngineRegistry>,
        config: PeltControllerConfig,
        clock: Box<dyn PeltClock>,
        session: Box<dyn DocumentSession<F>>,
    ) -> Self {
        let engine_id = config.engine_id;
        let viewport = config.request.viewport;
        let instance_id = next_controller_instance_id();
        let session = inker::cue::SessionSurface::new(
            session,
            inker::webcue::Scope {
                owner: instance_id.into(),
                generation: 1,
            },
            engine_id.clone(),
            config.request.address.clone(),
            inker::webcue::Viewport {
                width: viewport.0.max(1),
                height: viewport.1.max(1),
                scale: 1.,
            },
            session_engines
                .get(&engine_id)
                .is_some_and(|e| !matches!(e.a11y_capability(), A11yCapability::Opaque)),
        )
        .expect("validated retained session surface");
        Self {
            session_engines,
            surface_engines,
            history: vec![HistoryEntry {
                engine_id: engine_id.clone(),
                request: config.request,
            }],
            engine_id,
            session,
            retired_surface_events: Default::default(),
            history_index: 0,
            viewport,
            framed: None,
            clock,
            document_state: PeltDocumentState::Ready,
            instance_id,
            session_generation: 1,
            pointer_buttons: HashMap::new(),
            load_mode: config.load_mode,
            history_mode: config.history_mode,
            load: PageLoad::default(),
            pending: None,
            deferred_reader: None,
            load_commands: Vec::new(),
            body_replacer: None,
            router: None,
            route: None,
        }
    }

    pub fn load_mode(&self) -> PeltLoadMode {
        self.load_mode
    }

    pub fn history_mode(&self) -> PeltHistoryMode {
        self.history_mode
    }

    pub fn open(&mut self, request: SessionSpawnRequest) -> PeltHostEffect {
        let mut host_effect = PeltHostEffect::default();
        let request = request.with_viewport(self.viewport.0, self.viewport.1);
        self.load_request(request, HistoryCommit::Replace, &mut host_effect);
        host_effect
    }

    pub(crate) fn set_router(&mut self, router: PeltRouter<F>, route: PeltRoute) {
        if let Some(pending) = self.pending.as_mut() {
            pending.engine = router.engine_override.clone();
        }
        self.router = Some(router);
        self.route = Some(route);
    }

    pub fn route(&self) -> Option<&PeltRoute> {
        self.route.as_ref()
    }

    pub fn set_body_replacer(&mut self, replacer: PeltBodyReplacer<F>) {
        self.body_replacer = Some(replacer);
    }

    pub fn take_load_commands(&mut self) -> Vec<PeltLoadCommand> {
        std::mem::take(&mut self.load_commands)
    }

    pub fn pending_request(&self) -> Option<FetchRequestId> {
        self.pending.as_ref().map(|pending| pending.request)
    }

    /// The fetch finished with a disabled reader. Keep the source ready and
    /// preserve how this exact load would have changed its history.
    pub fn defer_reader(&mut self, request: FetchRequestId) -> bool {
        if !self.readers_only() || self.pending_request() != Some(request) {
            return false;
        }
        let Some(pending) = self.pending.take() else {
            return false;
        };
        let _ = self.load.stop_active();
        self.settle_document_state(false);
        self.deferred_reader = Some((request, pending.commit));
        true
    }

    /// Recheck a held response after the reader setting changes. A new
    /// navigation or a previous installation invalidates the request.
    pub fn open_deferred(
        &mut self,
        request: FetchRequestId,
        response: SessionSpawnRequest,
    ) -> Option<PeltHostEffect> {
        if response.body.is_none() || self.deferred_reader.as_ref()?.0 != request {
            return None;
        }
        let (_, commit) = self.deferred_reader.take()?;
        let mut effect = PeltHostEffect::default();
        let response = response.with_viewport(self.viewport.0, self.viewport.1);
        self.load_request(response, commit, &mut effect);
        Some(effect)
    }

    pub fn load_phase(&self) -> Option<&LoadPhase> {
        self.load.phase()
    }

    pub fn loaded_document(&self) -> Option<(&str, &LoadedDocument)> {
        self.load.document()
    }

    pub fn engine_id(&self) -> &str {
        &self.engine_id
    }

    pub fn address(&self) -> &str {
        &self.history[self.history_index].request.address
    }

    pub fn request(&self) -> &SessionSpawnRequest {
        &self.history[self.history_index].request
    }

    pub fn title(&self) -> Option<String> {
        self.session
            .as_ref()
            .inspect()
            .and_then(|report| report.title)
    }

    pub fn inspect(&self) -> Option<ContentReport> {
        self.session.as_ref().inspect()
    }

    pub fn document_state(&self) -> &PeltDocumentState {
        &self.document_state
    }

    pub fn session_generation(&self) -> u64 {
        self.session_generation
    }

    pub fn session_identity(&self) -> PeltSessionIdentity {
        PeltSessionIdentity {
            instance_id: self.instance_id,
            generation: self.session_generation,
        }
    }

    pub fn poll_cue_event(&mut self) -> Option<inker::webcue::Envelope> {
        self.retired_surface_events
            .pop_front()
            .or_else(|| inker::webcue::Surface::poll_event(&mut self.session))
    }
    pub fn cue_surface(&self) -> &inker::cue::SessionSurface<F> {
        &self.session
    }
    pub fn cue_surface_mut(&mut self) -> &mut inker::cue::SessionSurface<F> {
        self.session.host_address(self.address().to_owned());
        self.framed = None;
        &mut self.session
    }

    pub fn session(&self) -> &dyn DocumentSession<F> {
        self.session.as_ref()
    }

    pub fn text_input_state(&self) -> Option<&inker::webcue::TextInputState> {
        self.session.text_input_state()
    }

    pub fn session_mut(&mut self) -> &mut dyn DocumentSession<F> {
        self.framed = None;
        self.session.as_mut()
    }

    pub fn session_as_any_ref(&self) -> &dyn std::any::Any {
        self.session.as_ref().as_any_ref()
    }

    pub fn session_as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self.framed = None;
        self.session.as_mut().as_any()
    }

    pub fn set_page_zoom(&mut self, factor: f32) -> Result<DocumentZoomState, SessionError> {
        self.framed = None;
        self.session.as_mut().set_page_zoom(factor)
    }

    pub fn mark_document_presented(&mut self) {
        if matches!(self.document_state, PeltDocumentState::Loading { .. }) {
            self.document_state = PeltDocumentState::Ready;
        }
    }

    pub fn a11y_capability(&self) -> A11yCapability {
        self.session_engines
            .get(&self.engine_id)
            .expect("a live Pelt controller keeps its registered session engine")
            .a11y_capability()
    }

    pub fn accessibility_projection(&self) -> Option<DocumentA11yProjection> {
        self.session.as_ref().accessibility_projection()
    }

    pub fn accessibility_click_target(
        &self,
        target: DocumentA11yNodeId,
    ) -> Option<DocumentA11yClickTarget> {
        self.session.as_ref().accessibility_click_target(target)
    }

    pub fn dispatch_accessibility_action(&mut self, request: &DocumentA11yActionRequest) -> bool {
        let handled = self.session.as_mut().dispatch_accessibility_action(request);
        if handled {
            self.framed = None;
        }
        handled
    }

    pub fn clip(&self) -> Option<inker::DocumentClip> {
        self.session.as_ref().clip()
    }

    pub fn links(&self) -> Vec<inker::SessionLink> {
        self.session.as_ref().links()
    }

    pub fn text_target(&self, text: &str) -> Option<inker::SessionTextTarget> {
        self.session.as_ref().text_target(text)
    }

    pub fn can_go_back(&self) -> bool {
        self.history_index > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.history_index + 1 < self.history.len()
    }

    pub fn session_engines(&self) -> &SessionRegistry<F> {
        &self.session_engines
    }

    pub fn session_engines_mut(&mut self) -> Option<&mut SessionRegistry<F>> {
        Arc::get_mut(&mut self.session_engines)
    }

    pub fn surface_engines(&self) -> &SurfaceEngineRegistry {
        &self.surface_engines
    }

    pub fn surface_engines_mut(&mut self) -> Option<&mut SurfaceEngineRegistry> {
        Arc::get_mut(&mut self.surface_engines)
    }

    pub fn shares_registries_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.session_engines, &other.session_engines)
            && Arc::ptr_eq(&self.surface_engines, &other.surface_engines)
    }

    pub fn pump(&mut self) -> bool {
        self.framed = None;
        self.session.as_mut().pump(self.clock.now_ms());
        !self.session.as_mut().settled()
    }

    pub fn pending_work(&mut self) -> inker::session_engine::SessionPendingWork {
        self.session.as_mut().pending_work()
    }

    pub fn frame(&mut self, width: u32, height: u32) -> F {
        self.viewport = (width.max(1), height.max(1));
        let frame = self.session.frame(self.viewport.0, self.viewport.1);
        self.framed = Some((self.session_identity(), self.viewport));
        frame
    }

    pub fn try_frame(&mut self, width: u32, height: u32) -> Result<F, String> {
        self.viewport = (width.max(1), height.max(1));
        self.framed = None;
        let frame = self.session.try_frame(self.viewport.0, self.viewport.1)?;
        self.framed = Some((self.session_identity(), self.viewport));
        Ok(frame)
    }

    pub(crate) fn prepare_input(&mut self, width: u32, height: u32) {
        let viewport = (width.max(1), height.max(1));
        if self.framed != Some((self.session_identity(), viewport)) {
            drop(self.try_frame(viewport.0, viewport.1));
        }
    }

    pub fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        self.framed = None;
        self.session.as_mut().scroll_by(dx, dy)
    }

    pub fn scroll_at(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        self.framed = None;
        self.session.as_mut().scroll_at(x, y, dx, dy)
    }

    pub fn scroll_for_key(&mut self, key: SessionScrollKey) -> bool {
        self.framed = None;
        self.session.as_mut().scroll_for_key(key)
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        self.framed = None;
        let _ = inker::webcue::Surface::set_visible(&mut self.session, !hidden);
    }

    pub fn input(&mut self, input: SessionInput) -> PeltHostEffect {
        let pointer = if matches!(&input, SessionInput::Cancel) {
            None
        } else {
            PeltInput::Session(input.clone()).pointer()
        };
        self.input_for_pointer(input, pointer)
    }

    pub(crate) fn input_for_pointer(
        &mut self,
        input: SessionInput,
        pointer: Option<(i32, inker::PointerPhase, Option<inker::MouseButton>)>,
    ) -> PeltHostEffect {
        self.framed = None;
        let modifiers = input_modifiers(&input);
        let losing_focus = matches!(&input, SessionInput::Focus(false));
        let global_cancel = pointer.is_none() && matches!(&input, SessionInput::Cancel);
        let SessionInputResult {
            effect,
            cursor,
            capture,
            editable,
        } = match self.session.dispatch(input) {
            Ok(result) => result,
            Err(error) => {
                return PeltHostEffect {
                    error: Some(error.to_string()),
                    ..Default::default()
                };
            },
        };
        if let Some((id, phase, button)) = pointer {
            match phase {
                inker::PointerPhase::Down if effect.is_handled() || capture == Some(true) => {
                    *self.pointer_buttons.entry(id).or_default() |= input::button_bit(button);
                },
                inker::PointerPhase::Up => {
                    if let Some(buttons) = self.pointer_buttons.get_mut(&id) {
                        *buttons &= !input::button_bit(button);
                    }
                    if self.pointer_buttons.get(&id) == Some(&0) {
                        self.pointer_buttons.remove(&id);
                    }
                },
                inker::PointerPhase::Cancel => {
                    self.pointer_buttons.remove(&id);
                },
                _ => {},
            }
        }
        if losing_focus || global_cancel {
            self.pointer_buttons.clear();
        }
        let mut host_effect = PeltHostEffect {
            handled: effect.is_handled(),
            redraw: matches!(effect, SessionEffect::Handled | SessionEffect::Cancelled),
            cursor,
            pointer_capture: capture,
            editable,
            ..PeltHostEffect::default()
        };
        match effect {
            SessionEffect::Navigate(target) => self.follow(
                target,
                PeltNavigationCause::Link { modifiers },
                &mut host_effect,
            ),
            SessionEffect::Submit(submission) => match submission.method {
                SessionFormMethod::Get => {
                    let target = get_submission_target(&submission.action, &submission.fields);
                    self.follow(target, PeltNavigationCause::FormGet, &mut host_effect);
                },
                SessionFormMethod::Post if self.history_mode == PeltHistoryMode::Host => {
                    host_effect.handled = true;
                    host_effect.submission = Some(inker::SessionFormSubmission {
                        action: resolve_href(self.address(), &submission.action),
                        ..submission
                    });
                },
                SessionFormMethod::Post => {
                    let address = self.address().to_owned();
                    self.document_error(
                        address,
                        "POST form submission needs an injected request-body transport".to_owned(),
                        &mut host_effect,
                    );
                },
            },
            SessionEffect::Ignored | SessionEffect::Handled | SessionEffect::Cancelled => {},
        }
        host_effect
    }

    pub fn command(&mut self, command: SessionNavigationCommand) -> PeltHostEffect {
        if self.history_mode == PeltHistoryMode::Host {
            match command {
                SessionNavigationCommand::Back | SessionNavigationCommand::Forward => {
                    return PeltHostEffect::default();
                },
                SessionNavigationCommand::Address(address) => {
                    return self.open(self.request_for(&address, Asker::person()));
                },
                SessionNavigationCommand::Reload | SessionNavigationCommand::Stop => {},
            }
        }
        if self.load_mode == PeltLoadMode::Host {
            return self.host_load_command(command);
        }
        let mut host_effect = PeltHostEffect::default();
        match command {
            SessionNavigationCommand::Address(address) => {
                self.navigate_effect(address, &mut host_effect);
            },
            SessionNavigationCommand::Reload => {
                let HistoryEntry { engine_id, request } = self.history[self.history_index].clone();
                match self.spawn_with(&engine_id, &request) {
                    Ok(session) => {
                        if let Err(error) = self.install_session_from(engine_id, session) {
                            self.document_error(request.address, error, &mut host_effect);
                            return host_effect;
                        }
                        self.document_state = PeltDocumentState::Loading {
                            address: request.address.clone(),
                        };
                        host_effect.handled = true;
                        host_effect.redraw = true;
                        host_effect.navigated = true;
                    },
                    Err(error) => self.document_error(request.address, error, &mut host_effect),
                }
            },
            SessionNavigationCommand::Back => {
                if self.can_go_back() {
                    self.traverse_to(self.history_index - 1, &mut host_effect);
                }
            },
            SessionNavigationCommand::Forward => {
                if self.can_go_forward() {
                    self.traverse_to(self.history_index + 1, &mut host_effect);
                }
            },
            SessionNavigationCommand::Stop => {
                host_effect.handled = true;
            },
        }
        host_effect
    }

    pub fn accept_progress(
        &mut self,
        progress: PageProgress,
        admitted_at_ms: u64,
    ) -> PeltHostEffect {
        let mut host_effect = PeltHostEffect::default();
        let Some(pending) = self
            .pending
            .clone()
            .filter(|pending| pending.request == progress.request)
        else {
            return host_effect;
        };
        // A restricted reader receives the complete, admitted response only.
        if self.readers_only() {
            return host_effect;
        }
        let await_http_response = url::Url::parse(&progress.response_url)
            .is_ok_and(|url| matches!(url.scheme(), "http" | "https"));
        let url = progress.url.clone();
        if self
            .load
            .accept_progress(progress, admitted_at_ms)
            .is_none()
        {
            return host_effect;
        }
        if await_http_response {
            return host_effect;
        }
        let document = self
            .load
            .fetched(&url)
            .cloned()
            .expect("an accepted fragment retains its prefix");
        if pending.live {
            host_effect.redraw = self.replace_live_body(&url, &document.body);
            host_effect.handled = host_effect.redraw;
            return host_effect;
        }
        match self.open_loaded(&pending, &document) {
            Ok(()) => {
                if let Some(pending) = self.pending.as_mut() {
                    pending.live = true;
                }
                self.document_state = PeltDocumentState::Loading { address: url };
                host_effect.handled = true;
                host_effect.redraw = true;
                host_effect.navigated = true;
            },
            Err(error) => {
                host_effect.error = Some(error);
            },
        }
        host_effect
    }

    pub fn accept_outcome(&mut self, outcome: FetchOutcome, admitted_at_ms: u64) -> PeltHostEffect {
        let mut host_effect = PeltHostEffect::default();
        if self.pending_request() != Some(outcome.request) {
            return host_effect;
        }
        let mut pending = self.pending.take().expect("checked pending request");
        let url = outcome.url.clone();
        if self.readers_only() {
            // Redirected responses own their base URL. Recheck a history entry
            // against the current policy and response type before installation.
            pending.entry.address.clone_from(&url);
            pending.engine = None;
        }
        match self.load.accept_outcome(outcome, admitted_at_ms) {
            LoadAnswer::Stale => {},
            LoadAnswer::Document => {
                let document = self
                    .load
                    .fetched(&url)
                    .cloned()
                    .expect("a settled document is retained");
                if pending.live
                    && document.http_response.is_none()
                    && self.replace_live_body(&url, &document.body)
                {
                    host_effect.handled = true;
                    host_effect.redraw = true;
                    return host_effect;
                }
                match self.open_loaded(&pending, &document) {
                    Ok(()) => {
                        self.document_state = PeltDocumentState::Loading { address: url };
                        host_effect.handled = true;
                        host_effect.redraw = true;
                        host_effect.navigated = !pending.live;
                    },
                    Err(error) => self.document_error(url, error, &mut host_effect),
                }
            },
            LoadAnswer::Download(fetched) => {
                self.settle_document_state(pending.live);
                host_effect.handled = true;
                host_effect.download = Some(PeltDownload { url, fetched });
            },
            LoadAnswer::Failed(FetchFailure::Failed(message)) => {
                self.document_error(url, message, &mut host_effect);
            },
            LoadAnswer::Failed(FetchFailure::Cancelled) => {
                self.settle_document_state(pending.live);
                host_effect.redraw = true;
            },
            LoadAnswer::Failed(failure) => {
                host_effect.error = Some(failure.to_string());
                host_effect.handled = true;
                host_effect.redraw = true;
                self.document_state = PeltDocumentState::Awaiting {
                    address: url,
                    failure,
                };
            },
        }
        host_effect
    }

    fn host_load_command(&mut self, command: SessionNavigationCommand) -> PeltHostEffect {
        let mut host_effect = PeltHostEffect::default();
        match command {
            SessionNavigationCommand::Address(address) => {
                self.navigate_effect(address, &mut host_effect);
            },
            SessionNavigationCommand::Reload => {
                let entry = self.history[self.history_index].clone();
                self.load.forget_fetched();
                self.begin_load(entry.request, Some(entry.engine_id), HistoryCommit::Replace);
                host_effect.handled = true;
                host_effect.redraw = true;
            },
            SessionNavigationCommand::Back => {
                if self.can_go_back() {
                    self.begin_traverse(self.history_index - 1, &mut host_effect);
                }
            },
            SessionNavigationCommand::Forward => {
                if self.can_go_forward() {
                    self.begin_traverse(self.history_index + 1, &mut host_effect);
                }
            },
            SessionNavigationCommand::Stop => {
                if let Some(pending) = self.pending.take() {
                    if let Some(request) = self.load.stop_active() {
                        self.load_commands.push(PeltLoadCommand::Cancel { request });
                    }
                    self.settle_document_state(pending.live);
                    host_effect.redraw = true;
                }
                host_effect.handled = true;
            },
        }
        host_effect
    }

    fn begin_traverse(&mut self, index: usize, host_effect: &mut PeltHostEffect) {
        let entry = self.history[index].clone();
        self.begin_load(
            entry.request,
            Some(entry.engine_id),
            HistoryCommit::Traverse(index),
        );
        host_effect.handled = true;
        host_effect.redraw = true;
        host_effect.editable = false;
    }

    fn begin_load(
        &mut self,
        mut entry: SessionSpawnRequest,
        engine: Option<String>,
        commit: HistoryCommit,
    ) {
        self.deferred_reader = None;
        entry.body = None;
        entry.content_type = None;
        entry.http_response = None;
        let request = page_load::next_fetch_request_id();
        if let Some(superseded) = self.load.begin(request) {
            self.load_commands.push(PeltLoadCommand::Cancel {
                request: superseded,
            });
        }
        self.load_commands.push(PeltLoadCommand::Fetch {
            request,
            url: entry.address.clone(),
        });
        self.document_state = PeltDocumentState::Fetching {
            address: entry.address.clone(),
            request,
        };
        self.pending = Some(PendingLoad {
            request,
            entry,
            engine,
            commit,
            live: false,
        });
    }

    fn open_loaded(
        &mut self,
        pending: &PendingLoad,
        document: &LoadedDocument,
    ) -> Result<(), String> {
        let mut request = pending
            .entry
            .clone()
            .with_body(document.body.clone())
            .with_http_response(document.http_response.clone());
        request.content_type = document.content_type.clone();
        let (engine_id, route) = match &pending.engine {
            Some(engine_id) => (engine_id.clone(), None),
            None => self.document_route(&request)?,
        };
        let session = self.spawn_with(&engine_id, &request)?;
        self.install_session_from(engine_id.clone(), session)?;
        if route.is_some() {
            self.route = route;
        }
        if !pending.live {
            let entry = HistoryEntry {
                engine_id,
                request: pending.entry.clone(),
            };
            self.commit_entry(entry, pending.commit);
        }
        Ok(())
    }

    fn commit_entry(&mut self, entry: HistoryEntry, commit: HistoryCommit) {
        match commit {
            HistoryCommit::Push => {
                self.history.truncate(self.history_index + 1);
                self.history.push(entry);
                self.history_index += 1;
            },
            HistoryCommit::Replace => self.history[self.history_index] = entry,
            HistoryCommit::Traverse(index) => {
                self.history[index] = entry;
                self.history_index = index;
            },
        }
    }

    fn abandon_pending(&mut self) {
        self.deferred_reader = None;
        if self.pending.take().is_some()
            && let Some(request) = self.load.stop_active()
        {
            self.load_commands.push(PeltLoadCommand::Cancel { request });
        }
    }

    fn pinned_engine(&self) -> Option<String> {
        self.router
            .as_ref()
            .and_then(|router| router.engine_override.clone())
    }

    fn replace_live_body(&mut self, url: &str, body: &str) -> bool {
        self.body_replacer
            .is_some_and(|replace| replace(self.session.as_mut(), url, body))
    }

    fn settle_document_state(&mut self, live: bool) {
        if !live {
            self.document_state = PeltDocumentState::Ready;
        }
    }

    fn follow(
        &mut self,
        target: String,
        cause: PeltNavigationCause,
        host_effect: &mut PeltHostEffect,
    ) {
        let asker = self.session.as_mut().take_asker().unwrap_or_default();
        let request = self.request_for(&target, asker);
        if self.history_mode == PeltHistoryMode::Host {
            host_effect.handled = true;
            host_effect.navigation = Some(PeltNavigationRequest { request, cause });
            return;
        }
        self.load_request(request, HistoryCommit::Push, host_effect);
    }

    fn request_for(&self, target: &str, asker: Asker) -> SessionSpawnRequest {
        SessionSpawnRequest::new(resolve_href(self.address(), target))
            .with_viewport(self.viewport.0, self.viewport.1)
            .with_asker(asker)
    }

    fn navigate_effect(&mut self, target: String, host_effect: &mut PeltHostEffect) {
        let request = self.request_for(&target, Asker::person());
        self.load_request(request, HistoryCommit::Push, host_effect);
    }

    fn readers_only(&self) -> bool {
        self.router
            .as_ref()
            .is_some_and(|router| router.registries.readers_only())
    }

    fn load_request(
        &mut self,
        request: SessionSpawnRequest,
        commit: HistoryCommit,
        host_effect: &mut PeltHostEffect,
    ) {
        if self.readers_only() && request.body.is_none() {
            self.begin_load(request, None, commit);
            host_effect.handled = true;
            host_effect.redraw = true;
            return;
        }
        let choice = match self.route_load(&request) {
            Ok(choice) => choice,
            Err(error) => return self.document_error(request.address, error, host_effect),
        };
        let (engine_id, route) = match choice {
            LoadRoute::Surface(route) => {
                host_effect.handled = true;
                host_effect.redraw = true;
                host_effect.reroute = Some(PeltReroute { request, route });
                return;
            },
            LoadRoute::Document { engine_id, route } => (engine_id, route),
        };
        if request.body.is_some() {
            self.abandon_pending();
            let (engine_id, route) = match &self.router {
                Some(_) if self.pinned_engine().is_none() => match self.document_route(&request) {
                    Ok(choice) => choice,
                    Err(error) => {
                        return self.document_error(request.address, error, host_effect);
                    },
                },
                _ => (engine_id, route),
            };
            return self.spawn_and_commit(engine_id, route, request, commit, host_effect);
        }
        if self.load_mode == PeltLoadMode::Host {
            let pinned = self
                .pinned_engine()
                .or_else(|| self.router.is_none().then(|| engine_id.clone()));
            self.begin_load(request, pinned, commit);
            host_effect.handled = true;
            host_effect.redraw = true;
            host_effect.editable = false;
            return;
        }
        self.spawn_and_commit(engine_id, route, request, commit, host_effect);
    }

    fn spawn_and_commit(
        &mut self,
        engine_id: String,
        route: Option<PeltRoute>,
        request: SessionSpawnRequest,
        commit: HistoryCommit,
        host_effect: &mut PeltHostEffect,
    ) {
        match self.spawn_with(&engine_id, &request) {
            Ok(session) => {
                let address = request.address.clone();
                if let Err(error) = self.install_session_from(engine_id.clone(), session) {
                    return self.document_error(request.address, error, host_effect);
                }
                if route.is_some() {
                    self.route = route;
                }
                self.commit_entry(HistoryEntry { engine_id, request }, commit);
                self.document_state = PeltDocumentState::Loading { address };
                host_effect.handled = true;
                host_effect.redraw = true;
                host_effect.navigated = true;
                host_effect.editable = false;
            },
            Err(error) => self.document_error(request.address, error, host_effect),
        }
    }

    fn traverse_to(&mut self, index: usize, host_effect: &mut PeltHostEffect) {
        let HistoryEntry { engine_id, request } = self.history[index].clone();
        match self.spawn_with(&engine_id, &request) {
            Ok(session) => {
                if let Err(error) = self.install_session_from(engine_id, session) {
                    return self.document_error(request.address, error, host_effect);
                }
                self.history_index = index;
                self.document_state = PeltDocumentState::Loading {
                    address: request.address.clone(),
                };
                host_effect.handled = true;
                host_effect.redraw = true;
                host_effect.navigated = true;
                host_effect.editable = false;
            },
            Err(error) => self.document_error(request.address, error, host_effect),
        }
    }

    fn spawn_with(
        &self,
        engine_id: &str,
        request: &SessionSpawnRequest,
    ) -> Result<Box<dyn DocumentSession<F>>, String> {
        let mut request = request.clone();
        request.viewport = self.viewport;
        self.session_engines
            .spawn(engine_id, &request)
            .map_err(|error| format!("could not load {}: {error}", request.address))
    }

    fn route_load(&self, request: &SessionSpawnRequest) -> Result<LoadRoute, String> {
        let Some(router) = &self.router else {
            return Ok(LoadRoute::Document {
                engine_id: self.engine_id.clone(),
                route: None,
            });
        };
        router.registries.choose(
            &request.address,
            request.content_type.as_deref(),
            router.engine_override.as_deref(),
            false,
        )
    }

    fn document_route(
        &self,
        request: &SessionSpawnRequest,
    ) -> Result<(String, Option<PeltRoute>), String> {
        match &self.router {
            None => Ok((self.engine_id.clone(), None)),
            Some(router) => match router.registries.choose(
                &request.address,
                request.content_type.as_deref(),
                router.engine_override.as_deref(),
                true,
            )? {
                LoadRoute::Document { engine_id, route } => Ok((engine_id, route)),
                LoadRoute::Surface(_) => unreachable!("documents-only routing chose a surface"),
            },
        }
    }

    fn install_session_from(
        &mut self,
        engine_id: String,
        session: Box<dyn DocumentSession<F>>,
    ) -> Result<(), String> {
        let preserve_stream = self.session.shared_stream_claimed();
        if preserve_stream && self.retired_surface_events.len() + self.session.retirement_len() > 256 {
            return Err(
                "drain shared surface events before replacing the retained receiver".into(),
            );
        }
        let generation = self
            .session_generation
            .checked_add(1)
            .ok_or("Pelt session generation exhausted")?;
        let next = inker::cue::SessionSurface::new(
            session,
            inker::webcue::Scope {
                owner: self.instance_id.into(),
                generation,
            },
            engine_id.clone(),
            self.address().to_owned(),
            inker::webcue::Viewport {
                width: self.viewport.0.max(1),
                height: self.viewport.1.max(1),
                scale: 1.,
            },
            self.session_engines
                .get(&engine_id)
                .is_some_and(|engine| !matches!(engine.a11y_capability(), A11yCapability::Opaque)),
        )
        .map_err(|error| error.to_string())?;
        self.cancel_pointer_capture();
        inker::webcue::Surface::retire(&mut self.session).map_err(|error| error.to_string())?;
        while let Some(event) = inker::webcue::Surface::poll_event(&mut self.session) {
            if preserve_stream {
                self.retired_surface_events.push_back(event);
            } else {
                debug_assert!(!matches!(event.event,
                    inker::webcue::Event::Completed { .. }
                    | inker::webcue::Event::DocumentInput(_)
                    | inker::webcue::Event::NavigationRequested { .. }));
            }
        }
        self.session = next;
        self.session_generation = generation;
        self.engine_id = engine_id;
        self.framed = None;
        Ok(())
    }

    pub(crate) fn cancel_pointer_capture(&mut self) {
        if !self.pointer_buttons.is_empty() {
            self.pointer_buttons.clear();
            self.framed = None;
            let _ = self.session.dispatch(SessionInput::Cancel);
        }
    }

    fn document_error(
        &mut self,
        address: String,
        message: String,
        host_effect: &mut PeltHostEffect,
    ) {
        self.document_state = PeltDocumentState::Error {
            address,
            message: message.clone(),
        };
        host_effect.error = Some(message);
        host_effect.handled = true;
        host_effect.redraw = true;
    }
}

fn input_modifiers(input: &SessionInput) -> inker::SessionModifiers {
    match input {
        SessionInput::PointerButton { modifiers, .. }
        | SessionInput::PointerMoved { modifiers, .. }
        | SessionInput::Key { modifiers, .. } => *modifiers,
        _ => inker::SessionModifiers::default(),
    }
}

fn get_submission_target(action: &str, fields: &[(String, String)]) -> String {
    if fields.is_empty() {
        return action.to_owned();
    }
    let query = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(
            fields
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        )
        .finish();
    let (base, fragment) = action
        .split_once('#')
        .map_or((action, None), |(base, fragment)| (base, Some(fragment)));
    let separator = if base.contains('?') { '&' } else { '?' };
    let mut target = format!("{base}{separator}{query}");
    if let Some(fragment) = fragment {
        target.push('#');
        target.push_str(fragment);
    }
    target
}
