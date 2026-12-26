use super::*;
use document_session_api::a11y::accesskit_node;
use std::sync::atomic::AtomicU64;
use uxtree::envelope::{Address, Envelope};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum WorkspaceA11yFocus {
    Frisket(FrisketA11yTarget),
    Document(AccessNodeId),
}

impl WorkspaceApp {
    fn document_action_is_current(
        &mut self,
        target: DocumentA11yActionTarget,
        action: DocumentA11yAction,
    ) -> bool {
        if self.workspace.document_session_identity(target.tile) != Some(target.session_identity)
            || self.workspace.content_rect(target.tile) != Some(target.content_rect)
            || !self
                .workspace
                .pool()
                .admits(&target.tile, target.placement_generation)
            || !target.supports(action)
        {
            return false;
        }
        if self.workspace.pool_mut().prepare(&target.tile).is_err() {
            return false;
        }
        let Some(controller) = self.workspace.controller(target.tile) else {
            return false;
        };
        let Some(projection) = controller.accessibility_projection() else {
            return false;
        };
        projection.revision() == target.revision
            && projection.node(target.local_node).is_some_and(|node| {
                node.actions.contains(&action) && !node.state.disabled && !node.state.hidden
            })
    }

    fn current_document_click_point(
        &mut self,
        target: DocumentA11yActionTarget,
    ) -> Option<(f32, f32)> {
        if !self.document_action_is_current(target, DocumentA11yAction::Click) {
            return None;
        }
        let controller = self.workspace.controller(target.tile)?;
        let point = controller.accessibility_click_target(target.local_node)?;
        if point.revision != target.revision {
            return None;
        }
        let point = (
            target.content_rect.x + point.point.x,
            target.content_rect.y + point.point.y,
        );
        target
            .content_rect
            .contains(point.0, point.1)
            .then_some(point)
    }

    fn dispatch_document_action(
        &mut self,
        target: DocumentA11yActionTarget,
        action: DocumentA11yAction,
        data: Option<DocumentA11yActionData>,
    ) -> bool {
        if !self.document_action_is_current(target, action) {
            return false;
        }
        let Some(controller) = self.workspace.controller_mut(target.tile) else {
            return false;
        };
        controller.dispatch_accessibility_action(&DocumentA11yActionRequest {
            revision: target.revision,
            target: target.local_node,
            action,
            data,
        })
    }

