use std::collections::HashMap;

use accesskit::{Action, ActionData, Affine, NodeId as A11yNodeId, TreeUpdate};
use cambium_rootstock::{ProducedAction, ProducerRegistry};
use genet_scripted_dom::NodeId;
use genet_winit_host::AccessKitBridge;
use layout_dom_api::LayoutDom;
use sprigging::LeafRegistry;
use winit::window::Window;

mod action_drain;
mod action_map;
mod bootstrap;
mod forest_namespace;
mod forest_publisher;
mod forest_replay;
pub mod guest;
#[cfg(test)]
mod namespace_tests;
mod native_addresses;
mod native_queue;
mod publication;
#[cfg(test)]
mod publication_tests;
mod remap;
mod retained_sync;
#[cfg(test)]
mod routing_tests;
mod synchronization;
mod text_positions;
#[cfg(test)]
mod text_tests;

pub use forest_publisher::ForestPublisher;
pub use genet_winit_host::BridgeStatus;
pub use native_queue::{ActionQueue, QueuedAction};

pub use cambium_rootstock::{A11yAction, A11yRequest, A11yTarget, Accessibility};
use cambium_rootstock::{
    A11yAdapterState, A11yPublication, A11yPublicationOutcome, A11yPublicationRefusal,
    A11yPublicationSkip, A11ySync,
};

impl Accessibility for A11yHost {
    fn prepare_native_window(&mut self) {
        self.bootstrap_native_window();
    }

    fn adapter_state(&self) -> A11yAdapterState {
        self.adapter_state()
    }

    fn drain_actions(&mut self, owner: &cambium_rootstock::A11yOwner) -> Option<Vec<A11yRequest>> {
        Some(self.drain_native_actions(owner))
    }

    fn sync(
        &mut self,
        owner: &cambium_rootstock::A11yOwner,
        dom: &cambium_rootstock::WindowDom<'_>,
        layout: &cambium_rootstock::OwnedLayout,
        leaves: &LeafRegistry<u64>,
        producers: &ProducerRegistry,
        focus: Option<u64>,
        layout_scale: f64,
    ) -> A11ySync {
        self.sync_inner(owner, dom, layout, leaves, producers, focus, layout_scale)
    }

    fn wants_tree(&self) -> bool {
        self.window.is_none() || self.bridge.activation_epoch() > 0
    }

    fn consumes_changes(&self) -> bool {
        true
    }

    fn set_window_focus(&mut self, focused: bool) {
        self.bridge.update_window_focus(focused);
    }

    fn window_moved(&mut self) {
        if let Some(window) = self.window.as_ref() {
            self.bridge.update_window_bounds(window.as_ref());
        }
    }

    fn sync_composed(
        &mut self,
        owner: &cambium_rootstock::A11yOwner,
        dom: &cambium_rootstock::WindowDom<'_>,
        composed: cambium_rootstock::ComposedSemantics<'_>,
        layout_scale: f64,
    ) -> A11ySync {
        self.sync_composed_inner(owner, dom, composed, layout_scale)
    }
}

pub struct A11yHost {
    window: Option<std::sync::Arc<dyn Window>>,
    bridge: AccessKitBridge,
    installed: bool,
    auto_show: bool,
    requests: HashMap<A11yNodeId, A11yRequest>,
    envelopes: HashMap<A11yNodeId, cambium_rootstock::SemanticEnvelope>,
    namespace: publication::NativeIds,
    native: Option<retained_sync::NativeTree>,
}

