use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{DomMutation, LayoutDom, LayoutDomMut, Namespace, NodeKind};
use meristem::{MessageCtx, MessageResult, View};

use crate::{DomHandle, El, GenetCtx, GenetElement, el};

fn element_child_names(dom: &ScriptedDom, node: NodeId) -> Vec<String> {
    dom.dom_children(node)
        .filter(|&c| dom.kind(c) == NodeKind::Element)
        .map(|c| dom.element_name(c).unwrap().local.to_string())
        .collect()
}

fn child_summary(dom: &ScriptedDom, node: NodeId) -> Vec<String> {
    dom.dom_children(node)
        .map(|c| match dom.kind(c) {
            NodeKind::Element => format!("<{}>", dom.element_name(c).unwrap().local),
            NodeKind::Text => format!("#text:{}", dom.text(c).unwrap_or("")),
            other => format!("{other:?}"),
        })
        .collect()
}

fn attr<'a>(dom: &'a ScriptedDom, node: NodeId, name: &str) -> Option<&'a str> {
    dom.attribute(node, &Namespace::from(""), &name.into())
}

fn count_inserted(muts: &[DomMutation<NodeId>]) -> usize {
    muts.iter()
        .filter(|m| matches!(m, DomMutation::Inserted { .. }))
        .count()
}

fn count_removed(muts: &[DomMutation<NodeId>]) -> usize {
    muts.iter()
        .filter(|m| matches!(m, DomMutation::Removed { .. }))
        .count()
}

fn drain(dom: &DomHandle) -> Vec<DomMutation<NodeId>> {
    let mut out = Vec::new();
    dom.borrow_mut().drain_mutations(&mut out);
    out
}

type TestView = El<
    (
        El<&'static str, (), ()>,
        Option<El<&'static str, (), ()>>,
        El<&'static str, (), ()>,
    ),
    (),
    (),
>;

fn app_logic(with_middle: bool, attr_on: bool) -> TestView {
    let middle = with_middle.then(|| el::<_, (), ()>("b", "B"));
    let view = el::<_, (), ()>(
        "div",
        (el::<_, (), ()>("a", "A"), middle, el::<_, (), ()>("c", "C")),
    );
    if attr_on {
        view.attr("id", "root").attr("class", "panel")
    } else {
        view
    }
}

struct Harness {
    dom: DomHandle,
    ctx: GenetCtx,
    root_el: GenetElement,
    view: TestView,
    view_state: <TestView as View<(), (), GenetCtx>>::ViewState,
}

impl Harness {
    fn build(with_middle: bool, attr_on: bool) -> Self {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut ctx = GenetCtx::new(dom.clone());
        let view = app_logic(with_middle, attr_on);
        let (root_el, view_state) = view.build(&mut ctx, &mut ());
        let doc_root = dom.borrow().document();
        dom.borrow_mut().insert_before(doc_root, root_el.node, None);
        Self {
            dom,
            ctx,
            root_el,
            view,
            view_state,
        }
    }

    fn root(&self) -> NodeId {
        self.root_el.node
    }

    fn rebuild(&mut self, with_middle: bool, attr_on: bool) {
        let next = app_logic(with_middle, attr_on);
        let mut node = self.root_el.node;
        let mut_ref = crate::GenetElementMut {
            node: &mut node,
            dom: self.dom.clone(),
            parent: None,
        };
        next.rebuild(
            &self.view,
            &mut self.view_state,
            &mut self.ctx,
            mut_ref,
            &mut (),
        );
        self.root_el.node = node;
        self.view = next;
    }
}

#[test]
fn initial_tree_lands_in_dom() {
    let h = Harness::build(false, false);
    let dom = h.dom.borrow();
    let root = h.root();

    assert_eq!(dom.kind(root), NodeKind::Element);
    assert_eq!(dom.element_name(root).unwrap().local.to_string(), "div");
    assert_eq!(element_child_names(&dom, root), vec!["a", "c"]);

    let a = dom.dom_children(root).next().unwrap();
    assert_eq!(child_summary(&dom, a), vec!["#text:A".to_string()]);
}

#[test]
fn initial_tree_records_inserts() {
    let h = Harness::build(false, false);
    let muts = drain(&h.dom);
    assert_eq!(count_inserted(&muts), 5, "muts: {muts:?}");
    assert_eq!(count_removed(&muts), 0);
}

