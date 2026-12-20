use crate::PeltRegistries;
pub use genet_documents::{LiveryHostLayer, LiveryHostLayerFn};
pub use genet_host_api::ResourceFetcher;
use inker::{
    EngineDocument, EngineProfileBinding, SessionEngine, SessionError, SessionRegistry,
    SessionSpawnRequest, SurfaceEngineRegistry,
    routing::{EngineRoutePolicy, EngineRouteRule, SurfaceContractMode},
};
use mere_document_lanes::{ReaderSessionEngine, SmolwebTheme};
use netrender::Scene;

#[derive(Clone, Default)]
pub struct HeldResources(pub std::collections::BTreeMap<String, Vec<u8>>);
impl genet_host_api::ResourceFetcher for HeldResources {
    fn fetch(&self, address: &str) -> Option<Vec<u8>> {
        if address.starts_with("data:") {
            genet_host_api::ResourceFetcher::fetch(&genet_documents::LocalFetcher, address)
        } else {
            self.0.get(address).cloned()
        }
    }

    fn fetch_request(
        &self,
        request: &genet_host_api::ResourceRequest,
    ) -> Option<genet_host_api::ResourceFetchResponse> {
        if request.url.starts_with("data:") {
            genet_documents::LocalFetcher.fetch_request(request)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod held_resource_contract {
    use super::*;

    #[test]
    fn held_https_bytes_do_not_claim_http_response_metadata() {
        let address = "https://example.test/held";
        let mut held = HeldResources::default();
        held.0.insert(address.into(), b"cached".to_vec());
        assert_eq!(held.fetch(address), Some(b"cached".to_vec()));
        assert!(
            held.fetch_request(&genet_host_api::ResourceRequest::plain_get(address))
                .is_none()
        );
    }
}

pub const DOCUMENT_ENGINE_ID: &str = "mere.document";

pub struct DocumentSessionEngine;
impl SessionEngine<Scene> for DocumentSessionEngine {
    fn engine_id(&self) -> &str {
        DOCUMENT_ENGINE_ID
    }
    fn spawn(
        &self,
        request: &SessionSpawnRequest,
    ) -> Result<Box<dyn inker::DocumentSession<Scene>>, SessionError> {
        let document: EngineDocument = serde_document(request)?;
        let doc = mere_document_lanes::SmolwebDocument::from_document_with_theme(
            document,
            SmolwebTheme::System,
        );
        Ok(Box::new(mere_document_lanes::SmolwebDocumentSession::new(
            doc,
            request.viewport,
        )))
    }
}
fn serde_document(request: &SessionSpawnRequest) -> Result<EngineDocument, SessionError> {
    let body = request.body.as_deref().ok_or_else(|| {
        SessionError::Unsupported("A retained document requires held content".into())
    })?;
    let document: EngineDocument =
        serde_json::from_str(body).map_err(|e| SessionError::SpawnFailed(e.to_string()))?;
    if document.address != request.address
        || document.provenance.source_kind.as_deref() != Some(DOCUMENT_ENGINE_ID)
    {
        return Err(SessionError::SpawnFailed(
            "Retained document presentation identity differs".into(),
        ));
    }
    Ok(document)
}

pub fn sessions() -> SessionRegistry<Scene> {
    sessions_with_resources(HeldResources::default())
}
pub fn sessions_with_resources(resources: HeldResources) -> SessionRegistry<Scene> {
    sessions_with_fetcher(resources)
}
pub fn sessions_with_fetcher<Fetch: ResourceFetcher + Send + Sync + 'static>(
    resources: Fetch,
) -> SessionRegistry<Scene> {
    sessions_with_fetcher_and_fonts(resources, Vec::new())
}
pub fn sessions_with_fetcher_and_fonts<Fetch: ResourceFetcher + Send + Sync + 'static>(
    resources: Fetch,
    fonts: Vec<Vec<u8>>,
) -> SessionRegistry<Scene> {
    sessions_with_presentation(resources, fonts, None)
}
pub fn sessions_with_presentation<Fetch: ResourceFetcher + Send + Sync + 'static>(
    resources: Fetch,
    fonts: Vec<Vec<u8>>,
    family: Option<String>,
) -> SessionRegistry<Scene> {
    sessions_with_generic_fonts(resources, fonts, family.into_iter().collect(), Vec::new())
}

pub fn sessions_with_generic_fonts<Fetch: ResourceFetcher + Send + Sync + 'static>(
    resources: Fetch,
    fonts: Vec<Vec<u8>>,
    families: Vec<String>,
    generic_fonts: Vec<(String, Vec<u8>)>,
) -> SessionRegistry<Scene> {
    sessions_with_host_layer(resources, fonts, families, generic_fonts, None)
}

