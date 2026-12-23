use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::*;
use crate::retained_sync::NativeTree;
use cambium_rootstock::{
    A11yDispatch, A11yOwner, A11yRejection, ComposedSemantics, Host, HostHooks, HostOptions,
    HostState, HostWake, OwnedLayout, Runner, WindowDom,
};
use genet_winit_host::A11yActionRequest;

#[path = "../../cambium-genet-web-host/examples/actions_page/page.rs"]
mod page;
use page::{Board, Child, DIAL, ROWS, SHEET};

type Logic = fn(&Board) -> Child;

pub(super) struct Published {
    pub host: A11yHost,
    pub queue: Vec<A11yActionRequest>,
    /// What a platform adapter would have been given, oldest first.
    pub updates: Vec<TreeUpdate>,
}

impl Published {
    pub fn new() -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            host: A11yHost::new(|| {}),
            queue: Vec::new(),
            updates: Vec::new(),
        }))
    }

    pub fn tree(&self) -> &TreeUpdate {
        &self.host.native.as_ref().expect("published").tree
    }
}

/// The native adapter without the window it needs to install itself.
pub(super) struct Windowless(pub Rc<RefCell<Published>>);

impl Accessibility for Windowless {
    fn adapter_state(&self) -> A11yAdapterState {
        A11yAdapterState::Installed
    }

    fn drain_actions(&mut self, owner: &A11yOwner) -> Option<Vec<A11yRequest>> {
        let mut native = self.0.borrow_mut();
        let queue = std::mem::take(&mut native.queue);
        Some(native.host.resolve_native_actions(owner, queue))
    }

    fn sync(
        &mut self,
        _: &A11yOwner,
        _: &WindowDom<'_>,
        _: &OwnedLayout,
        _: &LeafRegistry<u64>,
        _: &ProducerRegistry,
        _: Option<u64>,
        _: f64,
    ) -> A11ySync {
        unreachable!("it takes composed trees")
    }

    fn consumes_changes(&self) -> bool {
        true
    }

    fn sync_composed(
        &mut self,
        owner: &A11yOwner,
        dom: &WindowDom<'_>,
        composed: ComposedSemantics<'_>,
        scale: f64,
    ) -> A11ySync {
        let mut published = self.0.borrow_mut();
        let host = &mut published.host;
        let base = host.native.as_ref().map(|native| native.sequence);
        let candidate = composed
            .changes
            .filter(|_| base == Some(composed.base))
            .and_then(|changes| host.candidate(owner, dom, composed, changes, scale));
        let update = match candidate {
            Some(candidate) => host.apply(candidate, composed.sequence),
            None => {
                let projection = composed.projection;
                let (leaves, producers) = (composed.leaves, composed.producers);
                let bindings = projection
                    .publication_envelopes(owner, dom, leaves, producers)
                    .unwrap();
                let next = host
                    .namespace
                    .prepare(projection.tree.clone(), bindings)
                    .unwrap();
                let tree = next.tree.clone();
                host.native = Some(NativeTree::new(next.tree, composed.sequence, scale));
                (host.namespace, host.requests, host.envelopes) =
                    (next.namespace, next.requests, next.envelopes);
                tree
            },
        };
        let nodes = update.nodes.len();
        published.updates.push(update);
        A11ySync {
            requests: Vec::new(),
            publication: A11yPublication {
                adapter: A11yAdapterState::Installed,
                outcome: A11yPublicationOutcome::Submitted {
                    nodes,
                    contribution_issues: 0,
                },
            },
        }
    }
}

struct Window {
    host: Host<Board, Logic, Child>,
    native: Rc<RefCell<Published>>,
}

impl Window {
    fn open() -> Self {
        let native = Published::new();
        let mut s = HostState::new();
        let dom = Rc::new(RefCell::new(genet_scripted_dom::ScriptedDom::new()));
        s.shared.sheet = SHEET.into();
        s.runner = Some(Runner::new(dom, page::page as Logic, Board::default()));
        s.shared.leaves.insert(DIAL, Box::new(page::dial()));
        s.a11y = Some(Box::new(Windowless(native.clone())));
        let wake = HostWake::new(s.wake_pending.clone(), Arc::new(|| {}));
        let mut host = Host::new(HostOptions::default(), None, HostHooks::inert(), s, wake);
        host.set_surface_size(800.0, 700.0);
        host.relayout(800.0, 700.0);
        host.sync_a11y();
        Self { host, native }
    }