    pub(in crate::workspace_viewer) fn apply_accessibility_request(
        &mut self,
        request: A11yActionRequest,
    ) -> bool {
        let Some(target) = self.accessibility.action_for_request(&request) else {
            return false;
        };
        match (request.action, target) {
            (Action::ScrollIntoView, WorkspaceA11yActionTarget::Frisket(node)) => {
                self.frisket.scroll_accessible_node_into_view(node)
            },
            (Action::Focus, WorkspaceA11yActionTarget::Frisket(node)) => {
                let Some(target) = self.frisket.accessibility_target(node) else {
                    return false;
                };
                let before = self.accessibility.focus.clone();
                self.focus_chrome(target);
                self.accessibility.focus != before
            },
            (Action::Click, WorkspaceA11yActionTarget::Frisket(node)) => {
                let target = self.frisket.accessibility_target(node);
                target.is_some_and(|target| self.press_chrome(target))
            },
            (
                action @ (Action::Increment | Action::Decrement),
                WorkspaceA11yActionTarget::Frisket(node),
            ) => match self.frisket.accessibility_target(node) {
                Some(FrisketA11yTarget::Divider(at)) => {
                    self.step_divider(at, action == Action::Increment)
                },
                _ => false,
            },
            (Action::SetValue, WorkspaceA11yActionTarget::Frisket(node)) => {
                if self.frisket.accessibility_target(node)
                    != Some(FrisketA11yTarget::ChromeAction(ChromeAction::Address))
                {
                    return false;
                }
                let Some(ActionData::Value(value)) = request.data else {
                    return false;
                };
                if !self.apply_chrome_action(ChromeAction::Address) {
                    return false;
                }
                let Some(input) = self.chrome_address.as_mut() else {
                    return false;
                };
                input.value = value.into();
                input.replace_on_insert = false;
                self.submit_chrome_address()
            },
            (Action::Focus, WorkspaceA11yActionTarget::Document(target)) => self
                .document_action_is_current(target, DocumentA11yAction::Focus)
                .then(|| {
                    self.leave_chrome();
                    self.accessibility
                        .set_focus(WorkspaceA11yFocus::Document(request.target_node))
                })
                .unwrap_or(false),
            (Action::Click, WorkspaceA11yActionTarget::Document(target)) => {
                if self.workspace.has_active_pointer_capture() {
                    return false;
                }
                let Some((x, y)) = self.current_document_click_point(target) else {
                    return false;
                };
                self.route_accessibility_pointer_click(
                    target.tile,
                    target.session_identity,
                    target.content_rect,
                    x,
                    y,
                )
            },
            (Action::SetValue, WorkspaceA11yActionTarget::Document(target)) => {
                let Some(ActionData::Value(value)) = request.data else {
                    return false;
                };
                self.dispatch_document_action(
                    target,
                    DocumentA11yAction::SetValue,
                    Some(DocumentA11yActionData::Value(value.into())),
                )
            },
            (Action::ScrollIntoView, WorkspaceA11yActionTarget::Document(target)) => {
                self.dispatch_document_action(target, DocumentA11yAction::ScrollIntoView, None)
            },
            (Action::Increment, WorkspaceA11yActionTarget::Document(target)) => {
                self.dispatch_document_action(target, DocumentA11yAction::Increment, None)
            },
            (Action::Decrement, WorkspaceA11yActionTarget::Document(target)) => {
                self.dispatch_document_action(target, DocumentA11yAction::Decrement, None)
            },
            _ => false,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) enum WorkspaceA11yActionTarget {
    Frisket(genet_scripted_dom::NodeId),
    Document(DocumentA11yActionTarget),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct DocumentA11yActionTarget {
    pub(super) tile: TileId,
    pub(super) session_identity: PeltSessionIdentity,
    pub(super) revision: u64,
    pub(super) placement_generation: u64,
    pub(super) local_node: DocumentA11yNodeId,
    pub(super) content_rect: WorkspaceRect,
    pub(super) actions: u8,
}

impl DocumentA11yActionTarget {
    const CLICK: u8 = 1 << 0;
    const FOCUS: u8 = 1 << 1;
    const SET_VALUE: u8 = 1 << 2;
    const SCROLL_INTO_VIEW: u8 = 1 << 3;
    const INCREMENT: u8 = 1 << 4;
    const DECREMENT: u8 = 1 << 5;

    fn from_actions(actions: &[DocumentA11yAction]) -> u8 {
        actions.iter().fold(0, |bits, action| {
            bits | match action {
                DocumentA11yAction::Click => Self::CLICK,
                DocumentA11yAction::Focus => Self::FOCUS,
                DocumentA11yAction::SetValue => Self::SET_VALUE,
                DocumentA11yAction::ScrollIntoView => Self::SCROLL_INTO_VIEW,
                DocumentA11yAction::Increment => Self::INCREMENT,
                DocumentA11yAction::Decrement => Self::DECREMENT,
            }
        })
    }

    pub(super) fn supports(self, action: DocumentA11yAction) -> bool {
        let bit = match action {
            DocumentA11yAction::Click => Self::CLICK,
            DocumentA11yAction::Focus => Self::FOCUS,
            DocumentA11yAction::SetValue => Self::SET_VALUE,
            DocumentA11yAction::ScrollIntoView => Self::SCROLL_INTO_VIEW,
            DocumentA11yAction::Increment => Self::INCREMENT,
            DocumentA11yAction::Decrement => Self::DECREMENT,
        };
        self.actions & bit != 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct DocumentA11ySession {
    pub(super) identity: PeltSessionIdentity,
}

pub(super) struct DocumentA11yNamespace {
    pub(super) session_identity: PeltSessionIdentity,
    pub(super) global_ids: HashMap<AccessNodeId, AccessNodeId>,
}

impl DocumentA11yNamespace {
    fn new(session_identity: PeltSessionIdentity) -> Self {
        Self {
            session_identity,
            global_ids: HashMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct DocumentProducer {
    pub(super) window: u64,
    pub(super) tile: TileId,
    pub(super) session: PeltSessionIdentity,
}

type DocumentEnvelope = Envelope<DocumentProducer, DocumentA11yActionTarget, TileId>;
type DocumentEnvelopes = HashMap<AccessNodeId, DocumentEnvelope>;
type FrisketRoutes = HashMap<AccessNodeId, genet_scripted_dom::NodeId>;

pub(super) struct WorkspaceA11yProjection {
    pub(super) tree: TreeUpdate,
    pub(super) root: AccessNodeId,
    pub(super) frisket_routes: FrisketRoutes,
    pub(super) documents: DocumentEnvelopes,
}

pub(super) struct DocumentA11yChild {
    pub(super) tile: TileId,
    pub(super) session_identity: PeltSessionIdentity,
    pub(super) aperture: AccessNodeId,
    pub(super) projection: DocumentA11yProjection,
    pub(super) content_rect: WorkspaceRect,
    pub(super) placement_generation: u64,
}

pub(super) struct WorkspaceAccessibility {
    pub(super) bridge: AccessKitBridge,
    pub(super) window_revealed: bool,
    pub(super) last_install_error: Option<String>,
    frisket_routes: FrisketRoutes,
    documents: DocumentEnvelopes,
    producer_window: u64,
    pub(super) focus: Option<WorkspaceA11yFocus>,
    pub(super) child_namespaces: HashMap<TileId, DocumentA11yNamespace>,
    pub(super) assigned_child_ids: HashSet<AccessNodeId>,
    pub(super) next_child_node_id: u64,
    pub(super) wake: Arc<AtomicBool>,
}

impl WorkspaceAccessibility {
    pub(super) fn new() -> Self {
        static NEXT_WINDOW: AtomicU64 = AtomicU64::new(1);
        let producer_window = NEXT_WINDOW
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("Pelt accessibility window IDs exhausted");
        let wake = Arc::new(AtomicBool::new(false));
        let requested = Arc::clone(&wake);
        Self {
            bridge: AccessKitBridge::new(move || {
                requested.store(true, Ordering::Release);
            }),
            window_revealed: false,
            last_install_error: None,
            frisket_routes: HashMap::new(),
            documents: HashMap::new(),
            producer_window,
            focus: None,
            child_namespaces: HashMap::new(),
            assigned_child_ids: HashSet::new(),
            next_child_node_id: 1_u64 << 63,
            wake,
        }
    }

    pub(super) fn prepare(
        &mut self,
        projection: WorkspaceA11yProjection,
        scale_factor: f64,
    ) -> TreeUpdate {
        self.frisket_routes = projection.frisket_routes;
        self.documents = projection.documents;
        let mut tree = projection.tree;
        if let Some(WorkspaceA11yFocus::Document(id)) = self.focus.as_ref()
            && self
                .documents
                .get(id)
                .is_some_and(|node| node.provenance.actions != 0)
        {
            tree.focus = *id;
        }
        if let Some((_, root)) = tree.nodes.iter_mut().find(|(id, _)| *id == projection.root) {
            root.set_transform(Affine::scale(scale_factor));
        }
        tree
    }

    pub(super) fn sync(
        &mut self,
        window: &dyn Window,
        projection: WorkspaceA11yProjection,
        scale_factor: f64,
    ) -> Vec<A11yActionRequest> {
        let node_count = projection.tree.nodes.len();
        let tree = self.prepare(projection, scale_factor);
        if self.bridge.status() != BridgeStatus::Installed {
            match self.bridge.install(window, tree) {
                Ok(()) => {
                    self.last_install_error = None;
                    eprintln!(
                        "[pelt] accessibility {:?}, {node_count} retained workspace nodes projected",
                        self.bridge.status()
                    );
                },
                Err(error) => {
                    if self.last_install_error.as_deref() != Some(error.as_str()) {
                        eprintln!("[pelt] accessibility install failed: {error}");
                    }
                    self.last_install_error = Some(error);
                },
            }
            if !self.window_revealed {
                window.set_visible(true);
                self.window_revealed = true;
            }
            return self.bridge.drain_actions();
        }
        self.bridge.update(tree);
        self.bridge.drain_actions()
    }

    pub(super) fn action_for_request(
        &self,
        request: &A11yActionRequest,
    ) -> Option<WorkspaceA11yActionTarget> {
        if request.target_tree != accesskit::TreeId::ROOT {
            return None;
        }
        self.action_for(request.target_node)
    }

    pub(super) fn action_for(&self, id: AccessNodeId) -> Option<WorkspaceA11yActionTarget> {
        if let Some(document) = self.documents.get(&id) {
            let target = document.provenance;
            return (target.actions != 0).then_some(WorkspaceA11yActionTarget::Document(target));
        }
        self.frisket_routes
            .get(&id)
            .copied()
            .map(WorkspaceA11yActionTarget::Frisket)
    }

    pub(super) fn set_focus(&mut self, target: WorkspaceA11yFocus) -> bool {
        if self.focus.as_ref() == Some(&target) {
            return false;
        }
        self.focus = Some(target);
        true
    }

    /// Which of the window's own controls has the focus, and with it the keyboard.
    pub(super) fn frisket_focus(&self) -> Option<&FrisketA11yTarget> {
        match self.focus.as_ref() {
            Some(WorkspaceA11yFocus::Frisket(target)) => Some(target),
            Some(WorkspaceA11yFocus::Document(_)) | None => None,
        }
    }

    /// Takes the focus from the window's own controls, and says whether they had it.
    pub(super) fn leave_frisket(&mut self) -> bool {
        let was_there = self.frisket_focus().is_some();
        if was_there {
            self.focus = None;
        }
        was_there
    }

    fn retain_document_namespaces(&mut self, live_sessions: &HashMap<TileId, DocumentA11ySession>) {
        self.child_namespaces.retain(|tile, namespace| {
            live_sessions.get(tile)
                == Some(&DocumentA11ySession {
                    identity: namespace.session_identity,
                })
        });
    }

    pub(super) fn child_global_id(
        &mut self,
        tile: TileId,
        session_identity: PeltSessionIdentity,
        local_id: AccessNodeId,
        shell_ids: &HashSet<AccessNodeId>,
    ) -> AccessNodeId {
        let reset_namespace = self.child_namespaces.get(&tile).is_some_and(|namespace| {
            namespace.session_identity != session_identity
                || namespace
                    .global_ids
                    .values()
                    .any(|id| shell_ids.contains(id))
        });
        if reset_namespace {
            self.child_namespaces.remove(&tile);
        }
        if let Some(id) = self
            .child_namespaces
            .get(&tile)
            .and_then(|namespace| namespace.global_ids.get(&local_id))
        {
            return *id;
        }

        let global_id = self.allocate_child_id(shell_ids);
        let namespace = self
            .child_namespaces
            .entry(tile)
            .or_insert_with(|| DocumentA11yNamespace::new(session_identity));
        debug_assert_eq!(namespace.session_identity, session_identity);
        namespace.global_ids.insert(local_id, global_id);
        global_id
    }

    pub(super) fn allocate_child_id(&mut self, shell_ids: &HashSet<AccessNodeId>) -> AccessNodeId {
        loop {
            let candidate = AccessNodeId(self.next_child_node_id);
            self.next_child_node_id = self
                .next_child_node_id
                .checked_add(1)
                .expect("Pelt accessibility child node IDs exhausted");
            if !shell_ids.contains(&candidate) && self.assigned_child_ids.insert(candidate) {
                return candidate;
            }
        }
    }

    fn clear_stale_document_focus(&mut self, documents: &DocumentEnvelopes) {
        let Some(WorkspaceA11yFocus::Document(id)) = self.focus.as_ref() else {
            return;
        };
        if !documents
            .get(id)
            .is_some_and(|node| node.provenance.actions != 0)
        {
            self.focus = None;
        }
    }

    pub(super) fn child_id_is_reserved(&self, id: AccessNodeId) -> bool {
        self.assigned_child_ids.contains(&id)
    }

    pub(super) fn status(&self) -> BridgeStatus {
        self.bridge.status()
    }

    pub(super) fn update_window_focus(&mut self, focused: bool) {
        self.bridge.update_window_focus(focused);
    }

    pub(super) fn take_wake(&self) -> bool {
        self.wake.swap(false, Ordering::AcqRel)
    }
}

fn append_document_child(
    accessibility: &mut WorkspaceAccessibility,
    tree: &mut TreeUpdate,
    documents: &mut DocumentEnvelopes,
    shell_ids: &HashSet<AccessNodeId>,
    child: DocumentA11yChild,
) {
    let DocumentA11yChild {
        tile,
        session_identity,
        aperture,
        projection,
        content_rect,
        placement_generation,
    } = child;
    let local_ids = projection
        .nodes()
        .iter()
        .map(|node| {
            let local = AccessNodeId(node.id.get());
            let global = accessibility.child_global_id(tile, session_identity, local, shell_ids);
            (node.id, global)
        })
        .collect::<HashMap<_, _>>();
    let Some(&child_root) = local_ids.get(&projection.root()) else {
        return;
    };
    let Some((_, aperture_node)) = tree.nodes.iter_mut().find(|(id, _)| *id == aperture) else {
        return;
    };
    aperture_node.set_children([child_root]);
    for semantic in projection.nodes() {
        let Some(&global_id) = local_ids.get(&semantic.id) else {
            continue;
        };
        let mut node = accesskit_node(semantic, |id| local_ids.get(&id).copied());
        if semantic.id == projection.root() {
            node.set_transform(Affine::translate((
                f64::from(content_rect.x),
                f64::from(content_rect.y),
            )));
        }
        if semantic.state.focused && accessibility.frisket_focus().is_none() {
            tree.focus = global_id;
        }
        let target = DocumentA11yActionTarget {
            tile,
            session_identity,
            revision: projection.revision(),
            placement_generation,
            local_node: semantic.id,
            content_rect,
            actions: DocumentA11yActionTarget::from_actions(&semantic.actions),
        };
        let producer = DocumentProducer {
            window: accessibility.producer_window,
            tile,
            session: session_identity,
        };
        let mut envelope = Envelope::life(Address::new(producer, global_id), target);
        envelope.domain_ref = Some(tile);
        documents.insert(global_id, envelope);
        tree.nodes.push((global_id, node));
    }
}

pub(super) fn secondary_accessibility_projection(
    accessibility: &mut WorkspaceAccessibility,
    frisket: &FrisketSurface,
    workspace: &PeltWorkspace<Scene>,
) -> Result<WorkspaceA11yProjection, String> {
    let shell = frisket
        .accessibility_projection(accessibility.frisket_focus())
        .ok_or_else(|| "tearout Frisket has no completed retained layout".to_owned())?;
    let live_sessions = workspace
        .tree()
        .tiles()
        .into_iter()
        .filter_map(|tile| {
            let controller = workspace.controller(tile.id)?;
            Some((
                tile.id,
                DocumentA11ySession {
                    identity: controller.session_identity(),
                },
            ))
        })
        .collect::<HashMap<_, _>>();
    accessibility.retain_document_namespaces(&live_sessions);
    let shell_ids = shell
        .tree
        .nodes
        .iter()
        .map(|(id, _)| *id)
        .collect::<HashSet<_>>();
    let FrisketA11yProjection {
        mut tree,
        root,
        nodes,
        content_nodes,
    } = shell;
    let mut documents = HashMap::new();
    let frisket_routes = nodes
        .into_iter()
        .filter(|(id, _)| !accessibility.child_id_is_reserved(*id))
        .collect::<HashMap<_, _>>();
    for (tile, aperture) in content_nodes {
        let Some(controller) = workspace.controller(tile) else {
            continue;
        };
        let Some(projection) = controller.accessibility_projection() else {
            continue;
        };
        let Some(content_rect) = workspace.content_rect(tile) else {
            continue;
        };
        append_document_child(
            accessibility,
            &mut tree,
            &mut documents,
            &shell_ids,
            DocumentA11yChild {
                tile,
                session_identity: controller.session_identity(),
                placement_generation: workspace.pool().placement_generation(&tile).unwrap_or(0),
                aperture,
                projection,
                content_rect,
            },
        );
    }
    accessibility.clear_stale_document_focus(&documents);
    Ok(WorkspaceA11yProjection {
        tree,
        root,
        frisket_routes,
        documents,
    })
}

impl WorkspaceApp {
    pub(in crate::workspace_viewer) fn refresh_accessibility_content_regions(&mut self) {
        let regions = self
            .workspace
            .tree()
            .tiles()
            .into_iter()
            .map(|tile| {
                let description = match self
                    .workspace
                    .controller(tile.id)
                    .and_then(PeltController::accessibility_projection)
                {
                    Some(projection) => {
                        let support = projection.support();
                        let limitations = support.limitations().join(" ");
                        match support.capability() {
                            A11yCapability::Partial => format!(
                                "The engine composes partial accessibility into this workspace tree. {limitations}"
                            ),
                            A11yCapability::Full => {
                                "The engine composes its full semantic tree into this workspace tree."
                                    .to_owned()
                            },
                            A11yCapability::Opaque => {
                                "The engine supplied an opaque accessibility projection."
                                    .to_owned()
                            },
                        }
                    },
                    None => match self
                        .workspace
                        .controller(tile.id)
                        .map(PeltController::a11y_capability)
                    {
                    Some(A11yCapability::Opaque) => {
                        "The engine declares opaque accessibility. Pelt cannot inspect or compose this content's semantics.".to_owned()
                    },
                    Some(A11yCapability::Partial) => {
                        "The engine declares partial accessibility, but has not published a completed semantic projection.".to_owned()
                    },
                    Some(A11yCapability::Full) => {
                        "The engine declares a full semantic tree, but has not published a completed projection.".to_owned()
                    },
                    None => {
                        "Pelt has not received an accessibility declaration for this content.".to_owned()
                    },
                    },
                };
                FrisketContentA11y {
                    tile: tile.id,
                    label: format!("{} content", tile.title),
                    description,
                }
            })
            .collect::<Vec<_>>();
        self.frisket.set_content_accessibility(regions);
    }

    pub(in crate::workspace_viewer) fn layout_accessibility_shell(&mut self) -> Result<(), String> {
        self.refresh_chrome();
        self.refresh_accessibility_content_regions();
        let (width, height) = self.logical_size();
        let mut pane = self
            .frisket
            .frame(width, height)
            .map_err(|error| format!("could not lay out Frisket for accessibility: {error}"))?;
        self.workspace
            .set_content_rects(pane.content_rects.iter().copied());
        if self.config.chrome && self.chrome_model().diagnostic.is_some() {
            self.refresh_chrome();
            pane = self.frisket.frame(width, height).map_err(|error| {
                format!("could not lay out diagnostic Frisket for accessibility: {error}")
            })?;
            self.workspace
                .set_content_rects(pane.content_rects.iter().copied());
        }
        Ok(())
    }

    pub(in crate::workspace_viewer) fn document_accessibility_children(
        &self,
        shell: &FrisketA11yProjection,
    ) -> (HashMap<TileId, DocumentA11ySession>, Vec<DocumentA11yChild>) {
        let live_sessions = self
            .workspace
            .tree()
            .tiles()
            .into_iter()
            .filter_map(|tile| {
                let controller = self.workspace.controller(tile.id)?;
                Some((
                    tile.id,
                    DocumentA11ySession {
                        identity: controller.session_identity(),
                    },
                ))
            })
            .collect::<HashMap<_, _>>();
        let children = shell
            .content_nodes
            .iter()
            .filter_map(|(&tile, &aperture)| {
                let controller = self.workspace.controller(tile)?;
                let projection = controller.accessibility_projection()?;
                let content_rect = self.workspace.content_rect(tile)?;
                Some(DocumentA11yChild {
                    tile,
                    session_identity: controller.session_identity(),
                    placement_generation: self.workspace.pool().placement_generation(&tile)?,
                    aperture,
                    projection,
                    content_rect,
                })
            })
            .collect();
        (live_sessions, children)
    }

    pub(in crate::workspace_viewer) fn workspace_accessibility_projection(
        &mut self,
    ) -> Result<WorkspaceA11yProjection, String> {
        let frisket_focus = self.accessibility.frisket_focus().cloned();
        let shell = self
            .frisket
            .accessibility_projection(frisket_focus.as_ref())
            .ok_or_else(|| {
                "Frisket has no completed retained layout for accessibility".to_owned()
            })?;
        let (live_sessions, children) = self.document_accessibility_children(&shell);
        self.accessibility
            .retain_document_namespaces(&live_sessions);
        let shell_ids = shell
            .tree
            .nodes
            .iter()
            .map(|(id, _)| *id)
            .collect::<HashSet<_>>();
        let FrisketA11yProjection {
            mut tree,
            root,
            nodes,
            ..
        } = shell;
        let mut documents = HashMap::new();
        let frisket_routes = nodes
            .into_iter()
            .filter(|(id, _)| !self.accessibility.child_id_is_reserved(*id))
            .collect::<HashMap<_, _>>();

        for child in children {
            append_document_child(
                &mut self.accessibility,
                &mut tree,
                &mut documents,
                &shell_ids,
                child,
            );
        }
        self.accessibility.clear_stale_document_focus(&documents);
        Ok(WorkspaceA11yProjection {
            tree,
            root,
            frisket_routes,
            documents,
        })
    }

    pub(in crate::workspace_viewer) fn prepare_accessibility_tree(
        &mut self,
    ) -> Result<TreeUpdate, String> {
        self.layout_accessibility_shell()?;
        let projection = self.workspace_accessibility_projection()?;
        Ok(self
            .accessibility
            .prepare(projection, self.scale_factor as f64))
    }

    pub(in crate::workspace_viewer) fn install_accessibility_before_show(
        &mut self,
    ) -> Result<(), String> {
        self.layout_accessibility_shell()?;
        let Some(window) = self.window.clone() else {
            return Err("Pelt accessibility install needs its live window".to_owned());
        };
        let projection = self.workspace_accessibility_projection()?;
        let _ = self
            .accessibility
            .sync(window.as_ref(), projection, self.scale_factor as f64);
        if matches!(
            self.config.workspace_receipt,
            Some(
                WorkspaceReceipt::Accessibility
                    | WorkspaceReceipt::AccessibilityAddress
                    | WorkspaceReceipt::AccessibilityChildren
                    | WorkspaceReceipt::AccessibilityEdit
                    | WorkspaceReceipt::AccessibilityScroll
                    | WorkspaceReceipt::AccessibilityClick
                    | WorkspaceReceipt::AccessibilityInput
                    | WorkspaceReceipt::ReaderAccessibility,
            )
        ) && self.accessibility.status() != BridgeStatus::Installed
        {
            return Err(
                "Pelt accessibility receipt could not install the platform AccessKit bridge"
                    .to_owned(),
            );
        }
        Ok(())
    }

    pub(in crate::workspace_viewer) fn sync_accessibility(&mut self) -> bool {
        let Some(window) = self.window.clone() else {
            return false;
        };
        self.refresh_accessibility_content_regions();
        let Ok(projection) = self.workspace_accessibility_projection() else {
            return false;
        };
        self.accessibility
            .sync(window.as_ref(), projection, self.scale_factor as f64)
            .into_iter()
            .fold(false, |redraw, request| {
                self.apply_accessibility_request(request) || redraw
            })
    }

    pub(in crate::workspace_viewer) fn route_accessibility_pointer_click(
        &mut self,
        tile: TileId,
        session_identity: PeltSessionIdentity,
        content_rect: WorkspaceRect,
        x: f32,
        y: f32,
    ) -> bool {
        self.clear_chrome_address();
        self.clear_chrome_menu();
        self.clear_chrome_appearance();
        let pressed = self.workspace.input(SessionInput::PointerButton {
            x,
            y,
            button: SessionPointerButton::Primary,
            state: SessionButtonState::Pressed,
            modifiers: self.modifiers,
        });
        let mut redraw = pressed.redraw;
        let press_handled = pressed.handled;
        self.apply_effect(pressed);
        if !press_handled
            || self.workspace.document_session_identity(tile) != Some(session_identity)
            || self.workspace.content_rect(tile) != Some(content_rect)
        {
            return redraw;
        }
        let released = self.workspace.input(SessionInput::PointerButton {
            x,
            y,
            button: SessionPointerButton::Primary,
            state: SessionButtonState::Released,
            modifiers: self.modifiers,
        });
        redraw |= released.redraw;
        self.apply_effect(released);
        redraw
    }
}