#[test]
fn middle_insert_orders_and_records() {
    let mut h = Harness::build(false, false);
    let _ = drain(&h.dom);

    h.rebuild(true, false);

    let dom = h.dom.borrow();
    let root = h.root();
    assert_eq!(
        element_child_names(&dom, root),
        vec!["a", "b", "c"],
        "middle <b> must land between <a> and <c>"
    );
    drop(dom);

    let muts = drain(&h.dom);
    assert_eq!(count_inserted(&muts), 2, "muts: {muts:?}");
    assert_eq!(count_removed(&muts), 0, "muts: {muts:?}");
    let root = h.root();
    assert!(
        muts.iter().any(|m| matches!(
            m,
            DomMutation::Inserted { parent, .. } if *parent == root
        )),
        "expected an Inserted under root: {muts:?}"
    );
}

#[test]
fn middle_delete_orders_and_records() {
    let mut h = Harness::build(true, false);
    assert_eq!(
        element_child_names(&h.dom.borrow(), h.root()),
        vec!["a", "b", "c"]
    );
    let _ = drain(&h.dom);

    h.rebuild(false, false);

    let dom = h.dom.borrow();
    let root = h.root();
    assert_eq!(element_child_names(&dom, root), vec!["a", "c"]);
    drop(dom);

    let muts = drain(&h.dom);
    assert_eq!(count_removed(&muts), 1, "muts: {muts:?}");
    assert_eq!(count_inserted(&muts), 0, "muts: {muts:?}");
    let root = h.root();
    assert!(
        muts.iter().any(|m| matches!(
            m,
            DomMutation::Removed { former_parent, .. } if *former_parent == root
        )),
        "expected a Removed from root: {muts:?}"
    );
}

#[test]
fn attribute_set_then_removed() {
    let mut h = Harness::build(false, false);
    let _ = drain(&h.dom);

    h.rebuild(false, true);
    {
        let dom = h.dom.borrow();
        let root = h.root();
        assert_eq!(attr(&dom, root, "id"), Some("root"));
        assert_eq!(attr(&dom, root, "class"), Some("panel"));
    }
    let set_muts = drain(&h.dom);
    let set_attr_changes: Vec<_> = set_muts
        .iter()
        .filter(|m| matches!(m, DomMutation::AttributeChanged { .. }))
        .collect();
    assert_eq!(
        set_attr_changes.len(),
        2,
        "two attributes newly added: {set_muts:?}"
    );
    assert!(
        set_attr_changes.iter().all(|m| matches!(
            m,
            DomMutation::AttributeChanged {
                old_value: None,
                ..
            }
        )),
        "set: {set_attr_changes:?}"
    );

    h.rebuild(false, false);
    {
        let dom = h.dom.borrow();
        let root = h.root();
        assert_eq!(attr(&dom, root, "id"), None);
        assert_eq!(attr(&dom, root, "class"), None);
    }
    let rm_muts = drain(&h.dom);
    let rm_attr_changes: Vec<_> = rm_muts
        .iter()
        .filter(|m| matches!(m, DomMutation::AttributeChanged { .. }))
        .collect();
    assert_eq!(
        rm_attr_changes.len(),
        2,
        "two attributes removed: {rm_muts:?}"
    );
    assert!(
        rm_attr_changes.iter().all(|m| matches!(
            m,
            DomMutation::AttributeChanged {
                old_value: Some(_),
                ..
            }
        )),
        "remove: {rm_attr_changes:?}"
    );
}

#[test]
fn message_to_unknown_path_is_handled() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut ctx = GenetCtx::new(dom.clone());
    let view = "hello";
    let (mut element, mut state) = View::<(), (), GenetCtx>::build(&view, &mut ctx, &mut ());
    let mut node = element.node;
    let mut msg = MessageCtx::new(Vec::new(), meristem::DynMessage::new(()));
    let mut_ref = crate::GenetElementMut {
        node: &mut node,
        dom: dom.clone(),
        parent: None,
    };
    let result: MessageResult<()> =
        View::<(), (), GenetCtx>::message(&view, &mut state, &mut msg, mut_ref, &mut ());
    assert!(matches!(result, MessageResult::Stale));
    element.node = node;
}

#[cfg(test)]
#[path = "tests/keyed.rs"]
mod keyed;

#[cfg(test)]
#[path = "tests/portable.rs"]
mod portable;

#[cfg(test)]
#[path = "tests/multi.rs"]
mod multi;

#[cfg(test)]
#[path = "tests/composition.rs"]
mod composition;

#[cfg(test)]
#[path = "tests/keyboard.rs"]
mod keyboard;

#[cfg(test)]
#[path = "tests/controls.rs"]
mod controls;

#[cfg(test)]
#[path = "tests/capture.rs"]
mod capture;
