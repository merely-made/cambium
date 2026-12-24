use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;

use super::*;
use crate::{AnyView, GenetElement, el};

type V = Box<dyn AnyView<i32, (), GenetCtx, GenetElement>>;
fn lens(label: &'static str) -> impl FnMut(&i32) -> V {
    move |n: &i32| Box::new(el::<_, i32, ()>("div", format!("{label}:{n}")))
}

#[test]
fn forest_projections_share_one_document_as_window_root_siblings() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner: GenetMultiRunner<i32, _, V, ()> = GenetMultiRunner::new(0);
    let a = runner.push_forest_projection(dom.clone(), lens("A"));
    let b = runner.push_forest_projection(dom.clone(), lens("B"));

    let d = dom.borrow();
    let doc = d.document();
    let root_a = runner.window_root(a).unwrap();
    let root_b = runner.window_root(b).unwrap();
    assert_ne!(root_a, root_b, "distinct window-roots");
    let children: Vec<_> = d.dom_children(doc).collect();
    assert!(children.contains(&root_a) && children.contains(&root_b));
    assert_eq!(
        children.len(),
        2,
        "exactly the two window-roots under the doc"
    );
    assert!(d.all_with_class(doc, WINDOW_ROOT_CLASS).len() == 2);
    assert!(
        d.dom_children(root_a).next().is_some(),
        "A built content under A's root"
    );
    assert!(
        d.dom_children(root_b).next().is_some(),
        "B built content under B's root"
    );
}

#[test]
fn n_doms_projections_keep_their_own_document_root() {
    let dom_a: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let dom_b: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner: GenetMultiRunner<i32, _, V, ()> = GenetMultiRunner::new(0);
    let a = runner.push_projection(dom_a.clone(), lens("A"));
    let _b = runner.push_projection(dom_b.clone(), lens("B"));
    assert_eq!(runner.window_root(a), Some(dom_a.borrow().document()));
}

#[test]
fn one_update_refreshes_every_forest_window() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner: GenetMultiRunner<i32, _, V, ()> = GenetMultiRunner::new(0);
    let a = runner.push_forest_projection(dom.clone(), lens("A"));
    let b = runner.push_forest_projection(dom.clone(), lens("B"));
    runner.update(|n| *n = 7);
    let d = dom.borrow();
    let text_under = |root: NodeId| -> String {
        let mut out = String::new();
        let mut stack: Vec<NodeId> = d.dom_children(root).collect();
        while let Some(n) = stack.pop() {
            if let Some(t) = d.text(n) {
                out.push_str(t);
            }
            stack.extend(d.dom_children(n));
        }
        out
    };
    assert!(text_under(runner.window_root(a).unwrap()).contains("A:7"));
    assert!(text_under(runner.window_root(b).unwrap()).contains("B:7"));
}