pub fn sessions_with_host_layer<Fetch: ResourceFetcher + Send + Sync + 'static>(
    resources: Fetch,
    fonts: Vec<Vec<u8>>,
    families: Vec<String>,
    generic_fonts: Vec<(String, Vec<u8>)>,
    host_layer: Option<genet_documents::LiveryHostLayerFn>,
) -> SessionRegistry<Scene> {
    let family = (!families.is_empty()).then(|| {
        families.iter().map(|name| serde_json::to_string(name).unwrap())
            .collect::<Vec<_>>().join(", ")
    });
    let sheets = family
        .as_ref()
        .map(|family| {
            format!("* {{font-family:{family} !important;}}")
        })
        .into_iter()
        .collect::<Vec<_>>();
    let mut sessions = SessionRegistry::new();
    let engines: Vec<Box<dyn SessionEngine<Scene>>> = vec![
        Box::new({
            let engine = genet_documents::LiverySessionEngine::with_author_css(resources, sheets);
            match host_layer {
                Some(layer) => engine.with_host_layer(layer),
                None => engine,
            }
        }),
        Box::new(ReaderSessionEngine::new(SmolwebTheme::System)),
        Box::new(DocumentSessionEngine),
        Box::new(mere_document_lanes::retained_clip::ClipSessionEngine),
    ];
    for inner in engines {
        sessions.register(Box::new(FontEngine {
            inner,
            fonts: fonts.clone(),
            family: family.clone(),
            generic_fonts: generic_fonts.clone(),
        }));
    }

    sessions
}

pub fn route_policy() -> EngineRoutePolicy {
    let mut policy = EngineRoutePolicy::default();
    for rule in &mut policy.rules {
        if rule.engine_id == inker::routing::ENGINE_GENET_WEB {
            rule.engine_id = inker::routing::ENGINE_GENET_LIVERY.into();
        }
    }
    policy.fallback.engine_id = inker::routing::ENGINE_GENET_LIVERY.into();
    policy.rules.insert(
        0,
        EngineRouteRule::content_type(
            ["application/vnd.mere.clip+json"],
            mere_document_lanes::retained_clip::ENGINE_ID,
            SurfaceContractMode::CompositedTexture,
        ),
    );
    policy.rules.insert(
        0,
        EngineRouteRule::content_type(
            ["application/vnd.mere.document+json"],
            DOCUMENT_ENGINE_ID,
            SurfaceContractMode::CompositedTexture,
        ),
    );
    policy
}

pub fn registries(
    workspace_id: impl Into<String>,
    policy: EngineRoutePolicy,
    profile: EngineProfileBinding,
) -> PeltRegistries<Scene> {
    PeltRegistries::new(
        sessions(),
        SurfaceEngineRegistry::new(),
        policy,
        workspace_id,
        inker::routing::ENGINE_GENET_LIVERY,
        profile,
    )
    .with_host_history()
    .with_host_loading()
}

struct FontEngine {
    inner: Box<dyn SessionEngine<Scene>>,
    fonts: Vec<Vec<u8>>,
    family: Option<String>,
    generic_fonts: Vec<(String, Vec<u8>)>,
}
impl SessionEngine<Scene> for FontEngine {
    fn engine_id(&self) -> &str {
        self.inner.engine_id()
    }
    fn spawn(
        &self,
        request: &SessionSpawnRequest,
    ) -> Result<Box<dyn inker::DocumentSession<Scene>>, SessionError> {
        let mut session = self.inner.spawn(request)?;
        if self.fonts.is_empty() && self.generic_fonts.is_empty() {
            return Ok(session);
        }
        if let Some(doc) = session
            .as_any()
            .downcast_mut::<mere_document_lanes::SmolwebDocumentSession>()
        {
            doc.document_mut().set_fonts(self.fonts.clone());
            doc.document_mut().set_generic_fonts(self.generic_fonts.clone())
                .map_err(|error| SessionError::SpawnFailed(format!("Invalid host font roles: {error:?}")))?;
            if let Some(family) = &self.family {
                doc.document_mut().set_font_family(family);
            }
        } else if let Some(doc) = session
            .as_any()
            .downcast_mut::<mere_document_lanes::ReaderDocumentSession>()
        {
            doc.set_fonts(self.fonts.clone());
            doc.set_generic_fonts(self.generic_fonts.clone())
                .map_err(|error| SessionError::SpawnFailed(format!("Invalid host font roles: {error:?}")))?;
            if let Some(family) = &self.family {
                doc.set_font_family(family);
            }
        } else if let Some(doc) = session
            .as_any()
            .downcast_mut::<genet_documents::LiveryDocumentSession>()
        {
            use genet_document_resources::{ResolvedResource, ResourceKind};
            let mut held = doc.resource_set().clone();
            for (index, bytes) in self.fonts.iter().enumerate() {
                let address = format!("mere:pelt/host-font/{index}");
                held.resources.push(ResolvedResource {
                    kind: ResourceKind::Font,
                    authored_url: address.clone(),
                    resolved_url: address.clone(),
                    final_url: address,
                    content_type: Some("font/ttf".into()),
                    bytes: bytes.clone(),
                });
            }
            doc.replace_resource_bytes(held)
                .map_err(SessionError::SpawnFailed)?;
        }
        Ok(session)
    }
}
