use super::*;
use accesskit::{Action, NodeId, Role, TreeId, TreeUpdate};
use genet_winit_host::A11yActionRequest;

#[derive(Default)]
struct Host {
    markdown: Option<bool>,
    prompt: bool,
    status: String,
    decisions: Vec<bool>,
    commands: Vec<SessionNavigationCommand>,
    inputs: Vec<SessionInput>,
    scrolls: Vec<SessionScrollKey>,
}

impl DocumentHost for Host {
    fn ready(&self) -> bool {
        !self.prompt
    }
    fn pending(&self) -> bool {
        false
    }
    fn poll(&mut self) -> bool {
        false
    }
    fn status(&self) -> &str {
        &self.status
    }
    fn trust_pending(&self) -> bool {
        self.prompt
    }
    fn decide_trust(&mut self, accept: bool) {
        self.decisions.push(accept);
        self.prompt = false;
    }
    fn controller(&self) -> Option<&PeltController<Scene>> {
        None
    }
    fn frame(&mut self, width: u32, height: u32) -> Scene {
        Scene::new(width, height)
    }
    fn input(&mut self, input: SessionInput) -> PeltHostEffect {
        self.inputs.push(input);
        PeltHostEffect {
            handled: true,
            ..Default::default()
        }
    }
    fn navigation(&mut self, command: SessionNavigationCommand) {
        self.commands.push(command);
    }
    fn scroll_by(&mut self, _dx: f32, _dy: f32) -> bool {
        true
    }
    fn scroll_for_key(&mut self, key: SessionScrollKey) -> bool {
        self.scrolls.push(key);
        true
    }
    fn markdown_enabled(&self) -> Option<bool> {
        self.markdown
    }
    fn toggle_markdown(&mut self) {
        self.markdown = self.markdown.map(|enabled| !enabled);
    }
}

fn key(key: SessionKey) -> SessionInput {
    SessionInput::Key {
        key,
        state: SessionButtonState::Pressed,
        modifiers: Default::default(),
        repeat: false,
    }
}

fn click(target_node: NodeId) -> A11yActionRequest {
    A11yActionRequest {
        action: Action::Click,
        target_node,
        target_tree: TreeId::ROOT,
        data: None,
    }
}

fn node(tree: &TreeUpdate, text: &str) -> Option<NodeId> {
    tree.nodes
        .iter()
        .find_map(|(id, node)| (node.label() == Some(text)).then_some(*id))
}

fn tree(viewer: &mut DocumentViewer<Host>) -> TreeUpdate {
    viewer
        .accessibility
        .tree(&viewer.host, &viewer.bar, viewer.focused, 1.5)
}

fn trust() -> DocumentViewer<Host> {
    let mut viewer = DocumentViewer::new(Host {
        prompt: true,
        status: format!(
            "Certificate changed for localhost. Fingerprint {}",
            "1A".repeat(32)
        ),
        ..Default::default()
    });
    viewer.frame(540, 320);
    viewer
}

#[test]
fn trust_needs_a_presented_identity_and_an_explicit_choice() {
    let mut viewer = trust();
    viewer.activate(Command::Accept);
    assert!(viewer.host.decisions.is_empty());
    viewer.shown_prompt = Some(viewer.host.status.clone());
    viewer.input(key(SessionKey::Enter));
    viewer.navigation(SessionNavigationCommand::Reload);
    assert!(!viewer.scroll_for_key(ViewerScrollKey::PageDown));
    assert!(viewer.host.inputs.is_empty());
    assert!(viewer.host.commands.is_empty());
    assert!(viewer.host.decisions.is_empty());
    viewer.input(key(SessionKey::Tab));
    assert_eq!(viewer.focused, Some(Command::Reject));
    viewer.input(key(SessionKey::Tab));
    assert_eq!(viewer.focused, Some(Command::Accept));
    viewer.input(key(SessionKey::Enter));
    assert_eq!(viewer.host.decisions, [true]);
}

#[test]
fn clipped_or_superseded_trust_prompts_cannot_be_accepted() {
    let mut viewer = trust();
    viewer.shown_prompt = Some(viewer.host.status.clone());
    let old_tree = tree(&mut viewer);
    let id = node(&old_tree, "Trust certificate").unwrap();
    viewer.host.status.push_str(" (new)");
    viewer.accessibility_request(click(id));
    assert!(viewer.host.decisions.is_empty());
    viewer.frame(540, 320);
    viewer.shown_prompt = Some(viewer.host.status.clone());
    let new_tree = tree(&mut viewer);
    assert_ne!(node(&new_tree, "Trust certificate"), Some(id));
    viewer.accessibility_request(click(id));
    assert!(viewer.host.decisions.is_empty());
    viewer.frame(120, 60);
    assert!(!viewer.bar.has(Command::Accept));
    viewer.activate(Command::Accept);
    assert!(viewer.host.decisions.is_empty());
    viewer.input(key(SessionKey::Escape));
    assert_eq!(viewer.host.decisions, [false]);
}

#[test]
fn pointer_and_accessibility_use_the_painted_controls() {
    let mut viewer = DocumentViewer::new(Host {
        markdown: Some(false),
        status: "Reader disabled for text/markdown".into(),
        ..Default::default()
    });
    let scene = viewer.frame(420, 300);
    assert_eq!(scene.viewport_height, 300);
    let tree = tree(&mut viewer);
    assert!(tree.nodes.iter().any(|(_, node)| {
        node.role() == Role::Status && node.label() == Some(viewer.host.status())
    }));
    viewer.accessibility_request(click(node(&tree, "Enable Markdown").unwrap()));
    assert_eq!(viewer.host.markdown, Some(true));
    let button = viewer
        .bar
        .buttons
        .iter()
        .find(|button| button.command == Command::Back)
        .unwrap();
    let [x0, y0, x1, y1] = button.bounds;
    for state in [SessionButtonState::Pressed, SessionButtonState::Released] {
        viewer.input(SessionInput::PointerButton {
            x: (x0 + x1) * 0.5,
            y: (y0 + y1) * 0.5,
            button: SessionPointerButton::Primary,
            modifiers: Default::default(),
            state,
        });
    }
    assert!(viewer.host.inputs.is_empty());
    assert_eq!(viewer.host.commands, [SessionNavigationCommand::Back]);
}

#[test]
fn link_focus_scroll_and_stop_work_without_a_markdown_reader() {
    let mut viewer = DocumentViewer::new(Host {
        status: "Transport unavailable for https".into(),
        ..Default::default()
    });
    viewer.frame(500, 320);
    assert!(!viewer.bar.has(Command::Markdown));
    assert!(node(&tree(&mut viewer), "Transport unavailable for https").is_some());
    viewer.input(key(SessionKey::Tab));
    assert_eq!(
        viewer.host.inputs,
        [SessionInput::FocusMove(SessionFocusDirection::Forward)]
    );
    assert!(viewer.scroll_for_key(ViewerScrollKey::PageDown));
    assert_eq!(viewer.host.scrolls, [SessionScrollKey::PageDown]);
    assert!(!viewer.scroll_at(8., 310., 0., 40.));
    assert!(viewer.scroll_at(8., 12., 0., 40.));
    viewer.input(key(SessionKey::Escape));
    assert_eq!(viewer.host.commands, [SessionNavigationCommand::Stop]);
}
