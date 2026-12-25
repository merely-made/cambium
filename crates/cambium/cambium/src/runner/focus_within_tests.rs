use std::cell::RefCell;
use std::rc::Rc;

use crate::{
    AnyView, DomHandle, FocusWithin, GenetAppRunner, GenetCtx, GenetElement, button, el,
    on_focus_within,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

type Child = Box<dyn AnyView<Page, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<Page, fn(&Page) -> Child, Child, ()>;

#[derive(Default)]
struct Page {
    heard: Vec<String>,
    without_third: bool,
}

fn hear(name: &'static str) -> impl Fn(&mut Page, FocusWithin) + 'static {
    move |page, focus| {
        let way = if focus.within { "in" } else { "out" };
        page.heard.push(format!("{name} {way}"));
    }
}

fn plain(name: &'static str) -> Child {
    Box::new(button(name, |_: &mut Page, _| ()).attr("id", name))
}

/// A set with a button of its own and a smaller set in it, and one button beside it all.
fn page(page: &Page) -> Child {
    let third = (!page.without_third).then(|| plain("third"));
    let inner = on_focus_within(el("div", (plain("second"), third)), hear("inner"));
    let outer = on_focus_within(el("div", (plain("first"), inner)), hear("outer"));
    let alone = button("alone", |_: &mut Page, _| ()).attr("id", "alone");
    Box::new(el("main", (outer, on_focus_within(alone, hear("alone")))))
}

fn open() -> Runner {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    GenetAppRunner::new(dom, page, Page::default())
}

fn find(runner: &Runner, id: &str) -> NodeId {
    fn search(dom: &ScriptedDom, node: NodeId, id: &str) -> Option<NodeId> {
        let found = dom.attribute(node, &Namespace::from(""), &LocalName::from("id"));
        if found == Some(id) {
            return Some(node);
        }
        dom.dom_children(node)
            .find_map(|node| search(dom, node, id))
    }
    search(&runner.dom().borrow(), runner.root(), id).unwrap()
}

/// What is heard when the focus goes to this.
fn give(runner: &mut Runner, id: Option<&str>) -> Vec<String> {
    let node = id.map(|id| find(runner, id));
    runner.set_focus(node);
    heard(runner)
}

fn heard(runner: &mut Runner) -> Vec<String> {
    let mut heard = Vec::new();
    runner.update(|page| heard = std::mem::take(&mut page.heard));
    heard
}

#[test]
fn a_set_hears_the_focus_come_and_go_but_not_move_about() {
    let mut runner = open();
    assert_eq!(give(&mut runner, Some("first")), ["outer in"]);
    assert_eq!(give(&mut runner, Some("second")), ["inner in"]);
    assert!(give(&mut runner, Some("third")).is_empty());
    let passed_on = ["inner out", "outer out", "alone in"];
    assert_eq!(give(&mut runner, Some("alone")), passed_on);
    let back = ["alone out", "outer in", "inner in"];
    assert_eq!(give(&mut runner, Some("third")), back);
    assert!(give(&mut runner, Some("third")).is_empty());
    assert_eq!(give(&mut runner, None), ["inner out", "outer out"]);
}

#[test]
fn a_focus_that_goes_with_its_element_has_left_too() {
    let mut runner = open();
    give(&mut runner, Some("third"));
    runner.update(|page| page.without_third = true);
    assert_eq!(runner.focus(), None);
    assert_eq!(heard(&mut runner), ["inner out", "outer out"]);
    assert_eq!(give(&mut runner, Some("second")), ["outer in", "inner in"]);
}
