use super::*;

impl A11yHost {
    pub(super) fn sync_inner(
        &mut self,
        owner: &cambium_rootstock::A11yOwner,
        dom: &cambium_rootstock::WindowDom<'_>,
        layout: &cambium_rootstock::OwnedLayout,
        leaves: &LeafRegistry<u64>,
        producers: &ProducerRegistry,
        focus: Option<u64>,
        layout_scale: f64,
    ) -> A11ySync {
        let (window, requests) = match self.sync_prelude(owner) {
            Ok(ready) => ready,
            Err(sync) => return sync,
        };
        let projection =
            cambium_rootstock::project_semantics(dom, layout, leaves, producers, focus);
        let bindings = projection.publication_envelopes(owner, dom, leaves, producers);
        let issues = projection.producer_issues.len();
        let publish = Publish {
            window: &window,
            requests,
            contribution_issues: issues,
            layout_scale,
            retain: None,
        };
        self.publish_whole(publish, projection.tree, bindings)
    }

    pub(super) fn sync_prelude(
        &mut self,
        owner: &cambium_rootstock::A11yOwner,
    ) -> Result<(std::sync::Arc<dyn Window>, Vec<A11yRequest>), A11ySync> {
        if !owner.is_live() {
            self.bridge.drain_actions();
            self.clear_publication();
            return Err(A11ySync {
                requests: Vec::new(),
                publication: A11yPublication::skipped(
                    self.adapter_state(),
                    A11yPublicationSkip::OwnerEnded,
                ),
            });
        }
        let Some(window) = self.window.clone() else {
            return Err(A11ySync {
                requests: Vec::new(),
                publication: A11yPublication::skipped(
                    A11yAdapterState::Detached,
                    A11yPublicationSkip::NoWindow,
                ),
            });
        };
        let requests = self.drain_native_actions(owner);
        Ok((window, requests))
    }

    pub(super) fn clear_publication(&mut self) {
        self.requests.clear();
        self.envelopes.clear();
        self.namespace.clear();
        self.native = None;
    }

    pub(super) fn publish_whole(
        &mut self,
        publish: Publish<'_>,
        mut tree: TreeUpdate,
        bindings: Result<
            cambium_rootstock::SemanticPublication,
            cambium_rootstock::PublicationIssue,
        >,
    ) -> A11ySync {
        let Publish {
            window,
            requests,
            contribution_issues,
            layout_scale,
            retain,
        } = publish;
        if let Some((_, node)) = tree
            .tree
            .as_ref()
            .map(|info| info.root)
            .and_then(|root| tree.nodes.iter_mut().find(|(id, _)| *id == root))
        {
            scale_root(node, layout_scale);
        }
        let publication = bindings
            .map_err(|issue| {
                (
                    A11yPublicationRefusal::InvalidBindings,
                    format!("{issue:?}"),
                )
            })
            .and_then(|bindings| {
                self.namespace
                    .prepare(tree, bindings)
                    .map_err(|issue| (A11yPublicationRefusal::InvalidTree, format!("{issue:?}")))
            });
        let publication::Prepared {
            tree,
            namespace,
            requests: next,
            envelopes,
        } = match publication {
            Ok(candidate) => candidate,
            Err((reason, issue)) => {
                self.clear_publication();
                eprintln!("[cambium-winit] accessibility publication refused: {issue}");
                self.show_if_requested(window.as_ref());
                return A11ySync {
                    requests,
                    publication: A11yPublication::refused(self.adapter_state(), reason),
                };
            },
        };
        let node_count = tree.nodes.len();
        let native = retain.map(|sequence| {
            crate::retained_sync::NativeTree::new(tree.clone(), sequence, layout_scale)
        });
        let mut outcome = A11yPublicationOutcome::Submitted {
            nodes: node_count,
            contribution_issues,
        };
        if !self.installed {
            match crate::forest_publisher::install_native(&mut self.bridge, window.as_ref(), tree) {
                Ok(()) => {
                    self.installed = true;
                    self.requests = next;
                    self.envelopes = envelopes;
                    self.namespace = namespace;
                    self.native = native;
                    eprintln!(
                        "[cambium-winit] accessibility {:?}, {node_count} nodes projected",
                        self.bridge.status()
                    );
                },
                Err(e) => {
                    self.clear_publication();
                    outcome = A11yPublicationOutcome::Refused {
                        reason: A11yPublicationRefusal::AdapterInstall,
                    };
                    eprintln!("[cambium-winit] accessibility install failed: {e}");
                },
            }
            self.show_if_requested(window.as_ref());
        } else if let Err(error) = crate::forest_publisher::submit_root(&mut self.bridge, tree) {
            self.clear_publication();
            outcome = A11yPublicationOutcome::Refused {
                reason: A11yPublicationRefusal::InvalidTree,
            };
            eprintln!("[cambium-winit] accessibility publication refused: {error}");
        } else {
            self.requests = next;
            self.envelopes = envelopes;
            self.namespace = namespace;
            self.native = native;
        }
        A11ySync {
            requests,
            publication: A11yPublication {
                adapter: self.adapter_state(),
                outcome,
            },
        }
    }
}

pub(super) struct Publish<'a> {
    pub window: &'a std::sync::Arc<dyn Window>,
    pub requests: Vec<A11yRequest>,
    pub contribution_issues: usize,
    pub layout_scale: f64,
    pub retain: Option<u64>,
}

pub(super) fn scale_root(node: &mut accesskit::Node, layout_scale: f64) {
    let own = node.transform().copied().unwrap_or(Affine::IDENTITY);
    node.set_transform(Affine::scale(layout_scale) * own);
}
