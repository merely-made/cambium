//! WCAG 1.4.13 asks that content which shows on hover or focus can be dismissed without moving
//! either, can be hovered itself, and stays until it is dismissed or both have left.
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use crate::{
    AnyView, DomHandle, FocusScope, GenetAppRunner, GenetCtx, GenetElement, HoverContent,
    HoverDelays, Key, KeyEvent, NamedKey, OverlayDismiss, PointerButton, PointerClick,
    PointerEvent, PointerPhase, Wake, button, el, focus_scope, on_dismiss, on_hover_content,
    on_pointer, request_focus,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

type Child = Box<dyn AnyView<Page, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<Page, fn(&Page) -> Child, Child, ()>;

#[derive(Default)]
struct Page {
    shown: Option<&'static str>,
    log: Vec<String>,
    dialog: bool,
    asks: Option<&'static str>,
    without_paste: bool,
}

fn with_tip(page: &Page, name: &'static str) -> Child {
    let trigger = button(name, move |page: &mut Page, _| {
        page.log.push(format!("press {name}"))
    });
    let trigger = request_focus(trigger.attr("id", name), page.asks == Some(name));
    let tip = (page.shown == Some(name)).then(|| {
        let link = button("More", |page: &mut Page, _| page.log.push("more".into()));
        el("div", link.attr("id", "more"))
            .attr("role", "tooltip")
            .attr("id", "tip")
    });
    let anchor = el("div", (trigger, tip)).attr("id", format!("{name}-anchor"));
    Box::new(on_hover_content(
        anchor,
        move |page: &mut Page, content: HoverContent| {
            page.log.push(format!("{name} {}", content.shown));
            if content.shown {
                page.shown = Some(name);
            } else if page.shown == Some(name) {
                page.shown = None;
            }
        },
    ))
}

fn page(page: &Page) -> Child {
    let dialog = page.dialog.then(|| {
        let dialog = el("div", with_tip(page, "ok")).attr("role", "dialog");
        on_dismiss(
            focus_scope(dialog, FocusScope::modal()),
            |page: &mut Page, _: OverlayDismiss| page.dialog = false,
        )
    });
    let other = button("Other", |page: &mut Page, _| {
        page.log.push("press other".into())
    });
    let grip = on_pointer(el("div", "Grip").attr("id", "grip"), |_: &mut Page, _| {});
    let paste = (!page.without_paste).then(|| with_tip(page, "paste"));
    Box::new(el(
        "div",
        (
            with_tip(page, "copy"),
            paste,
            other.attr("id", "other"),
            grip,
            dialog,
        ),
    ))
}

struct Test {
    dom: DomHandle,
    runner: Runner,
    wakes: Vec<Wake>,
}

impl Test {
    fn new() -> Self {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let runner = GenetAppRunner::new(dom.clone(), page as fn(&Page) -> Child, Page::default());
        Self {
            dom,
            runner,
            wakes: Vec::new(),
        }
    }

    fn find(&self, id: &str) -> Option<NodeId> {
        fn find(dom: &ScriptedDom, node: NodeId, id: &str) -> Option<NodeId> {
            let name = LocalName::from("id");
            if dom.attribute(node, &Namespace::from(""), &name) == Some(id) {
                return Some(node);
            }
            dom.dom_children(node)
                .find_map(|child| find(dom, child, id))
        }
        find(&self.dom.borrow(), self.runner.root(), id)
    }

    fn at(&self, id: &str) -> NodeId {
        self.find(id).unwrap_or_else(|| panic!("no {id}"))
    }

    fn over(&mut self, id: &str) {
        let node = (id != "nothing").then(|| self.at(id));
        self.runner.pointer_over(node);
        self.wakes.extend(self.runner.take_wakes());
    }

    fn key(&mut self, key: NamedKey) {
        self.runner.dispatch_key(KeyEvent::new(Key::Named(key)));
    }

    fn click(&mut self, id: &str) {
        let node = self.at(id);
        self.over(id);
        self.runner
            .dispatch_click(node, PointerClick::at((1.0, 1.0)));
    }

    /// Lets all the time pass that was asked for so far.
    fn wait(&mut self) {
        for wake in std::mem::take(&mut self.wakes) {
            self.runner.dispatch_wake(wake.id);
        }
    }

    fn log(&mut self) -> Vec<String> {
        let mut log = Vec::new();
        self.runner
            .update(|page| std::mem::swap(&mut page.log, &mut log));
        log
    }

    fn shown(&self) -> Option<&'static str> {
        assert_eq!(
            self.runner.state().shown.is_some(),
            self.find("tip").is_some()
        );
        self.runner.state().shown
    }

    fn has_focus(&self, id: &str) -> bool {
        self.runner.focus() == Some(self.at(id))
    }
}