impl A11yHost {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            window: None,
            bridge: AccessKitBridge::new(wake),
            installed: false,
            auto_show: true,
            requests: HashMap::new(),
            envelopes: HashMap::new(),
            namespace: publication::NativeIds::default(),
            native: None,
        }
    }

    pub fn status(&self) -> BridgeStatus {
        self.bridge.status()
    }

    pub fn published_envelopes(&self) -> &HashMap<A11yNodeId, cambium_rootstock::SemanticEnvelope> {
        &self.envelopes
    }

    fn adapter_state(&self) -> A11yAdapterState {
        if self.window.is_none() {
            return A11yAdapterState::Detached;
        }
        match self.bridge.status() {
            BridgeStatus::Installed => A11yAdapterState::Installed,
            BridgeStatus::Unavailable => A11yAdapterState::Unavailable,
        }
    }

    pub fn attach(&mut self, window: std::sync::Arc<dyn Window>) -> Result<(), String> {
        attach_window(&mut self.window, window)
    }

    pub fn map_request(&self, request: &accesskit::ActionRequest) -> Option<A11yRequest> {
        self.map_parts(
            request.action,
            request.data.clone(),
            request.target_tree,
            request.target_node,
        )
    }

    fn map_parts(
        &self,
        action: Action,
        data: Option<ActionData>,
        tree: accesskit::TreeId,
        target: A11yNodeId,
    ) -> Option<A11yRequest> {
        if tree != accesskit::TreeId::ROOT {
            return None;
        }
        let mut request = self.requests.get(&target)?.clone();
        let native = self.native.as_ref();
        request.action = match (action, data) {
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(selection))) => {
                A11yAction::SetTextSelection(native?.selection(target, selection)?)
            },
            (action, data) if native.is_some_and(|native| native.is_run(target)) => {
                let action = action_map::action_of(action, data)?;
                native?.scroll_to_run(target, action)?
            },
            (action, data) => action_map::action_of(action, data)?,
        };
        Some(request)
    }
}

fn attach_window<W: ?Sized>(
    current: &mut Option<std::sync::Arc<W>>,
    requested: std::sync::Arc<W>,
) -> Result<(), String> {
    if let Some(window) = current {
        if !std::sync::Arc::ptr_eq(window, &requested) {
            return Err(
                "accessibility host already owns another window; create a fresh host".into(),
            );
        }
    } else {
        *current = Some(requested);
    }
    Ok(())
}

pub fn project_tree<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    layout: &cambium_rootstock::OwnedLayout,
    leaves: &LeafRegistry<u64>,
    producers: &ProducerRegistry,
    focus: Option<u64>,
) -> (TreeUpdate, HashMap<A11yNodeId, NodeId>) {
    let (tree, nodes, _) = project_tree_with_actions(dom, layout, leaves, producers, focus);
    (tree, nodes)
}

pub fn project_tree_with_actions<D: LayoutDom<NodeId = NodeId>>(
    dom: &D,
    layout: &cambium_rootstock::OwnedLayout,
    leaves: &LeafRegistry<u64>,
    producers: &ProducerRegistry,
    focus: Option<u64>,
) -> (
    TreeUpdate,
    HashMap<A11yNodeId, NodeId>,
    HashMap<A11yNodeId, ProducedAction>,
) {
    let projection = cambium_rootstock::project_semantics(dom, layout, leaves, producers, focus);
    (
        projection.tree,
        projection.dom_targets,
        projection.produced_targets,
    )
}

pub fn scale_tree_to_window<D: LayoutDom<NodeId = NodeId>>(
    tree: &mut TreeUpdate,
    dom: &D,
    layout_scale: f64,
) {
    let root = A11yNodeId(dom.opaque_id(dom.document()));
    if let Some((_, node)) = tree.nodes.iter_mut().find(|(id, _)| *id == root) {
        synchronization::scale_root(node, layout_scale);
    }
}

#[cfg(test)]
mod dpi_tests {
    use cambium_rootstock::{OwnedLayout, ProducerRegistry};
    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::LayoutDomMut;
    use sprigging::LeafRegistry;
    use std::collections::HashMap;

    use super::*;
    use accesskit::{ActionRequest, Node, Rect, Role, TreeId, TreeInfo};

