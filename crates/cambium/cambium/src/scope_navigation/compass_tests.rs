use super::*;
use crate::{DomHandle, GenetAppRunner, Key, KeyEvent, NamedKey};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;
use std::cell::RefCell;

#[test]
fn compass_follows_the_target_not_its_title_and_keeps_focus() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |step: &u8| {
            let page = Some(HistoryTarget::Page);
            let trail = Some(HistoryTarget::Trail("Previous page".into()));
            let (back, forward) = match step {
                0 => (page, trail),
                1 => (trail, page),
                _ => (None, None),
            };
            scope_controls(
                ScopeControls {
                    back,
                    forward,
                    hint: Some(ScopeDirection::Back),
                    ..Default::default()
                },
                |step: &mut u8, cmd: ScopeCommand<()>| {
                    if cmd == ScopeCommand::Navigate(ScopeDirection::Back) {
                        *step += 1;
                    }
                },
            )
        },
        0u8,
    );
    let root = runner.root();
    let group = |class| dom.borrow().all_with_class(root, class)[0];
    let check = |class, label: &str, count| {
        let node = group(class);
        let dom = dom.borrow();
        let html = dom.outer_html(node);
        assert!(html.contains(&format!("aria-label=\"{label}\"")), "{html}");
        assert_eq!(dom.all_with_class(node, "scope-arrow").len(), count);
        assert_eq!(html.contains("scope-trail-step"), count == 2);
    };
    check("scope-back", "Back: Previous page", 1);
    check("scope-forward", "Forward: Trail to Previous page", 2);
    let back = group("shell-control");
    runner.set_focus(Some(back));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)));
    assert_eq!(runner.focus(), Some(back));
    check("scope-back", "Back: Trail to Previous page", 2);
    check("scope-forward", "Forward: Next page", 1);
    let tip = group("scope-tooltip");
    assert!(
        dom.borrow()
            .outer_html(tip)
            .contains("Back: Trail to Previous page")
    );
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)));
    check("scope-back", "Back", 1);
    check("scope-forward", "Forward", 1);
    assert!(
        dom.borrow()
            .all_with_class(root, "scope-tooltip")
            .is_empty()
    );
}

#[test]
fn a_hint_waits_for_the_pointer_and_moves_on_with_it() {
    type Hint = Option<ScopeDirection>;
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |hint: &Hint| {
            let controls = ScopeControls::<String> {
                back: Some("First".into()),
                up: Some("Set".into()),
                hint: *hint,
                ..Default::default()
            };
            scope_controls(controls, |hint: &mut Hint, command: ScopeCommand<()>| {
                if let ScopeCommand::Hint(now) = command {
                    *hint = now;
                }
            })
        },
        None,
    );
    let root = runner.root();
    let class = |class| dom.borrow().all_with_class(root, class);
    let place = |name| Some(class(name)[0]);
    let (back, up, down) = (place("scope-back"), place("scope-up"), place("scope-down"));

    runner.pointer_over(back);
    assert_eq!(*runner.state(), None, "it waits for the pointer to rest");
    let wake = runner.take_wakes()[0];
    runner.dispatch_wake(wake.id);
    assert_eq!(*runner.state(), Some(ScopeDirection::Back));
    runner.pointer_over(place("scope-tooltip"));
    assert_eq!(
        *runner.state(),
        Some(ScopeDirection::Back),
        "the hint itself can be read"
    );
    runner.pointer_over(up);
    assert_eq!(*runner.state(), Some(ScopeDirection::Up));
    assert_eq!(class("scope-tooltip").len(), 1);
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape)));
    assert_eq!(*runner.state(), None);
    runner.pointer_over(down);
    assert!(
        runner.take_wakes().is_empty(),
        "one that leads nowhere has none"
    );
}