#[test]
fn the_pointer_shows_it_after_a_while_and_it_stays_while_the_pointer_is_on_either() {
    let mut test = Test::new();
    test.over("copy");
    let delays = HoverDelays::default();
    assert_eq!(test.wakes.len(), 1);
    assert_eq!(test.wakes[0].after, delays.show);
    assert_eq!(test.shown(), None);
    test.wait();
    assert_eq!(test.shown(), Some("copy"));

    test.over("nothing");
    assert_eq!(test.wakes[0].after, delays.hide);
    assert_eq!(test.shown(), Some("copy"));
    test.over("tip");
    test.wait();
    assert_eq!(
        test.shown(),
        Some("copy"),
        "the pointer went on to the content"
    );
    test.over("more");
    test.over("copy");
    assert!(test.wakes.is_empty());

    test.over("nothing");
    test.wait();
    assert_eq!(test.shown(), None);
    assert_eq!(test.log(), ["copy true", "copy false"]);
}

#[test]
fn a_pointer_that_only_passes_shows_nothing() {
    let mut test = Test::new();
    test.over("copy");
    test.over("other");
    test.wait();
    assert!(test.log().is_empty());
    test.runner.set_hover_delays(HoverDelays {
        show: Duration::from_millis(20),
        hide: Duration::from_millis(5),
        ..HoverDelays::default()
    });
    test.over("copy");
    assert_eq!(test.wakes[0].after, Duration::from_millis(20));
}

#[test]
fn from_one_to_the_next_there_is_no_wait() {
    let mut test = Test::new();
    test.over("copy");
    test.wait();
    test.over("paste");
    assert_eq!(test.shown(), Some("paste"));
    test.wait();
    assert_eq!(test.log(), ["copy true", "copy false", "paste true"]);

    test.over("nothing");
    test.over("copy");
    test.wait();
    assert_eq!(test.shown(), Some("copy"));
    assert_eq!(test.log(), ["paste false", "copy true"]);
}

#[test]
fn a_key_that_brings_the_focus_shows_it_at_once_until_the_focus_leaves() {
    let mut test = Test::new();
    test.key(NamedKey::Tab);
    assert!(test.has_focus("copy"));
    assert_eq!(test.shown(), Some("copy"));
    test.key(NamedKey::Tab);
    assert!(test.has_focus("more"), "the focus can go into it");
    assert_eq!(test.shown(), Some("copy"));
    test.key(NamedKey::Tab);
    assert_eq!(test.shown(), Some("paste"));
    assert_eq!(test.log(), ["copy true", "copy false", "paste true"]);

    let other = test.at("other");
    test.over("paste");
    test.runner.set_focus(Some(other));
    assert_eq!(test.shown(), Some("paste"), "the pointer is still on it");
    test.over("nothing");
    test.wait();
    assert_eq!(test.shown(), None);
}

#[test]
fn escape_hides_it_and_moves_neither_the_focus_nor_what_lies_below() {
    let mut test = Test::new();
    test.runner.update(|page| page.dialog = true);
    assert!(test.has_focus("ok"));
    assert_eq!(
        test.shown(),
        None,
        "a dialog that opens does not start with a tip"
    );
    test.over("ok");
    test.wait();
    assert_eq!(test.shown(), Some("ok"));
    test.key(NamedKey::Escape);
    assert_eq!(test.shown(), None);
    assert!(test.runner.default_prevented());
    assert!(test.runner.state().dialog && test.has_focus("ok"));
    test.over("ok-anchor");
    test.wait();
    assert_eq!(test.shown(), None, "it stays away while the pointer stays");
    test.key(NamedKey::Escape);
    assert!(!test.runner.state().dialog);

    test.over("nothing");
    test.over("copy");
    test.wait();
    assert_eq!(test.shown(), Some("copy"));
    test.key(NamedKey::Escape);
    test.key(NamedKey::Tab);
    assert_eq!(test.shown(), Some("copy"), "a key asks for it anew");
    test.key(NamedKey::Escape);
    assert_eq!(test.shown(), None);
    assert!(test.has_focus("copy"));
}

