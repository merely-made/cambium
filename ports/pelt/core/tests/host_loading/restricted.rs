use super::*;
use inker::routing::{EngineRoutePolicy, EngineRouteRule, ReaderAvailability, SurfaceContractMode};
use pelt_core::{PeltRegistries, PeltTileRequest, PeltWorkspace};
use workbench::{ContentSource, DocumentRef, Tile, TileId, TileTree};

fn readers(sessions: SessionRegistry<String>, enabled: bool) -> PeltRegistries<String> {
    let mut policy = EngineRoutePolicy::default();
    policy.rules.insert(
        0,
        EngineRouteRule::content_type(
            ["text/gemini"],
            "body",
            SurfaceContractMode::CompositedTexture,
        ),
    );
    PeltRegistries::readers(sessions, policy, "test", move |_| enabled)
}

#[test]
fn no_implicit_fallback_for_missing_or_disabled_pinned_reader() {
    let absent = readers(SessionRegistry::new(), true);
    let mut sessions = SessionRegistry::new();
    let spawns = Spawns::default();
    sessions.register(Box::new(BodyEngine {
        spawns: spawns.clone(),
    }));
    let disabled = readers(sessions, false);
    for (registry, reason) in [
        (absent, ReaderAvailability::Absent),
        (disabled, ReaderAvailability::Disabled),
    ] {
        let route = registry.reader_route(START, Some("text/gemini"), Some("body"));
        assert!(route.selected.is_none());
        assert_eq!(route.skipped[0].reason, reason);
        assert_eq!(
            route
                .skipped
                .iter()
                .filter(|s| s.engine_id == "body")
                .count(),
            1
        );
    }
    assert!(spawns.lock().unwrap().is_empty());
}

#[test]
fn wait_for_a_held_response_before_creating_a_destination() {
    let mut sessions = SessionRegistry::new();
    let spawns = Spawns::default();
    sessions.register(Box::new(BodyEngine {
        spawns: spawns.clone(),
    }));
    let id = TileId(1);
    let tile = Tile {
        id,
        title: "Start".to_owned(),
        content: ContentSource::Document(DocumentRef(START.to_owned())),
        accent: None,
    };
    let mut workspace = PeltWorkspace::try_routed(
        TileTree::single(tile),
        readers(sessions, true),
        |_| {
            Ok(PeltTileRequest::from_request(
                SessionSpawnRequest::new(START)
                    .with_body("# Start")
                    .with_content_type("text/gemini"),
            ))
        },
        || Box::new(TestClock),
    )
    .unwrap();
    let before = workspace.document_session_identity(id);
    workspace.command_for(id, SessionNavigationCommand::Address(NEXT.into()));
    let commands = workspace.take_load_commands(id);
    let [PeltLoadCommand::Fetch { request, .. }] = commands.as_slice() else {
        panic!("expected a fetch")
    };
    workspace.accept_progress(id, fragment(*request, NEXT, b"# next"), 1);
    assert_eq!(before, workspace.document_session_identity(id));
    workspace.command_for(id, SessionNavigationCommand::Stop);
    assert_eq!(
        workspace.take_load_commands(id),
        [PeltLoadCommand::Cancel { request: *request }]
    );
    workspace.accept_outcome(id, page(*request, NEXT, "late"), 2);
    assert_eq!(before, workspace.document_session_identity(id));
    workspace.command_for(id, SessionNavigationCommand::Address(NEXT.into()));
    let requests = workspace.take_load_commands(id);
    let [PeltLoadCommand::Fetch { request, .. }] = requests.as_slice() else {
        panic!("expected a fetch")
    };
    assert!(
        workspace
            .accept_outcome(id, page(*request, NEXT, "held"), 3)
            .navigated
    );
    assert_eq!(workspace.controller(id).unwrap().address(), NEXT);
    assert_eq!(spawns.lock().unwrap().len(), 2);

    // A reader enabled after Back resumes a traversal, not a replacement.
    let ctrl = workspace.controller_mut(id).unwrap();
    ctrl.command(SessionNavigationCommand::Back);
    let request = ctrl.pending_request().unwrap();
    let held = || {
        SessionSpawnRequest::new(START)
            .with_content_type("text/gemini")
            .with_body("# Start")
    };
    assert!(ctrl.defer_reader(request));
    assert_eq!(ctrl.pending_request(), None);
    assert!(ctrl.open_deferred(request, held()).unwrap().navigated);
    assert!(ctrl.can_go_forward());
    assert!(ctrl.open_deferred(request, held()).is_none());

    ctrl.command(SessionNavigationCommand::Forward);
    let stale = ctrl.pending_request().unwrap();
    assert!(ctrl.defer_reader(stale));
    ctrl.command(SessionNavigationCommand::Reload);
    assert!(ctrl.open_deferred(stale, held()).is_none());
    assert_eq!(spawns.lock().unwrap().len(), 3);
}
