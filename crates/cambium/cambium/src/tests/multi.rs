use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, NodeKind};

use crate::{DomHandle, El, GenetMultiRunner, OnClick, PointerClick, el, on_click};

struct Counter {
    count: u32,
}

fn bump(state: &mut Counter, _click: PointerClick) {
    state.count += 1;
}

type ClickView = OnClick<El<String, Counter, ()>, Counter, (), fn(&mut Counter, PointerClick)>;

fn click_view(state: &Counter) -> ClickView {
    on_click(
        el::<_, Counter, ()>("div", state.count.to_string()),
        bump as fn(&mut Counter, PointerClick),
    )
}

fn fresh_dom() -> DomHandle {
    Rc::new(RefCell::new(ScriptedDom::new()))
}

fn text_of(dom: &DomHandle, root: NodeId) -> String {
    let dom = dom.borrow();
    dom.dom_children(root)
        .find(|&c| dom.kind(c) == NodeKind::Text)
        .and_then(|c| dom.text(c).map(str::to_string))
        .unwrap_or_default()
}

#[test]
fn one_update_projects_into_every_window() {
    let mut runner = GenetMultiRunner::<_, _, _, ()>::new(Counter { count: 0 });
    let (dom_a, dom_b) = (fresh_dom(), fresh_dom());
    let a = runner.push_projection(dom_a.clone(), click_view);
    let b = runner.push_projection(dom_b.clone(), click_view);
    let (root_a, root_b) = (runner.root(a).unwrap(), runner.root(b).unwrap());
    assert_eq!(text_of(&dom_a, root_a), "0");
    assert_eq!(text_of(&dom_b, root_b), "0");

    runner.update(|s| s.count += 1);

    assert_eq!(text_of(&dom_a, root_a), "1");
    assert_eq!(text_of(&dom_b, root_b), "1");
}

#[test]
fn update_local_rebuilds_only_that_projection() {
    let mut runner = GenetMultiRunner::<_, _, _, ()>::new(Counter { count: 0 });
    let (dom_a, dom_b) = (fresh_dom(), fresh_dom());
    let a = runner.push_projection(dom_a.clone(), click_view);
    let b = runner.push_projection(dom_b.clone(), click_view);
    let (root_a, root_b) = (runner.root(a).unwrap(), runner.root(b).unwrap());

    runner.update_local(a, |s| s.count += 1);

    assert_eq!(runner.state().count, 1, "the one state changed");
    assert_eq!(text_of(&dom_a, root_a), "1", "the named window rebuilt");
    assert_eq!(
        text_of(&dom_b, root_b),
        "0",
        "the other window was not rebuilt"
    );
}

#[test]
fn dispatch_in_one_window_updates_the_others() {
    let mut runner = GenetMultiRunner::<_, _, _, ()>::new(Counter { count: 0 });
    let (dom_a, dom_b) = (fresh_dom(), fresh_dom());
    let a = runner.push_projection(dom_a.clone(), click_view);
    let b = runner.push_projection(dom_b.clone(), click_view);
    let (root_a, root_b) = (runner.root(a).unwrap(), runner.root(b).unwrap());

    runner.dispatch_click(a, root_a, PointerClick::at((0.0, 0.0)));

    assert_eq!(runner.state().count, 1);
    assert_eq!(text_of(&dom_a, root_a), "1");
    assert_eq!(text_of(&dom_b, root_b), "1", "the other window sees it too");
}

#[test]
fn focus_is_per_window() {
    let mut runner = GenetMultiRunner::<_, _, _, ()>::new(Counter { count: 0 });
    let a = runner.push_projection(fresh_dom(), click_view);
    let b = runner.push_projection(fresh_dom(), click_view);
    let root_a = runner.root(a).unwrap();

    runner.set_focus(a, Some(root_a));
    assert_eq!(runner.focus(a), Some(root_a));
    assert_eq!(runner.focus(b), None, "window B's focus is its own");
}

#[test]
fn remove_projection_tears_down_its_tree_only() {
    let mut runner = GenetMultiRunner::<_, _, _, ()>::new(Counter { count: 0 });
    let (dom_a, dom_b) = (fresh_dom(), fresh_dom());
    let a = runner.push_projection(dom_a.clone(), click_view);
    let b = runner.push_projection(dom_b.clone(), click_view);
    let root_a = runner.root(a).unwrap();
    let root_b = runner.root(b).unwrap();

    runner.remove_projection(a);

    assert_eq!(runner.projection_count(), 1);
    {
        let dom = dom_a.borrow();
        assert!(
            dom.dom_children(dom.document()).next().is_none(),
            "window A's document is empty after teardown"
        );
    }
    runner.update(|s| s.count += 5);
    assert_eq!(text_of(&dom_b, root_b), "5", "window B lives on");
    assert!(runner.root(a).is_none());
    assert_eq!(
        runner.dispatch_click(a, root_a, PointerClick::at((0.0, 0.0))),
        vec![]
    );
}
