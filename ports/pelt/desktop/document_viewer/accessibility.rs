use std::collections::HashMap;
use std::sync::Arc;

use accesskit::{Action, Affine, Live, Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate};
use document_session_api::a11y::accesskit_node;
use genet_winit_host::{A11yActionRequest, AccessKitBridge};
use inker::{
    DocumentA11yAction, DocumentA11yActionRequest, DocumentA11yNodeId, SessionButtonState,
    SessionInput, SessionPointerButton,
};
use pelt_core::PeltSessionIdentity;
use winit::window::Window;

use super::{Bar, Command, DocumentHost, DocumentViewer};

const ROOT: NodeId = NodeId(1);
const STATUS: NodeId = NodeId(2);

#[derive(Default)]
pub(super) struct Accessibility {
    bridge: Option<AccessKitBridge>,
    next: u64,
    buttons: Vec<(NodeId, Command)>,
    prompt: Option<String>,
    document: Option<(PeltSessionIdentity, u64)>,
    ids: HashMap<DocumentA11yNodeId, NodeId>,
}

impl Accessibility {
    pub(super) fn focus(&mut self, focused: bool) {
        if let Some(bridge) = &mut self.bridge {
            bridge.update_window_focus(focused);
        }
    }

    pub(super) fn drain(&mut self) -> Vec<A11yActionRequest> {
        self.bridge
            .as_mut()
            .map(AccessKitBridge::drain_actions)
            .unwrap_or_default()
    }

    pub(super) fn publish(
        &mut self,
        window: &Arc<dyn Window>,
        host: &impl DocumentHost,
        bar: &Bar,
        focused: Option<Command>,
    ) {
        let update = self.tree(host, bar, focused, window.scale_factor());
        if let Some(bridge) = &mut self.bridge {
            bridge.update_window_bounds(window.as_ref());
            bridge.update(update);
            return;
        }
        let weak = Arc::downgrade(window);
        let mut bridge = AccessKitBridge::new(move || {
            if let Some(window) = weak.upgrade() {
                window.request_redraw();
            }
        });
        if let Err(error) = bridge.install(window.as_ref(), update) {
            eprintln!("[pelt] could not install the accessibility adapter: {error}");
        } else {
            self.bridge = Some(bridge);
        }
    }

    fn next_id(&mut self) -> NodeId {
        self.next += 1;
        NodeId(STATUS.0 + self.next)
    }

    pub(super) fn tree(
        &mut self,
        host: &impl DocumentHost,
        bar: &Bar,
        focused: Option<Command>,
        scale: f64,
    ) -> TreeUpdate {
        let mut root = Node::new(Role::Window);
        root.set_transform(Affine::scale(scale));
        root.set_label("Pelt");
        let mut status = Node::new(Role::Status);
        status.set_label(bar.status.as_str());
        status.set_live(if host.trust_pending() {
            Live::Assertive
        } else {
            Live::Polite
        });
        let mut tree = TreeUpdate {
            nodes: vec![(STATUS, status)],
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: ROOT,
        };
        let prompt = host.trust_pending().then(|| host.status().to_owned());
        if self.prompt != prompt {
            self.buttons.clear();
            self.prompt = prompt;
        }
        let old = std::mem::take(&mut self.buttons);
        let mut children = vec![STATUS];
        for button in &bar.buttons {
            let id = old
                .iter()
                .find(|(_, cmd)| *cmd == button.command)
                .map_or_else(|| self.next_id(), |(id, _)| *id);
            self.buttons.push((id, button.command));
            let mut node = Node::new(Role::Button);
            node.set_label(button.name);
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
            let [x0, y0, x1, y1] = button.bounds.map(f64::from);
            node.set_bounds(Rect::new(x0, y0, x1, y1));
            if Some(button.command) == focused {
                tree.focus = id;
            }
            children.push(id);
            tree.nodes.push((id, node));
        }
        if !host.trust_pending()
            && let Some(controller) = host.controller()
            && let Some(projection) = controller.accessibility_projection()
        {
            let identity = controller.session_identity();
            if self.document.map(|(session, _)| session) != Some(identity) {
                self.ids.clear();
            }
            self.document = Some((identity, projection.revision()));
            let old_ids = std::mem::take(&mut self.ids);
            for node in projection.nodes() {
                let id = old_ids
                    .get(&node.id)
                    .copied()
                    .unwrap_or_else(|| self.next_id());
                self.ids.insert(node.id, id);
            }
            if let Some(child) = self.ids.get(&projection.root()) {
                children.push(*child);
                for node in projection.nodes() {
                    let global = self.ids[&node.id];
                    let access = accesskit_node(node, |local| self.ids.get(&local).copied());
                    if focused.is_none() && node.state.focused {
                        tree.focus = global;
                    }
                    tree.nodes.push((global, access));
                }
            }
        } else {
            self.document = None;
            self.ids.clear();
        }
        root.set_children(children);
        tree.nodes.push((ROOT, root));
        tree
    }
}

impl<H: DocumentHost> DocumentViewer<H> {
    pub(super) fn accessibility_request(&mut self, request: A11yActionRequest) {
        if request.target_tree != TreeId::ROOT {
            return;
        }
        if let Some(&(_, command)) = self
            .accessibility
            .buttons
            .iter()
            .find(|(global, _)| *global == request.target_node)
        {
            match request.action {
                Action::Click => self.activate(command),
                Action::Focus => self.focused = Some(command),
                _ => {},
            }
            return;
        }
        if self.host.trust_pending() {
            return;
        }
        let Some((session, revision)) = self.accessibility.document else {
            return;
        };
        let Some(controller) = self.host.controller() else {
            return;
        };
        if controller.session_identity() != session {
            return;
        }
        let Some(projection) = controller.accessibility_projection() else {
            return;
        };
        let Some((&target, _)) = self
            .accessibility
            .ids
            .iter()
            .find(|(_, global)| **global == request.target_node)
        else {
            return;
        };
        let action = match request.action {
            Action::Focus => DocumentA11yAction::Focus,
            Action::Click => DocumentA11yAction::Click,
            Action::ScrollIntoView => DocumentA11yAction::ScrollIntoView,
            _ => return,
        };
        if revision != projection.revision()
            || !projection.node(target).is_some_and(|node| {
                !node.state.disabled && !node.state.hidden && node.actions.contains(&action)
            })
        {
            return;
        }
        self.focused = None;
        if action != DocumentA11yAction::Click {
            self.host.accessibility_action(&DocumentA11yActionRequest {
                revision,
                target,
                action,
                data: None,
            });
            return;
        }
        let Some(hit) = controller.accessibility_click_target(target) else {
            return;
        };
        if hit.revision != revision || hit.point.y >= self.bar.top {
            return;
        }
        for state in [SessionButtonState::Pressed, SessionButtonState::Released] {
            if self.host.trust_pending()
                || self.host.controller().map(|c| c.session_identity()) != Some(session)
            {
                break;
            }
            self.host.input(SessionInput::PointerButton {
                button: SessionPointerButton::Primary,
                state,
                x: hit.point.x,
                y: hit.point.y,
                modifiers: Default::default(),
            });
        }
    }
}