    fn find(&self, name: &str) -> Option<(A11yNodeId, accesskit::Node)> {
        let native = self.native.borrow();
        let named = |node: &accesskit::Node| node.label() == Some(name);
        let nodes = &native.tree().nodes;
        nodes.iter().find(|(_, n)| named(n)).cloned()
    }

    fn ask(&mut self, name: &str, action: Action, data: Option<ActionData>) -> A11yDispatch {
        let (target_node, _) = self.find(name).expect("the target is published");
        self.native.borrow_mut().queue.push(A11yActionRequest {
            action,
            data,
            target_tree: accesskit::TreeId::ROOT,
            target_node,
        });
        let mut reported = self.host.drain_a11y_actions();
        self.host.relayout(800.0, 700.0);
        self.host.sync_a11y();
        assert_eq!(reported.len(), 1, "{name}: {action:?}");
        reported.remove(0)
    }

    fn board(&self) -> &Board {
        self.host.s.runner.as_ref().unwrap().state()
    }

    fn said(&self) -> Vec<&str> {
        self.board().said.iter().map(String::as_str).collect()
    }
}

type Row = (
    &'static str,
    Action,
    Option<ActionData>,
    A11yDispatch,
    Option<&'static str>,
);

#[test]
fn every_native_request_reaches_one_handler_and_says_what_happened() {
    use A11yDispatch::{Handled, Unchanged, Unhandled};
    let number = |value| Some(ActionData::NumericValue(value));
    let text = |value: &str| Some(ActionData::Value(value.into()));
    let mut window = Window::open();
    let rows: Vec<Row> = vec![
        ("Save", Action::Click, None, Handled, Some("save clicked")),
        ("Copies", Action::Focus, None, Handled, None),
        ("Copies", Action::Focus, None, Unchanged, None),
        (
            "Copies",
            Action::Increment,
            None,
            Handled,
            Some("copies 1 by step"),
        ),
        (
            "Copies",
            Action::Decrement,
            None,
            Handled,
            Some("copies 0 by step"),
        ),
        (
            "Details",
            Action::Expand,
            None,
            Handled,
            Some("details open"),
        ),
        ("Details", Action::Expand, None, Unchanged, None),
        (
            "Details",
            Action::Collapse,
            None,
            Handled,
            Some("details closed"),
        ),
        (
            "Details",
            Action::Click,
            None,
            Handled,
            Some("details clicked"),
        ),
        ("Branch", Action::Expand, None, Handled, Some("branch open")),
        (
            "Branch",
            Action::Collapse,
            None,
            Handled,
            Some("branch closed"),
        ),
        (
            "Gain",
            Action::SetValue,
            number(0.5),
            Handled,
            Some("gain Commit 0.50"),
        ),
        (
            "File",
            Action::ShowContextMenu,
            None,
            Handled,
            Some("menu at 100,12"),
        ),
        ("Row 30", Action::ScrollIntoView, None, Handled, None),
        ("Row 30", Action::ScrollIntoView, None, Unchanged, None),
        ("Name", Action::SetValue, text("hi"), Handled, None),
        (
            "Name",
            Action::ReplaceSelectedText,
            text("ya"),
            Handled,
            None,
        ),
        ("Name", Action::Click, None, Handled, None),
        ("Name", Action::Click, None, Unchanged, None),
        ("Copies", Action::Click, None, Unhandled, None),
        ("Gain", Action::Focus, None, Handled, None),
        ("File", Action::Focus, None, Handled, None),
    ];
    for (name, action, data, reported, said) in rows {
        let before = window.said().len();
        assert_eq!(
            window.ask(name, action, data),
            reported,
            "{name}: {action:?}"
        );
        let heard: Vec<_> = window.said().split_off(before);
        assert_eq!(heard, Vec::from_iter(said), "{name}: {action:?}");
    }
    assert_eq!(window.board().name.text(), "hiya");
    let (_, name) = window.find("Name").unwrap();
    assert_eq!(name.value(), Some("hiya"));
}

#[test]
fn a_control_that_is_disabled_or_behind_something_refuses_a_native_request() {
    let mut window = Window::open();
    assert_eq!(
        window.ask("Locked", Action::Click, None),
        A11yDispatch::Rejected(A11yRejection::Disabled)
    );
    assert!(window.find("Behind").is_none());
    assert!(window.find(&format!("Row {ROWS}")).is_some());
    assert!(window.said().is_empty());
}