    fn absolute_bounds(tree: &TreeUpdate, id: A11yNodeId) -> Option<Rect> {
        let parent = |child: A11yNodeId| {
            tree.nodes
                .iter()
                .find(|(_, node)| node.children().contains(&child))
                .map(|(id, _)| *id)
        };
        let node = |id: A11yNodeId| tree.nodes.iter().find(|(n, _)| *n == id).map(|(_, n)| n);
        let bounds = node(id)?.bounds()?;
        let (mut x, mut y, mut at) = (0.0, 0.0, Some(id));
        while let Some(current) = at.and_then(node) {
            if let Some(transform) = current.transform() {
                let [_, _, _, _, dx, dy] = transform.as_coeffs();
                x += dx;
                y += dy;
            }
            at = at.and_then(parent);
        }
        Some(Rect::new(
            bounds.x0 + x,
            bounds.y0 + y,
            bounds.x1 + x,
            bounds.y1 + y,
        ))
    }
    use cambium_rootstock::{ProducerRole, ProducerSemantics};
    use layout_dom_api::{LocalName, Namespace, NodeKind};

    #[test]
    fn tree_root_carries_the_window_scale() {
        let dom = ScriptedDom::new();
        let root = A11yNodeId(dom.opaque_id(dom.document()));
        let mut tree = TreeUpdate {
            nodes: vec![(root, Node::new(Role::Window))],
            tree: Some(TreeInfo::new(root)),
            tree_id: TreeId::ROOT,
            focus: root,
        };
        scale_tree_to_window(&mut tree, &dom, 1.25);
        let (_, node) = tree.nodes.iter().find(|(id, _)| *id == root).unwrap();
        assert_eq!(node.transform(), Some(&Affine::scale(1.25)));
    }

    #[test]
    fn numeric_set_value_maps_only_finite_numeric_data() {
        let dom = ScriptedDom::new();
        let node = dom.document();
        let target = A11yNodeId(44);
        let mut host = A11yHost::new(|| {});
        host.requests
            .insert(target, A11yRequest::node(A11yAction::Focus, node));
        let request = |data| ActionRequest {
            action: Action::SetValue,
            target_tree: TreeId::ROOT,
            target_node: target,
            data,
        };
        assert_eq!(
            host.map_request(&request(Some(ActionData::NumericValue(2.5)))),
            Some(A11yRequest::node(A11yAction::SetValue(2.5), node)),
        );
        assert_eq!(host.map_request(&request(None)), None);
        assert_eq!(
            host.map_request(&request(Some(ActionData::NumericValue(f64::NAN)))),
            None,
        );
    }

    #[test]
    fn lifetime_tests_foreign_tree_ids_cannot_alias_host_dom_or_producer_targets() {
        let dom = ScriptedDom::new();
        let node = dom.document();
        let mut host = A11yHost::new(|| {});
        host.requests
            .insert(A11yNodeId(44), A11yRequest::node(A11yAction::Focus, node));
        let produced = ProducedAction {
            slot: 7,
            key: 40,
            id: "pin".into(),
        };
        host.requests.insert(
            A11yNodeId(45),
            A11yRequest::produced(A11yAction::Focus, produced.clone()),
        );
        for (target, expected) in [
            (44, A11yRequest::node(A11yAction::Click, node)),
            (45, A11yRequest::produced(A11yAction::Click, produced)),
        ] {
            let mut request = ActionRequest {
                action: Action::Click,
                target_tree: TreeId(accesskit::Uuid::from_u128(77)),
                target_node: A11yNodeId(target),
                data: None,
            };
            assert_eq!(host.map_request(&request), None);
            request.target_tree = TreeId::ROOT;
            assert_eq!(host.map_request(&request), Some(expected));
        }
    }

