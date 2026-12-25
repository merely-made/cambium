use std::cell::RefCell;
use std::time::Duration;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

use super::*;
use crate::{AnyView, GenetAppRunner, Modifiers, button};

const PLACES: [&str; 5] = ["Bern", "Berlin", "New Haven", "New York", "Basel"];
const NEW_HAVEN: usize = 2;

type Child = Box<dyn AnyView<SelectState, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<SelectState, fn(&SelectState) -> Child, Child>;

/// The box, a paragraph and a button. New Haven is out of use.
fn page(state: &SelectState) -> Child {
    let options = PLACES.map(|place| SelectOption::new(place).disabled(place == "New Haven"));
    let words = el::<_, SelectState, ()>("p", "words").attr("id", "words");
    let next = button("next", |_: &mut SelectState, _| ()).attr("id", "next");
    Box::new(el("main", (select_options(state, &options), words, next)))
}

fn runner(state: SelectState) -> Runner {
    Runner::new(Rc::new(RefCell::new(ScriptedDom::new())), page, state)
}

fn attr(runner: &Runner, node: NodeId, name: &str) -> Option<String> {
    let dom = runner.dom();
    let dom = dom.borrow();
    dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
        .map(str::to_owned)
}

fn all(runner: &Runner, name: &str, value: &str) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut left = vec![runner.root()];
    while let Some(node) = left.pop() {
        if attr(runner, node, name).as_deref() == Some(value) {
            found.push(node);
        }
        let mut children: Vec<_> = runner.dom().borrow().dom_children(node).collect();
        children.reverse();
        left.extend(children);
    }
    found
}

fn find(runner: &Runner, name: &str, value: &str) -> NodeId {
    all(runner, name, value)[0]
}

fn click(runner: &mut Runner, node: NodeId) {
    runner.dispatch_click(node, PointerClick::at((0.0, 0.0)));
}

fn key(name: &str) -> KeyEvent {
    let (alt, name) = match name.strip_prefix("Alt+") {
        Some(name) => (true, name),
        None => (false, name),
    };
    let key = match name {
        "Down" => Key::Named(NamedKey::ArrowDown),
        "Up" => Key::Named(NamedKey::ArrowUp),
        "Home" => Key::Named(NamedKey::Home),
        "End" => Key::Named(NamedKey::End),
        "PageDown" => Key::Named(NamedKey::PageDown),
        "PageUp" => Key::Named(NamedKey::PageUp),
        "Enter" => Key::Named(NamedKey::Enter),
        "Space" => Key::Named(NamedKey::Space),
        "Escape" => Key::Named(NamedKey::Escape),
        "Tab" => Key::Named(NamedKey::Tab),
        "Right" => Key::Named(NamedKey::ArrowRight),
        letter => Key::Character(letter.into()),
    };
    let mods = Modifiers {
        alt,
        ..Modifiers::default()
    };
    KeyEvent::with_mods(key, mods)
}

/// What the keys do after each other, from a closed box with this option selected: the selected
/// option, and the highlighted one while the list is open.
fn after(selected: usize, keys: &[&str]) -> (usize, Option<usize>) {
    let mut runner = runner(SelectState::new(selected));
    let field = find(&runner, "role", "combobox");
    runner.set_focus(Some(field));
    for (step, name) in keys.iter().enumerate() {
        let now = Duration::from_millis(200 * step as u64);
        runner.dispatch_key(key(name).with_time(now));
    }
    let state = runner.state();
    (state.selected, state.highlighted())
}

