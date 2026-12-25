use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::{AnyView, GenetAppRunner, PointerClick, button, el, on_key};

/// What is on the page, by id. A click on a button takes its number off.
#[derive(Default)]
struct App {
    gone: Vec<usize>,
    asks: Option<ItemFocus>,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<App, fn(&App) -> Child, Child>;

const IDS: [&str; 6] = ["zero", "one", "two", "three", "four", "five"];

fn plain(app: &App, at: usize) -> Option<Child> {
    (!app.gone.contains(&at)).then(|| {
        let taken = button(IDS[at], move |app: &mut App, _| app.gone.push(at));
        Box::new(taken.attr("id", IDS[at])) as Child
    })
}

/// A button, one that Tab passes over, words, and two more buttons in a part of their own.
fn page(app: &App) -> Child {
    let passed = button("one", |_: &mut App, _| {});
    let words = el::<_, App, ()>("p", "words").attr("id", "words");
    let part = el::<_, App, ()>("section", (plain(app, 2), plain(app, 3)));
    let passed = passed.attr("id", "one").attr("tabindex", "-1");
    let children = (plain(app, 0), passed, words, part, plain(app, 4));
    Box::new(el::<_, App, ()>("main", children))
}

/// A list of tabs in wrappers, the second one selected, with a list in the last wrapper.
fn list(app: &App) -> Child {
    let tab = |at: usize| {
        let stop = at == 1;
        let tab = el::<_, App, ()>("div", IDS[at])
            .attr("id", IDS[at])
            .attr("role", "tab")
            .attr("aria-selected", if stop { "true" } else { "false" })
            .attr("tabindex", if stop { "0" } else { "-1" });
        on_key(tab, |app: &mut App, event| {
            match event.key {
                Key::Named(NamedKey::Delete) => app.gone.push(3),
                _ => event.prop.request_item_focus(app.asks.unwrap()),
            }
            event.prevent_default();
        })
    };
    let inner = el::<_, App, ()>("div", tab(5)).attr("role", "tablist");
    let last = (!app.gone.contains(&3)).then(|| el::<_, App, ()>("div", tab(3)));
    let children = (
        el::<_, App, ()>("div", tab(0)),
        el::<_, App, ()>("div", (tab(1), inner)),
        el::<_, App, ()>("div", tab(2)),
        last,
    );
    let list = el::<_, App, ()>("div", children).attr("role", "tablist");
    Box::new(el::<_, App, ()>("main", list))
}

fn open(view: fn(&App) -> Child) -> Runner {
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    Runner::new(dom, view, App::default())
}

fn find(runner: &Runner, id: &str) -> NodeId {
    fn search(dom: &ScriptedDom, node: NodeId, id: &str) -> Option<NodeId> {
        if attr(dom, node, "id") == Some(id) {
            return Some(node);
        }
        dom.dom_children(node)
            .find_map(|node| search(dom, node, id))
    }
    search(&runner.dom().borrow(), runner.root(), id).unwrap()
}

fn id_of(runner: &Runner, node: Option<NodeId>) -> Option<String> {
    let dom = runner.dom();
    let dom = dom.borrow();
    attr(&dom, node?, "id").map(str::to_owned)
}

fn focused(runner: &Runner) -> Option<String> {
    id_of(runner, runner.focus())
}

fn focus(runner: &mut Runner, id: &str) {
    let node = find(runner, id);
    runner.set_focus(Some(node));
}

/// Where Tab leads, or Shift+Tab when going `back`.
fn tab(runner: &mut Runner, back: bool) -> Option<String> {
    let mods = crate::Modifiers {
        shift: back,
        ..Default::default()
    };
    runner.dispatch_key(KeyEvent::with_mods(Key::Named(NamedKey::Tab), mods));
    focused(runner)
}

fn key(runner: &mut Runner, key: NamedKey) {
    runner.dispatch_key(KeyEvent::new(Key::Named(key)));
}

#[test]
fn tab_passes_over_a_tabindex_below_0() {
    let mut runner = open(page);
    let names = |runner: &Runner, nodes: Vec<NodeId>| -> Vec<String> {
        let nodes = nodes.into_iter();
        nodes.filter_map(|node| id_of(runner, Some(node))).collect()
    };
    let all = names(&runner, runner.focusables());
    assert_eq!(all, ["zero", "one", "two", "three", "four"]);
    let stops = names(&runner, runner.tab_stops());
    assert_eq!(stops, ["zero", "two", "three", "four"]);

    // It takes the focus from a press, and Tab goes on from there both ways.
    for (back, leads_to) in [(false, "two"), (true, "zero")] {
        let node = find(&runner, "one");
        runner.note_press(node);
        assert_eq!(focused(&runner).as_deref(), Some("one"));
        assert_eq!(tab(&mut runner, back).as_deref(), Some(leads_to));
    }
}

#[test]
fn tab_goes_on_from_where_the_focus_was() {
    for (removed, back, leads_to) in [
        ("two", false, "three"),
        ("two", true, "zero"),
        // The last one of its part.
        ("three", false, "four"),
        ("three", true, "two"),
        ("four", false, "zero"),
        ("four", true, "three"),
    ] {
        let mut runner = open(page);
        focus(&mut runner, removed);
        key(&mut runner, NamedKey::Enter);
        assert_eq!(runner.focus(), None, "{removed}");
        let led = tab(&mut runner, back);
        assert_eq!(led.as_deref(), Some(leads_to), "{removed}, {back}");
    }
}

#[test]
fn tab_goes_on_from_a_press_beside_everything() {
    for (back, leads_to) in [(false, "two"), (true, "zero")] {
        let mut runner = open(page);
        focus(&mut runner, "four");
        let words = find(&runner, "words");
        runner.dispatch_click(words, PointerClick::at((0.0, 0.0)));
        assert_eq!(runner.focus(), None);
        assert_eq!(tab(&mut runner, back).as_deref(), Some(leads_to));
    }
    // The app takes the focus away.
    let mut runner = open(page);
    focus(&mut runner, "two");
    runner.set_focus(None);
    assert_eq!(tab(&mut runner, false).as_deref(), Some("three"));
}

#[test]
fn a_key_leads_to_an_item_of_its_list() {
    for (asked, leads_to) in [
        (ItemFocus::At("tab", 2), "two"),
        (ItemFocus::At("tab", 9), "three"),
        (ItemFocus::Selected("tab", 1), "one"),
        (ItemFocus::Selected("tab", 2), "zero"),
        (ItemFocus::Stop, "one"),
        (ItemFocus::At("option", 0), "zero"),
    ] {
        let mut runner = open(list);
        runner.update(|app| app.asks = Some(asked));
        focus(&mut runner, "zero");
        key(&mut runner, NamedKey::ArrowRight);
        assert_eq!(focused(&runner).as_deref(), Some(leads_to), "{asked:?}");
    }
    // The inner list has items of its own.
    let mut runner = open(list);
    runner.update(|app| app.asks = Some(ItemFocus::At("tab", 2)));
    focus(&mut runner, "five");
    key(&mut runner, NamedKey::ArrowRight);
    assert_eq!(focused(&runner).as_deref(), Some("five"));
}

#[test]
fn the_focus_stays_in_a_list_whose_item_is_removed() {
    let mut runner = open(list);
    focus(&mut runner, "three");
    key(&mut runner, NamedKey::Delete);
    assert_eq!(focused(&runner).as_deref(), Some("one"));
}
