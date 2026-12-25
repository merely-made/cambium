use std::{cell::RefCell, rc::Rc};

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

use super::*;
use crate::{DomHandle, GenetAppRunner, Key, KeyEvent, NamedKey};

fn items() -> Vec<SelectionItem> {
    vec![
        SelectionItem::new("Overview").controls("panel-overview"),
        SelectionItem::new("History").disabled_because("History is still loading"),
        SelectionItem::new("Links").controls("panel-links"),
    ]
}

fn attr<'a>(dom: &'a ScriptedDom, node: NodeId, name: &str) -> Option<&'a str> {
    dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
}

fn find_attr(dom: &ScriptedDom, root: NodeId, name: &str, value: &str) -> Option<NodeId> {
    if attr(dom, root, name) == Some(value) {
        return Some(root);
    }
    dom.dom_children(root)
        .find_map(|child| find_attr(dom, child, name, value))
}

#[test]
fn manual_tabs_move_focus_before_selection() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |state: &SelectionState| tab_bar(state, &items(), TabActivation::Manual),
        SelectionState::single(0),
    );
    let first = find_attr(
        &dom.borrow(),
        runner.root(),
        "aria-controls",
        "panel-overview",
    )
    .expect("first tab");
    runner.set_focus(Some(first));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowRight)));
    assert_eq!(runner.state().active, 2, "disabled tab is skipped");
    assert_eq!(runner.state().selected, [0]);
    let links =
        find_attr(&dom.borrow(), runner.root(), "aria-controls", "panel-links").expect("links tab");
    assert_eq!(runner.focus(), Some(links));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)));
    assert_eq!(runner.state().selected, [2]);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Home)));
    assert_eq!(runner.state().active, 0);
    assert_eq!(
        runner.state().selected,
        [2],
        "manual tabs do not select on movement"
    );
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)));
    assert_eq!(runner.state().selected, [0]);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::End)));
    assert_eq!(runner.state().active, 2);
}

#[test]
fn segmented_arrows_move_and_select() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |state: &SelectionState| segmented_control(state, &items()),
        SelectionState::single(0),
    );
    let first =
        find_attr(&dom.borrow(), runner.root(), "aria-checked", "true").expect("checked segment");
    runner.set_focus(Some(first));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    assert_eq!(runner.state().active, 2);
    assert_eq!(runner.state().selected, [2]);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Home)));
    assert_eq!(runner.state().selected, [0]);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::End)));
    assert_eq!(runner.state().selected, [2]);
}

#[test]
fn filter_chip_navigation_does_not_toggle_until_activation() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |state: &SelectionState| filter_chips(state, &items()),
        SelectionState::multiple([0, 2]),
    );
    assert_eq!(attr(&dom.borrow(), runner.root(), "role"), Some("toolbar"));
    let first =
        find_attr(&dom.borrow(), runner.root(), "aria-pressed", "true").expect("first chip");
    runner.set_focus(Some(first));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::ArrowRight)));
    assert_eq!(runner.state().active, 2);
    assert_eq!(runner.state().selected, [0, 2]);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Space)));
    assert_eq!(runner.state().selected, [0]);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Home)));
    assert_eq!(runner.state().active, 0);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::End)));
    assert_eq!(runner.state().active, 2);
    let disabled = find_attr(
        &dom.borrow(),
        runner.root(),
        "aria-description",
        "History is still loading",
    )
    .expect("disabled reason");
    assert_eq!(attr(&dom.borrow(), disabled, "aria-disabled"), Some("true"));
}