/// The keys of the select-only combobox in the ARIA practices.
#[test]
fn select_only_combobox_keys() {
    type Case<'a> = (usize, &'a [&'a str], (usize, Option<usize>));
    let cases: &[Case] = &[
        // Closed: opens, and changes nothing.
        (1, &["Down"], (1, Some(1))),
        (1, &["Alt+Down"], (1, Some(1))),
        (1, &["Enter"], (1, Some(1))),
        (1, &["Space"], (1, Some(1))),
        (3, &["Up"], (3, Some(0))),
        (1, &["Home"], (1, Some(0))),
        (1, &["End"], (1, Some(4))),
        (0, &["n"], (0, Some(3))),
        (0, &["Right"], (0, None)),
        (0, &["PageDown"], (0, None)),
        // Open: moves the highlight alone, and stops at the ends.
        (0, &["Down", "Down"], (0, Some(1))),
        (1, &["Down", "Down"], (1, Some(NEW_HAVEN + 1))),
        (4, &["Down", "Down"], (4, Some(4))),
        (0, &["Down", "Up"], (0, Some(0))),
        (0, &["Down", "End", "Home"], (0, Some(0))),
        (0, &["Down", "PageDown"], (0, Some(4))),
        (4, &["Down", "PageUp"], (4, Some(0))),
        (0, &["Down", "Alt+Down"], (0, Some(0))),
        // Letters: a word, or one letter again and again.
        (0, &["b", "e", "r", "l"], (0, Some(1))),
        (0, &["b", "b"], (0, Some(4))),
        (0, &["n", "e", "w", "Space", "y"], (0, Some(3))),
        (0, &["x"], (0, Some(0))),
        // These select what is highlighted.
        (0, &["Down", "End", "Enter"], (4, None)),
        (0, &["Down", "End", "Space"], (4, None)),
        (0, &["Down", "End", "Alt+Up"], (4, None)),
        (0, &["Down", "End", "Tab"], (4, None)),
        // This does not.
        (0, &["Down", "End", "Escape"], (0, None)),
        // The next time starts at what is selected.
        (0, &["Down", "End", "Escape", "Down"], (0, Some(0))),
    ];
    for (selected, keys, expected) in cases {
        assert_eq!(
            after(*selected, keys),
            *expected,
            "{keys:?} from {selected}"
        );
    }
}

#[test]
fn tab_goes_on_to_the_next_control() {
    let mut runner = runner(SelectState::new(0));
    let field = find(&runner, "role", "combobox");
    runner.set_focus(Some(field));
    for name in ["Down", "End", "Tab"] {
        runner.dispatch_key(key(name));
    }
    assert_eq!(runner.focus(), Some(find(&runner, "id", "next")));
}

#[test]
fn it_says_what_it_opens_and_where_the_keys_are() {
    let mut runner = runner(SelectState::new(1).with_label("Place"));
    let field = find(&runner, "role", "combobox");
    let says = |runner: &Runner, name| attr(runner, field, name);
    for (name, value) in [
        ("aria-label", Some("Place")),
        ("aria-haspopup", Some("listbox")),
        ("aria-expanded", Some("false")),
        ("aria-controls", None),
        ("aria-activedescendant", None),
        ("tabindex", Some("0")),
    ] {
        assert_eq!(says(&runner, name).as_deref(), value, "{name} when closed");
    }
    assert!(all(&runner, "role", "listbox").is_empty());

    runner.set_focus(Some(field));
    for name in ["Down", "End"] {
        runner.dispatch_key(key(name));
    }
    let list = find(&runner, "role", "listbox");
    let options = all(&runner, "role", "option");
    assert_eq!(says(&runner, "aria-expanded").as_deref(), Some("true"));
    assert_eq!(says(&runner, "aria-controls"), attr(&runner, list, "id"));
    assert_eq!(attr(&runner, list, "aria-label").as_deref(), Some("Place"));
    assert_eq!(
        says(&runner, "aria-activedescendant"),
        attr(&runner, options[4], "id")
    );
    let selected = options
        .iter()
        .map(|node| attr(&runner, *node, "aria-selected"));
    let selected: Vec<_> = selected
        .map(|value| value.as_deref() == Some("true"))
        .collect();
    assert_eq!(selected, [false, true, false, false, false]);
    let off = options
        .iter()
        .map(|node| attr(&runner, *node, "aria-disabled").is_some());
    assert_eq!(off.collect::<Vec<_>>(), [false, false, true, false, false]);
    assert_eq!(runner.take_focus_to_show(), Some(options[4]));
}

#[test]
fn a_press_on_an_option_leaves_the_focus_to_the_box() {
    let mut runner = runner(SelectState::new(0));
    let field = find(&runner, "role", "combobox");
    click(&mut runner, field);
    assert_eq!(runner.state().highlighted(), Some(0));
    let options = all(&runner, "role", "option");

    click(&mut runner, options[NEW_HAVEN]);
    assert!(runner.state().open, "one that is out of use does nothing");
    assert_eq!(runner.focus(), Some(field));

    click(&mut runner, options[3]);
    assert_eq!((runner.state().selected, runner.state().open), (3, false));
    assert_eq!(runner.focus(), Some(field));
}

#[test]
fn a_press_elsewhere_selects_what_the_keys_have_come_to() {
    for elsewhere in ["next", "words"] {
        let mut runner = runner(SelectState::new(0));
        let field = find(&runner, "role", "combobox");
        click(&mut runner, field);
        runner.dispatch_key(key("End"));
        let elsewhere = find(&runner, "id", elsewhere);
        click(&mut runner, elsewhere);
        assert_eq!((runner.state().selected, runner.state().open), (4, false));
    }
}

#[test]
fn a_box_that_is_off_cannot_be_opened() {
    let mut runner = runner(SelectState {
        disabled: true,
        ..SelectState::new(0)
    });
    let field = find(&runner, "role", "combobox");
    click(&mut runner, field);
    runner.set_focus(Some(field));
    runner.dispatch_key(key("Down"));
    assert!(!runner.state().open);
    assert_eq!(
        attr(&runner, field, "aria-disabled").as_deref(),
        Some("true")
    );
}

/// Fewer options than when the keys came to one of them.
#[test]
fn an_option_that_has_gone_cannot_be_selected() {
    let mut state = SelectState::new(0);
    let few = [SelectOption::new("Bern")];
    state.show(Some(3));
    assert!(answer_key(&mut state, &few, &key("Enter")));
    assert_eq!((state.selected, state.open), (0, false));
}

#[test]
fn label_reads_selected_or_empty() {
    let opts = ["red", "green", "blue"];
    assert_eq!(SelectState::new(1).label(&opts), "green");
    assert_eq!(SelectState::new(9).label(&opts), "");
    assert_eq!(SelectState::new(0).label(&[]), "");
}