#[test]
fn a_press_puts_it_away_unless_it_is_on_the_content() {
    let mut test = Test::new();
    test.over("copy");
    test.wait();
    test.click("more");
    assert_eq!(test.shown(), Some("copy"));
    test.click("copy");
    assert_eq!(test.shown(), None);
    test.wait();
    assert_eq!(test.shown(), None);
    test.over("nothing");
    assert_eq!(
        test.log(),
        ["copy true", "more", "copy false", "press copy"]
    );
    test.over("copy");
    test.wait();
    assert_eq!(test.shown(), Some("copy"), "the pointer came back");

    test.over("nothing");
    test.wait();
    test.over("paste");
    let paste = test.at("paste");
    let press = PointerEvent::new(PointerPhase::Down, (1.0, 1.0), (9.0, 9.0));
    test.runner
        .dispatch_pointer_down(paste, press.with_button(PointerButton::Secondary));
    test.wait();
    assert_eq!(test.shown(), None, "a press that came before it did");
}

#[test]
fn a_press_that_the_host_answers_itself_counts_like_a_click() {
    let mut test = Test::new();
    test.over("copy");
    test.wait();
    let [copy, more, grip] = ["copy", "more", "grip"].map(|id| test.at(id));
    test.runner.note_press(more);
    assert!(test.has_focus("more"));
    assert_eq!(test.shown(), Some("copy"));
    test.runner.note_press(copy);
    assert!(test.has_focus("copy"));
    assert_eq!(test.shown(), None);
    test.runner.note_press(grip);
    assert!(test.has_focus("copy"), "it takes no focus of its own");
    test.runner.update(|page| page.dialog = true);
    test.runner.note_press(copy);
    assert!(test.has_focus("ok"), "the dialog keeps it");
    assert_eq!(test.log(), ["copy true", "copy false"]);
}

#[test]
fn the_focus_shows_it_only_when_a_key_brought_it() {
    let mut test = Test::new();
    test.click("copy");
    test.over("nothing");
    assert!(test.has_focus("copy"));
    assert_eq!(test.shown(), None);
    test.key(NamedKey::Enter);
    assert_eq!(test.shown(), None);

    test.runner.update(|page| page.asks = Some("paste"));
    assert!(test.has_focus("paste"));
    assert_eq!(test.shown(), None);

    test.runner.update(|page| page.asks = None);
    test.key(NamedKey::Tab);
    test.runner.update(|page| page.dialog = true);
    test.key(NamedKey::Escape);
    assert!(test.has_focus("other"));
    let copy = test.at("copy");
    test.runner
        .dispatch_activation(copy, PointerClick::at((0.0, 0.0)));
    assert_eq!(
        test.shown(),
        Some("copy"),
        "assistive technology brought it"
    );
}

#[test]
fn what_goes_out_of_use_hides_its_content() {
    let mut test = Test::new();
    test.over("copy");
    test.wait();
    test.runner.update(|page| page.dialog = true);
    assert_eq!(test.shown(), None, "a dialog opened over it");
    assert_eq!(test.log(), ["copy true", "copy false"]);
    test.over("copy");
    assert!(test.wakes.is_empty());
    test.runner.update(|page| page.dialog = false);

    test.over("paste");
    test.runner.update(|page| page.without_paste = true);
    test.wait();
    assert!(test.log().is_empty());

    test.runner.update(|page| page.without_paste = false);
    let grip = test.at("grip");
    let press = PointerEvent::new(PointerPhase::Down, (1.0, 1.0), (9.0, 9.0));
    test.runner.dispatch_pointer_down(grip, press);
    test.over("paste");
    test.wait();
    assert!(test.log().is_empty(), "something else holds the pointer");
}
