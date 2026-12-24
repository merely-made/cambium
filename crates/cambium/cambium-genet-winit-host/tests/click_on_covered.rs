use std::panic::{AssertUnwindSafe, catch_unwind};

use cambium::{AnyView, FocusScope, GenetCtx, GenetElement, button, button_with, el, focus_scope};
use cambium_genet_winit_host::{Harness, Init, inert_hooks};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use taproot::Selector;

#[derive(Default)]
struct Clicks {
    count: u32,
    overlay: bool,
    dialog: bool,
}

type Child = Box<dyn AnyView<Clicks, (), GenetCtx, GenetElement>>;
type Logic = fn(&Clicks) -> Child;

const SHEET: &str = "body { margin:0; } \
     button { display:block; width:120px; height:40px; padding:0; border:none; } \
     #inner { display:block; width:120px; height:40px; } \
     #overlay { position:absolute; top:0; left:0; width:300px; height:120px; } \
     #overlay.off { display:none; }";

fn root(clicks: &Clicks) -> Child {
    Box::new(el(
        "div",
        (
            button("Plain", |clicks: &mut Clicks, _| clicks.count += 1).attr("id", "plain"),
            button_with(
                el("span", "Wrapped").attr("id", "inner"),
                |clicks: &mut Clicks, _| clicks.count += 1,
            )
            .attr("id", "wrapped")
            .attr("class", "wrapped"),
            el("div", "Search results")
                .attr("id", "overlay")
                .attr("class", if clicks.overlay { "on" } else { "off" }),
            clicks.dialog.then(|| {
                let close = button("Close", |clicks: &mut Clicks, _| clicks.dialog = false);
                focus_scope(el("div", close).attr("id", "asks"), FocusScope::modal())
            }),
        ),
    ))
}

fn harness() -> Harness<Clicks, Logic, Child> {
    let mut host = Harness::with_hooks(
        Init {
            state: Clicks::default(),
            logic: root as Logic,
            sheet: SHEET.to_string(),
            fonts: Vec::new(),
            images: Vec::new(),
        },
        inert_hooks(),
    );
    host.layout_at(400.0, 300.0);
    host
}

fn node(host: &Harness<Clicks, Logic, Child>, id: &str) -> NodeId {
    fn find(dom: &ScriptedDom, node: NodeId, id: &str) -> Option<NodeId> {
        if dom.attribute(node, &Namespace::from(""), &LocalName::from("id")) == Some(id) {
            return Some(node);
        }
        dom.dom_children(node)
            .find_map(|child| find(dom, child, id))
    }
    let dom = host.runner().dom();
    let dom = dom.borrow();
    find(&dom, dom.document(), id).expect("the element is in the DOM")
}

fn plain() -> Selector {
    Selector::role("button").containing("Plain")
}

fn refusal(host: &mut Harness<Clicks, Logic, Child>, selector: &Selector) -> Option<String> {
    let payload = catch_unwind(AssertUnwindSafe(|| host.click_on(selector))).err()?;
    Some(
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default(),
    )
}

#[test]
fn an_uncovered_target_still_clicks() {
    let mut host = harness();
    assert!(host.click_on(&plain()));
    assert_eq!(host.state().count, 1);
    assert_eq!(host.hit(), Some(node(&host, "plain")));
}

#[test]
fn a_covered_target_is_refused_naming_both_elements_and_the_point() {
    let mut host = harness();
    assert!(host.click_on(&plain()));
    assert_eq!(host.state().count, 1);
    host.update(|clicks| clicks.overlay = true);
    host.relayout();
    let (x, y) = host.resolve(&plain()).expect("the button still resolves");
    host.move_to(x, y);
    assert_eq!(host.hit(), Some(node(&host, "overlay")));

    let message = refusal(&mut host, &plain()).expect("a covered click is refused");
    assert!(message.contains("<button id=\"plain\">"), "{message}");
    assert!(
        message.contains("<div id=\"overlay\" class=\"on\">"),
        "{message}"
    );
    assert!(message.contains(&format!("({x:.1}, {y:.1})")), "{message}");
    assert_eq!(host.state().count, 1, "the refused click was not delivered");
}

#[test]
fn a_target_behind_a_dialog_is_refused_naming_the_dialog() {
    let mut host = harness();
    host.update(|clicks| clicks.dialog = true);
    host.relayout();
    let message = refusal(&mut host, &Selector::class("wrapped")).expect("it is refused");
    assert!(message.contains("<button id=\"wrapped\""), "{message}");
    assert!(message.contains("is behind <div id=\"asks\">"), "{message}");
    assert!(!host.click_on(&plain()), "nothing is published of it");
    assert_eq!(host.state().count, 0);
    assert!(host.click_on(&Selector::role("button").containing("Close")));
    assert!(host.click_on(&plain()));
    assert_eq!(host.state().count, 1);
}

#[test]
fn a_hit_on_a_child_of_the_target_counts_as_the_target() {
    let mut host = harness();
    let wrapped = Selector::role("button").containing("Wrapped");
    assert!(host.click_on(&wrapped));
    assert_eq!(host.state().count, 1);
    assert_eq!(host.hit(), Some(node(&host, "inner")));
}

#[test]
fn a_missing_target_is_still_false_not_a_refusal() {
    let mut host = harness();
    host.update(|clicks| clicks.overlay = true);
    host.relayout();
    assert_eq!(
        refusal(&mut host, &Selector::role("button").containing("Absent")),
        None
    );
    assert!(!host.click_on(&Selector::role("button").containing("Absent")));
}