    #[test]
    fn committed_text_projects_as_an_editable_textbox_value() {
        let mut dom = ScriptedDom::new();
        let root = dom.document();
        dom.set_inner_html(
            root,
            "<div aria-label=\"Notes\" role=\"textbox\" aria-multiline=\"true\" data-cambium-text-value=\"Café 👩🏽‍🚀\nSecond line\" style=\"width:240px;height:40px\">Café 👩🏽‍🚀<span> ghost</span><span>preedit</span><span>│</span></div><div aria-label=\"Title\" role=\"textbox\" data-cambium-text-value=\"Résumé 🇫🇷\" style=\"width:240px;height:32px\">Résumé 🇫🇷<span>ghost</span></div><div role=\"button\" data-cambium-text-value=\"not a field\">Button</div>",
        );
        let mut pending = vec![dom.document()];
        let mut field_dom = None;
        while let Some(node) = pending.pop() {
            if dom.attribute(node, &Namespace::default(), &LocalName::from("aria-label"))
                == Some("Notes")
            {
                field_dom = Some(node);
                break;
            }
            pending.extend(dom.dom_children(node));
        }
        let field_dom = field_dom.expect("the fixture has its app textbox");
        let focus = dom.opaque_id(field_dom);
        let drawn_children: Vec<_> = dom.dom_children(field_dom).collect();
        let drawn_descendants: Vec<_> = drawn_children
            .iter()
            .flat_map(|child| {
                let mut pending = vec![*child];
                let mut ids = Vec::new();
                while let Some(node) = pending.pop() {
                    ids.push(A11yNodeId(dom.opaque_id(node)));
                    pending.extend(dom.dom_children(node));
                }
                ids
            })
            .collect();
        let layout = OwnedLayout::new(&dom, &[""], 320.0, 180.0, &[], &HashMap::new());
        let mut leaves = LeafRegistry::new();
        let (tree, action_map, _) = project_tree_with_actions(
            &dom,
            &layout,
            &mut leaves,
            &mut ProducerRegistry::new(),
            Some(focus),
        );
        let field = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::MultilineTextInput)
            .map(|(_, node)| node)
            .expect("the field has multiline textbox semantics");
        assert_eq!(field.value(), Some("Café 👩🏽‍🚀\nSecond line"));
        assert_eq!(field.label(), Some("Notes"));
        assert!(!field.is_read_only(), "text fields remain editable");
        assert!(field.children().is_empty(), "app textboxes are leaves");
        assert_eq!(tree.focus, A11yNodeId(focus), "focus stays on the textbox");
        assert!(drawn_children.len() >= 4, "painting DOM remains intact");
        assert!(
            drawn_descendants
                .iter()
                .all(|id| !action_map.contains_key(id))
        );
        let title = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Title"))
            .map(|(_, node)| node)
            .expect("the single-line app field is projected");
        assert_eq!(title.role(), Role::TextInput);
        assert_eq!(title.value(), Some("Résumé 🇫🇷"));
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Button)
            .map(|(_, node)| node)
            .expect("the non-field marker preserves its button role");
        assert_eq!(button.value(), None);
    }

    #[test]
    fn focus_inside_a_nested_marked_textbox_resolves_to_the_surviving_outer_leaf() {
        let mut dom = ScriptedDom::new();
        let root = dom.document();
        dom.set_inner_html(
            root,
            "<div id=\"outer\" aria-label=\"Outer\" role=\"textbox\" data-cambium-text-value=\"outer value\" style=\"display:block;width:240px;height:60px\"><div id=\"inner\" aria-label=\"Inner\" role=\"textbox\" data-cambium-text-value=\"inner value\" style=\"display:block;width:200px;height:32px\"><span id=\"focused-child\">preedit</span></div></div>",
        );
        let find_id = |wanted: &str| {
            let mut pending = vec![dom.document()];
            while let Some(node) = pending.pop() {
                if dom.attribute(node, &Namespace::default(), &LocalName::from("id"))
                    == Some(wanted)
                {
                    return node;
                }
                pending.extend(dom.dom_children(node));
            }
            panic!("missing fixture node with id {wanted}");
        };
        let outer = find_id("outer");
        let inner = find_id("inner");
        let focused_child = find_id("focused-child");
        let outer_id = A11yNodeId(dom.opaque_id(outer));
        let inner_id = A11yNodeId(dom.opaque_id(inner));
        let focused_opaque = dom.opaque_id(focused_child);
        let focused_id = A11yNodeId(focused_opaque);
        let outer_drawn_children: Vec<_> = dom.dom_children(outer).collect();
        let layout = OwnedLayout::new(&dom, &[""], 320.0, 180.0, &[], &HashMap::new());
        let mut leaves = LeafRegistry::new();
        let (tree, action_map, _) = project_tree_with_actions(
            &dom,
            &layout,
            &mut leaves,
            &mut ProducerRegistry::new(),
            Some(focused_opaque),
        );

        let outer_node = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == outer_id)
            .map(|(_, node)| node)
            .expect("the outer textbox survives");
        assert_eq!(outer_node.value(), Some("outer value"));
        assert!(outer_node.children().is_empty());
        assert_eq!(tree.focus, outer_id);
        assert!(!tree.nodes.iter().any(|(id, _)| *id == inner_id));
        assert!(action_map.contains_key(&outer_id));
        assert!(!action_map.contains_key(&inner_id));
        assert!(!action_map.contains_key(&focused_id));
        assert_eq!(
            dom.dom_children(outer).collect::<Vec<_>>(),
            outer_drawn_children,
            "accessibility pruning leaves drawing DOM intact"
        );
    }

    #[test]
    fn a_producers_children_reach_the_tree() {
        use cambium_rootstock::{
            ProducedTexture, ProducerAction, ProducerContext, ProducerNode, ProducerRegistry,
            TextureProducer,
        };
        use std::cell::RefCell;
        use std::rc::Rc;
        struct Board(Rc<RefCell<Vec<(u64, String)>>>);
        impl TextureProducer for Board {
            fn render(&mut self, _: &ProducerContext<'_>) -> Option<ProducedTexture> {
                None
            }
            fn semantics(&self) -> Option<ProducerSemantics> {
                Some(ProducerSemantics {
                    role: Some(ProducerRole::List),
                    name: Some("Remote board".into()),
                    children: vec![
                        ProducerNode {
                            domain_ref: None,
                            key: 40,
                            role: ProducerRole::ListItem,
                            name: "Card 0".into(),
                            rect: [24.0, 24.0, 120.0, 80.0],
                            actions: vec![ProducerAction {
                                id: "pin".into(),
                                label: "Pin".into(),
                                description: "Hold this card".into(),
                            }],
                        },
                        ProducerNode {
                            domain_ref: None,
                            key: 41,
                            role: ProducerRole::ListItem,
                            name: "Card 1".into(),
                            rect: [164.0, 24.0, 120.0, 80.0],
                            actions: Vec::new(),
                        },
                    ],
                })
            }
            fn act(&mut self, key: u64, id: &str) -> bool {
                self.0.borrow_mut().push((key, id.to_string()));
                key == 40 && id == "pin"
            }
        }
        let mut dom = ScriptedDom::new();
        let root = dom.document();
        dom.set_inner_html(root, "<custom-leaf key='1' style='position:absolute;left:10px;top:100px;width:990px;height:600px;padding:7px;border:5px solid black'></custom-leaf>");
        let layout = OwnedLayout::new(&dom, &[""], 1200.0, 900.0, &[], &HashMap::new());
        let slot_node = {
            let mut pending = vec![root];
            loop {
                let node = pending.pop().expect("the fixture has a producer slot");
                if dom.attribute(node, &Namespace::default(), &LocalName::from("key")) == Some("1")
                {
                    break node;
                }
                pending.extend(dom.flat_children(node));
            }
        };
        let slot = A11yNodeId(dom.opaque_id(slot_node));
        let acted = Rc::new(RefCell::new(Vec::new()));
        let mut producers = ProducerRegistry::new();
        producers.register(1, Board(acted.clone()), &[]).unwrap();
        let (tree, _, produced_map) = project_tree_with_actions(
            &dom,
            &layout,
            &mut LeafRegistry::new(),
            &mut producers,
            None,
        );

        let (_, board) = tree.nodes.iter().find(|(id, _)| *id == slot).unwrap();
        assert_eq!(board.role(), Role::List);
        assert_eq!(board.label(), Some("Remote board"));
        assert_eq!(board.children().len(), 2);
        let card = |id: A11yNodeId| tree.nodes.iter().find(|(n, _)| *n == id).unwrap().1.clone();
        let first = card(board.children()[0]);
        assert_eq!(first.role(), Role::ListItem);
        assert_eq!(first.label(), Some("Card 0"));
        assert_eq!(
            absolute_bounds(&tree, board.children()[0]),
            Some(Rect {
                x0: 46.0,
                y0: 136.0,
                x1: 166.0,
                y1: 216.0
            }),
            "placed where it is drawn, inside the slot's border and padding"
        );
        assert_eq!(card(board.children()[1]).label(), Some("Card 1"));
        assert!(
            card(board.children()[1]).children().is_empty(),
            "no actions, no buttons"
        );

        assert_eq!(first.children().len(), 1);
        let pin_id = first.children()[0];
        let pin = card(pin_id);
        assert_eq!(pin.role(), Role::Button);
        assert_eq!(pin.label(), Some("Pin"));
        assert_eq!(pin.description(), Some("Hold this card"));
        assert!(pin.supports_action(Action::Click));
        assert_eq!(
            absolute_bounds(&tree, pin_id),
            absolute_bounds(&tree, board.children()[0])
        );

        let mut host = A11yHost::new(|| {});
        host.requests = produced_map
            .into_iter()
            .map(|(id, action)| (id, A11yRequest::produced(A11yAction::Focus, action)))
            .collect();
        let click = |target_node| ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node,
            data: None,
        };
        let request = host.map_request(&click(pin_id)).expect("the button routes");
        let produced = ProducedAction {
            slot: 1,
            key: 40,
            id: "pin".into(),
        };
        assert_eq!(
            request,
            A11yRequest::produced(A11yAction::Click, produced.clone())
        );
        assert!(producers.act(&produced), "the producer carried it out");
        assert_eq!(acted.borrow().as_slice(), &[(40, "pin".to_string())]);
        assert_eq!(host.map_request(&click(board.children()[0])), None);
        assert!(!producers.act(&ProducedAction {
            slot: 9,
            ..produced
        }));
        assert_eq!(producers.semantics(2), None);
    }
    #[test]
    fn native_projection_uses_shared_bounds_and_disabled_numeric_policy() {
        use layout_dom_api::{LayoutDom as _, LocalName, Namespace};
        let mut dom = ScriptedDom::new();
        let root = dom.document();
        dom.set_inner_html(root, "<button aria-label='Off' disabled data-cambium-set-value='true' style='display:block;width:80px;height:30px'>Off</button><button aria-label='On' data-cambium-set-value='true' style='display:block;width:80px;height:30px'>On</button><div style='height:600px'></div>");
        let layout = OwnedLayout::new(&dom, &[""], 320.0, 200.0, &[], &HashMap::new());
        let projection = cambium_rootstock::document_projection(&dom, &layout, None);
        let (tree, map, _) = project_tree_with_actions(
            &dom,
            &layout,
            &mut LeafRegistry::new(),
            &mut ProducerRegistry::new(),
            None,
        );
        for semantic in projection.nodes() {
            let (_, native) = tree
                .nodes
                .iter()
                .find(|(id, _)| id.0 == semantic.id.get())
                .unwrap();
            if let Some(bounds) = semantic.bounds {
                let native = absolute_bounds(&tree, A11yNodeId(semantic.id.get())).unwrap();
                assert_eq!(
                    (native.x0, native.y0, native.width(), native.height()),
                    (
                        f64::from(bounds.x),
                        f64::from(bounds.y),
                        f64::from(bounds.width),
                        f64::from(bounds.height)
                    )
                );
            }
            assert_eq!(
                native.supports_action(Action::SetValue),
                semantic
                    .actions
                    .contains(&document_session_api::DocumentA11yAction::SetValue)
            );
        }
        let disabled = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Off"))
            .unwrap();
        assert!(!disabled.1.supports_action(Action::SetValue));
        assert!(map.values().all(|node| dom.attribute(
            *node,
            &Namespace::default(),
            &LocalName::from("aria-hidden")
        ) != Some("true")));
    }
    #[test]
    fn native_routes_and_shared_overrides_follow_the_supplier_flat_tree() {
        use layout_dom_api::{LayoutDom as _, ShadowRootInit};
        let mut dom = ScriptedDom::new();
        let document = dom.document();
        dom.set_inner_html(
            document,
            "<main style='display:block;width:100px;height:100px'></main>",
        );
        let host = dom
            .dom_children(document)
            .find(|node| dom.kind(*node) == NodeKind::Element)
            .unwrap();
        let shadow = dom.attach_shadow_unchecked(host, ShadowRootInit::default(), false);
        dom.set_inner_html(shadow, "<button aria-label='Shadow' data-cambium-set-value='true' style='display:block;width:80px;height:30px'>Shadow</button>");
        let button = dom
            .dom_children(shadow)
            .find(|node| dom.kind(*node) == NodeKind::Element)
            .unwrap();
        let opaque = dom.opaque_id(button);
        let layout = OwnedLayout::new(&dom, &[""], 320.0, 200.0, &[], &HashMap::new());
        let projection = cambium_rootstock::document_projection(&dom, &layout, Some(opaque));
        let semantic = projection
            .nodes()
            .iter()
            .find(|node| node.id.get() == opaque)
            .expect("shadow button projects");
        assert!(semantic.state.focused);
        assert!(
            semantic
                .actions
                .contains(&document_session_api::DocumentA11yAction::SetValue)
        );
        let (tree, map, _) = project_tree_with_actions(
            &dom,
            &layout,
            &mut LeafRegistry::new(),
            &mut ProducerRegistry::new(),
            Some(opaque),
        );
        assert_eq!(map.get(&A11yNodeId(opaque)), Some(&button));
        assert_eq!(tree.focus, A11yNodeId(opaque));
    }
    #[test]
    fn flat_tree_tests_native_action_map_contains_only_the_assigned_producer() {
        use cambium_rootstock::{
            ProducedTexture, ProducerAction, ProducerContext, ProducerNode, TextureProducer,
        };
        use layout_dom_api::ShadowRootInit;
        struct Board;
        impl TextureProducer for Board {
            fn render(&mut self, _: &ProducerContext<'_>) -> Option<ProducedTexture> {
                None
            }
            fn semantics(&self) -> Option<ProducerSemantics> {
                Some(ProducerSemantics {
                    role: Some(ProducerRole::Group),
                    name: Some("Slotted board".into()),
                    children: vec![ProducerNode {
                        domain_ref: None,
                        key: 40,
                        role: ProducerRole::ListItem,
                        name: "Card".into(),
                        rect: [0.0, 0.0, 8.0, 6.0],
                        actions: vec![ProducerAction {
                            id: "pin".into(),
                            label: "Pin".into(),
                            description: "Keep card".into(),
                        }],
                    }],
                })
            }
            fn act(&mut self, key: u64, id: &str) -> bool {
                key == 40 && id == "pin"
            }
        }
        let mut dom = ScriptedDom::new();
        let root = dom.document();
        dom.set_inner_html(root,"<section><custom-leaf id='active' key='7' slot='scene' style='display:block;width:8px;height:6px'></custom-leaf><custom-leaf id='decoy' key='7'></custom-leaf></section>");
        let host = dom
            .dom_children(root)
            .find(|node| dom.kind(*node) == NodeKind::Element)
            .unwrap();
        let leaf = dom
            .dom_children(host)
            .find(|node| {
                dom.attribute(*node, &Namespace::default(), &LocalName::from("id"))
                    == Some("active")
            })
            .unwrap();
        let decoy = dom
            .dom_children(host)
            .find(|node| {
                dom.attribute(*node, &Namespace::default(), &LocalName::from("id")) == Some("decoy")
            })
            .unwrap();
        let shadow = dom.attach_shadow_unchecked(host, ShadowRootInit::default(), false);
        dom.set_inner_html(shadow,"<slot name='scene'><custom-leaf key='7' style='display:block;width:8px;height:6px'></custom-leaf></slot>");
        let layout = OwnedLayout::new(&dom, &[""], 160.0, 120.0, &[], &HashMap::new());
        let mut producers = ProducerRegistry::new();
        producers.register(7, Board, &[]).unwrap();
        let (_, map, produced) = project_tree_with_actions(
            &dom,
            &layout,
            &mut LeafRegistry::new(),
            &mut producers,
            None,
        );
        assert_eq!(map.get(&A11yNodeId(dom.opaque_id(leaf))), Some(&leaf));
        assert!(!map.contains_key(&A11yNodeId(dom.opaque_id(decoy))));
        assert_eq!(produced.len(), 1);
        let (&button, target) = produced.iter().next().unwrap();
        let expected = target.clone();
        let mut host = A11yHost::new(|| {});
        host.requests = produced
            .into_iter()
            .map(|(id, action)| (id, A11yRequest::produced(A11yAction::Focus, action)))
            .collect();
        let request = host
            .map_request(&ActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: button,
                data: None,
            })
            .unwrap();
        assert_eq!(
            request,
            A11yRequest::produced(A11yAction::Click, expected.clone())
        );
        assert!(producers.act(&expected));
    }

    #[test]
    fn identity_tests_native_tree_omits_ambiguous_producer_action_routes() {
        use cambium_rootstock::{
            ProducedTexture, ProducerAction, ProducerContext, ProducerNode, TextureProducer,
        };
        struct Board(ProducerSemantics);
        impl TextureProducer for Board {
            fn render(&mut self, _: &ProducerContext<'_>) -> Option<ProducedTexture> {
                None
            }
            fn semantics(&self) -> Option<ProducerSemantics> {
                Some(self.0.clone())
            }
        }
        let mut dom = ScriptedDom::new();
        let root = dom.document();
        dom.set_inner_html(
            root,
            "<custom-leaf key='7' style='display:block;width:80px;height:30px'></custom-leaf>",
        );
        let layout = OwnedLayout::new(&dom, &[""], 160.0, 120.0, &[], &HashMap::new());
        let action = ProducerAction {
            id: "pin".into(),
            label: "Pin".into(),
            description: "Keep card".into(),
        };
        let child = ProducerNode {
            domain_ref: None,
            key: 40,
            role: ProducerRole::ListItem,
            name: "Card".into(),
            rect: [0.0, 0.0, 10.0, 10.0],
            actions: vec![action.clone(), action],
        };
        let mut producers = ProducerRegistry::new();
        producers
            .register(
                7,
                Board(ProducerSemantics {
                    children: vec![child],
                    ..Default::default()
                }),
                &[],
            )
            .unwrap();
        let (tree, _, produced) = project_tree_with_actions(
            &dom,
            &layout,
            &mut LeafRegistry::new(),
            &mut producers,
            None,
        );
        assert!(produced.is_empty());
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Pin"))
        );
        let ids: std::collections::HashSet<_> = tree.nodes.iter().map(|(id, _)| id).collect();
        assert_eq!(ids.len(), tree.nodes.len());
    }
}
