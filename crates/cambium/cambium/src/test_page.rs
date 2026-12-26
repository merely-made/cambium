//! A page with one view, for tests that find controls by role and name and use them as a person
//! does.
use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

use crate::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, Key, KeyEvent, Modifiers, NamedKey,
    PointerClick,
};

pub(crate) type PageView<State> = Box<dyn AnyView<State, (), GenetCtx, GenetElement>>;
type Runner<State> = GenetAppRunner<State, fn(&State) -> PageView<State>, PageView<State>, ()>;

pub(crate) struct Page<State: 'static> {
    pub runner: Runner<State>,
}

impl<State> Page<State> {
    pub fn new(state: State, view: fn(&State) -> PageView<State>) -> Self {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        Self {
            runner: GenetAppRunner::new(dom, view, state),
        }
    }

    pub fn state(&self) -> &State {
        self.runner.state()
    }

    /// Everything in a part of the page, in the order of the page.
    pub fn within(&self, node: NodeId) -> Vec<NodeId> {
        fn add(dom: &ScriptedDom, node: NodeId, found: &mut Vec<NodeId>) {
            found.push(node);
            for child in dom.dom_children(node) {
                add(dom, child, found);
            }
        }
        let mut found = Vec::new();
        add(&self.runner.dom().borrow(), node, &mut found);
        found
    }

    pub fn attr(&self, node: NodeId, name: &str) -> Option<String> {
        let dom = self.runner.dom();
        let dom = dom.borrow();
        dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
            .map(str::to_owned)
    }

    pub fn text(&self, node: NodeId) -> String {
        let nodes = self.within(node);
        let dom = self.runner.dom();
        let dom = dom.borrow();
        nodes.iter().filter_map(|&node| dom.text(node)).collect()
    }

    /// What an attribute points at, by its ids.
    pub fn named_by(&self, node: NodeId, attribute: &str) -> Vec<NodeId> {
        let ids = self.attr(node, attribute).unwrap_or_default();
        let nodes = self.within(self.runner.root());
        ids.split_ascii_whitespace()
            .map(|id| {
                let mut named = nodes.iter().copied();
                named
                    .find(|&node| self.attr(node, "id").as_deref() == Some(id))
                    .unwrap_or_else(|| panic!("{attribute} points at {id}, which is not there"))
            })
            .collect()
    }

    pub fn role(&self, node: NodeId) -> Option<String> {
        self.attr(node, "role").or_else(|| {
            let dom = self.runner.dom();
            let dom = dom.borrow();
            let role = match &*dom.element_name(node)?.local {
                "a" => "link",
                "button" => "button",
                "h1" | "h2" | "h3" => "heading",
                _ => return None,
            };
            Some(role.to_owned())
        })
    }

    /// What a control is called: by its label, by what labels it, or by what stands in it.
    pub fn name(&self, node: NodeId) -> String {
        if let Some(label) = self.attr(node, "aria-label") {
            return label;
        }
        let labels = self.named_by(node, "aria-labelledby");
        if labels.is_empty() {
            return self.text(node);
        }
        let labels: Vec<_> = labels.iter().map(|&label| self.text(label)).collect();
        labels.join(" ")
    }

    pub fn description(&self, node: NodeId) -> String {
        let notes = self.named_by(node, "aria-describedby");
        let notes = notes.iter().map(|&note| self.text(note));
        notes
            .chain(self.attr(node, "aria-description"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn all(&self, role: &str) -> Vec<NodeId> {
        let mut nodes = self.within(self.runner.root());
        nodes.retain(|&node| self.role(node).as_deref() == Some(role));
        nodes
    }

    pub fn the(&self, role: &str) -> NodeId {
        let found = self.all(role);
        assert_eq!(found.len(), 1, "one {role} in the page");
        found[0]
    }

    pub fn find(&self, role: &str, name: &str) -> NodeId {
        let there = self.all(role);
        let names: Vec<_> = there.iter().map(|&node| self.name(node)).collect();
        let at = names.iter().position(|there| there == name);
        there[at.unwrap_or_else(|| panic!("{role} {name:?} among {names:?}"))]
    }

    pub fn click(&mut self, node: NodeId) {
        self.runner
            .dispatch_click(node, PointerClick::at((1.0, 1.0)));
    }

    pub fn focus(&mut self, node: NodeId) {
        self.runner.set_focus(Some(node));
        assert_eq!(self.runner.focus(), Some(node), "it takes the focus");
    }

    /// Presses a key, and answers whether anything took it for itself.
    pub fn key(&mut self, event: KeyEvent) -> bool {
        self.runner.dispatch_key(event);
        self.runner.default_prevented()
    }

    pub fn press(&mut self, key: NamedKey) -> bool {
        self.key(KeyEvent::new(Key::Named(key)))
    }

    pub fn press_with(&mut self, key: NamedKey, mods: Modifiers) -> bool {
        self.key(KeyEvent::with_mods(Key::Named(key), mods))
    }

    pub fn type_in(&mut self, text: &str) {
        for letter in text.chars() {
            self.key(KeyEvent::new(Key::Character(letter.to_string())));
        }
    }
}
