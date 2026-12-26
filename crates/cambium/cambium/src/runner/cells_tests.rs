use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::{
    AnyView, GenetAppRunner, PointerClick, button, checkbox_with, el, focusable, with_ids,
};

/// What the cell in the middle holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Holds {
    Words,
    Button,
    ButtonAndMark,
    ButtonAndWords,
    CheckBox,
    CheckBoxAndText,
    Link,
    Field,
    TwoButtons,
    DisabledButton,
    HiddenButton,
}

struct App {
    holds: Holds,
    pressed: usize,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<App, fn(&App) -> Child, Child>;

fn cell(id: &'static str, content: Child) -> Child {
    let cell = el::<_, App, ()>("div", content)
        .attr("id", id)
        .attr("role", "gridcell")
        .attr("tabindex", if id == "cell" { "0" } else { "-1" });
    Box::new(crate::on_key(cell, |_: &mut App, event: KeyEvent| {
        let asked = match event.prop.in_cell() {
            InCell::Within => ItemFocus::Own,
            InCell::Above => ItemFocus::Inside,
            _ => return,
        };
        event.prop.request_item_focus(asked);
        event.prevent_default();
    }))
}

fn content(app: &App) -> Child {
    let press = |name: &'static str| button(name, |app: &mut App, _| app.pressed += 1);
    let one = press("one").attr("id", "one");
    let tick = checkbox_with("Done", false, |app: &mut App, _| app.pressed += 1);
    match app.holds {
        Holds::Words => Box::new(el("span", "words")),
        Holds::Button => Box::new(el("span", one)),
        Holds::ButtonAndMark => {
            let mark = el::<_, App, ()>("span", "*").attr("aria-hidden", "true");
            Box::new(el("span", (mark, one)))
        },
        Holds::ButtonAndWords => Box::new(el("span", (one, "and words"))),
        Holds::CheckBox => Box::new(tick.attr("id", "one")),
        Holds::CheckBoxAndText => {
            let text = el::<_, App, ()>("span", "Done").attr("id", crate::part("text"));
            let tick = tick
                .attr("id", "one")
                .attr("aria-labelledby", crate::part("text"));
            Box::new(with_ids(el("span", (tick, text))))
        },
        Holds::Link => {
            let link = el::<_, App, ()>("span", "there").attr("role", "link");
            Box::new(focusable(crate::on_click(
                link.attr("id", "one"),
                |app: &mut App, _| app.pressed += 1,
            )))
        },
        Holds::Field => {
            let field = el::<_, App, ()>("div", "12").attr("role", "textbox");
            Box::new(focusable(field.attr("id", "one")))
        },
        Holds::TwoButtons => Box::new(el("span", (one, press("two").attr("id", "two")))),
        Holds::DisabledButton => Box::new(one.disabled(true)),
        Holds::HiddenButton => {
            let hidden = el::<_, App, ()>("span", one).attr("hidden", "");
            Box::new(el("span", ("words", hidden)))
        },
    }
}

fn page(app: &App) -> Child {
    let row = (
        cell("left", Box::new(el("span", "left"))),
        cell("cell", content(app)),
    );
    let grid = el::<_, App, ()>("div", row).attr("role", "grid");
    let before = button("before", |_: &mut App, _| ()).attr("id", "before");
    let after = button("after", |_: &mut App, _| ()).attr("id", "after");
    Box::new(el("main", (before, grid, after)))
}

fn runner(holds: Holds) -> Runner {
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    Runner::new(dom, page, App { holds, pressed: 0 })
}

fn id(runner: &Runner, node: Option<NodeId>) -> String {
    let dom = runner.dom();
    let dom = dom.borrow();
    let id = node.and_then(|node| attr(&dom, node, "id"));
    id.unwrap_or("none").to_owned()
}

fn find(runner: &Runner, wanted: &str) -> NodeId {
    let mut left = vec![runner.root()];
    while let Some(node) = left.pop() {
        if id(runner, Some(node)) == wanted {
            return node;
        }
        left.extend(runner.dom().borrow().dom_children(node));
    }
    panic!("nothing has the id {wanted}");
}

fn press(runner: &mut Runner, key: NamedKey) {
    runner.dispatch_key(KeyEvent::new(Key::Named(key)));
}

#[test]
fn a_cell_that_is_only_a_control_hands_its_focus_on() {
    let cases = [
        (Holds::Words, "cell"),
        (Holds::Button, "one"),
        (Holds::ButtonAndMark, "one"),
        (Holds::ButtonAndWords, "cell"),
        (Holds::CheckBox, "one"),
        (Holds::CheckBoxAndText, "one"),
        (Holds::Link, "one"),
        (Holds::Field, "cell"),
        (Holds::TwoButtons, "cell"),
        (Holds::DisabledButton, "cell"),
        (Holds::HiddenButton, "cell"),
    ];
    for (holds, wanted) in cases {
        let mut runner = runner(holds);
        let cell = find(&runner, "cell");
        // By a script or an assistive request, by a press and by Tab.
        runner.set_focus(Some(cell));
        assert_eq!(id(&runner, runner.focus()), wanted, "{holds:?}: asked for");
        runner.set_focus(None);
        runner.dispatch_click(cell, PointerClick::at((0.0, 0.0)));
        assert_eq!(id(&runner, runner.focus()), wanted, "{holds:?}: pressed");
        let before = find(&runner, "before");
        runner.set_focus(Some(before));
        runner.focus_traverse(true);
        assert_eq!(id(&runner, runner.focus()), wanted, "{holds:?}: Tab");
        runner.focus_traverse(true);
        assert_eq!(id(&runner, runner.focus()), "after", "{holds:?}: one stop");
        runner.focus_traverse(false);
        assert_eq!(id(&runner, runner.focus()), wanted, "{holds:?}: back");
        assert_eq!(runner.tab_stops().len(), 3, "{holds:?}");
    }
}

#[test]
fn someone_goes_into_a_cell_and_out_again() {
    for holds in [Holds::ButtonAndWords, Holds::Field, Holds::TwoButtons] {
        let mut runner = runner(holds);
        let cell = find(&runner, "cell");
        runner.set_focus(Some(cell));
        press(&mut runner, NamedKey::Enter);
        assert_eq!(id(&runner, runner.focus()), "one", "{holds:?}");
        press(&mut runner, NamedKey::Escape);
        assert_eq!(id(&runner, runner.focus()), "cell", "{holds:?}");
    }
    let mut runner = runner(Holds::TwoButtons);
    let two = find(&runner, "two");
    runner.dispatch_click(two, PointerClick::at((0.0, 0.0)));
    assert_eq!(
        id(&runner, runner.focus()),
        "two",
        "a press goes in at once"
    );
    let stops = runner.tab_stops();
    let stops: Vec<_> = stops.iter().map(|stop| id(&runner, Some(*stop))).collect();
    assert_eq!(stops, ["before", "cell", "one", "two", "after"]);
    runner.focus_traverse(true);
    assert_eq!(id(&runner, runner.focus()), "after");
}

#[test]
fn a_control_that_goes_leaves_the_focus_in_its_cell() {
    let mut runner = runner(Holds::Button);
    let cell = find(&runner, "cell");
    runner.set_focus(Some(cell));
    assert_eq!(id(&runner, runner.focus()), "one");
    runner.update(|app| app.holds = Holds::Words);
    assert_eq!(id(&runner, runner.focus()), "cell");
    runner.update(|app| app.holds = Holds::Button);
    assert_eq!(
        id(&runner, runner.focus()),
        "one",
        "and it comes back to it"
    );
    runner.update(|app| app.holds = Holds::DisabledButton);
    assert_eq!(id(&runner, runner.focus()), "cell");
}

#[test]
fn a_click_says_whether_a_control_inside_hears_it() {
    type Seen = Vec<(&'static str, bool)>;
    type Child = Box<dyn AnyView<Seen, (), GenetCtx, GenetElement>>;
    fn page(_: &Seen) -> Child {
        let heard = |id: &'static str, child: Child| {
            let child = el::<_, Seen, ()>("div", child).attr("id", id);
            let heard = move |seen: &mut Seen, click: PointerClick| {
                seen.push((id, click.on_control));
            };
            Box::new(crate::on_click(child, heard)) as Child
        };
        let words = el::<_, Seen, ()>("span", "words").attr("id", "words");
        let field = el::<_, Seen, ()>("span", "12").attr("id", "field");
        let inner = heard("inner", Box::new(words));
        heard("outer", Box::new(el("p", (inner, focusable(field)))))
    }
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let logic: fn(&Seen) -> Child = page;
    let mut runner = GenetAppRunner::<Seen, _, Child, ()>::new(dom.clone(), logic, Vec::new());
    let cases: [(&str, &[(&str, bool)]); 4] = [
        ("words", &[("inner", false), ("outer", true)]),
        ("inner", &[("inner", false), ("outer", true)]),
        ("field", &[("outer", true)]),
        ("outer", &[("outer", false)]),
    ];
    for (id, seen) in cases {
        let node = {
            let dom = dom.borrow();
            let mut all = vec![runner.root()];
            loop {
                let node = all.pop().unwrap();
                if attr(&dom, node, "id") == Some(id) {
                    break node;
                }
                all.extend(dom.dom_children(node));
            }
        };
        runner.update(Vec::clear);
        runner.dispatch_click(node, PointerClick::at((0.0, 0.0)));
        assert_eq!(runner.state(), seen, "{id}");
    }
}

#[test]
fn what_tab_passes_over_in_a_grid() {
    let mut runner = runner(Holds::TwoButtons);
    let over = |runner: &Runner| {
        let dom = runner.dom();
        let over = passed_over_by_tab(&dom.borrow(), runner.root(), runner.focus());
        let mut over: Vec<_> = over
            .into_iter()
            .map(|node| id(runner, Some(node)))
            .collect();
        over.sort();
        over
    };
    assert_eq!(over(&runner), ["left", "one", "two"]);
    let one = find(&runner, "one");
    runner.set_focus(Some(one));
    assert_eq!(over(&runner), ["left"]);
    runner.update(|app| app.holds = Holds::Button);
    runner.set_focus(None);
    assert_eq!(over(&runner), ["cell", "left"], "the button is the stop");
}

#[test]
fn enter_follows_a_link() {
    let mut runner = runner(Holds::Link);
    let link = find(&runner, "one");
    runner.set_focus(Some(link));
    press(&mut runner, NamedKey::Space);
    assert_eq!(runner.state().pressed, 0, "Space scrolls the page");
    press(&mut runner, NamedKey::Enter);
    assert_eq!(runner.state().pressed, 1);
}
