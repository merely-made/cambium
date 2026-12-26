use std::cell::RefCell;
use std::time::Duration;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

use super::*;
use crate::{DomHandle, GenetAppRunner, lens};

type Id = &'static str;

fn outline() -> Vec<TreeItem<Id>> {
    vec![
        TreeItem::new("work", "Work").with_children([
            TreeItem::new("notes", "Notes").with_children([TreeItem::new("draft", "Draft")]),
            TreeItem::new("people", "People")
                .with_children([TreeItem::new("ada", "Ada"), TreeItem::new("grace", "Grace")]),
        ]),
        TreeItem::new("archive", "Archive"),
    ]
}

fn state(selection_mode: TreeSelectionMode) -> TreeState<Id> {
    TreeState::new()
        .with_id("outline")
        .with_expanded(["work"])
        .with_selection_mode(selection_mode)
}

struct App {
    tree: TreeState<Id>,
}

type AppView = Box<dyn AnyView<App, TreeEvent<Id>, GenetCtx, GenetElement>>;

fn view(_: &App) -> AppView {
    Box::new(lens(
        |tree: &mut TreeState<Id>| tree_view(tree, &outline()),
        |app: &mut App| &mut app.tree,
    ))
}

fn runner(tree: TreeState<Id>) -> GenetAppRunner<App, fn(&App) -> AppView, AppView, TreeEvent<Id>> {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    GenetAppRunner::new(dom, view, App { tree })
}

fn attr<'a>(dom: &'a ScriptedDom, node: NodeId, name: &str) -> Option<&'a str> {
    dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
}

fn with_id(dom: &ScriptedDom, node: NodeId, id: &str) -> Option<NodeId> {
    if attr(dom, node, "id") == Some(id) {
        return Some(node);
    }
    dom.dom_children(node)
        .find_map(|child| with_id(dom, child, id))
}

/// The id of the item that has the focus.
fn focused(dom: &ScriptedDom, focus: Option<NodeId>) -> String {
    let id = focus.and_then(|node| attr(dom, node, "id"));
    id.map_or(String::new(), |id| id.replace("outline-item-", ""))
}

/// Presses keys written as "Down Shift+Space pe": small letters are typed quickly one after
/// another, and a pause comes before the next word.
fn press(keys: &str, mut dispatch: impl FnMut(KeyEvent)) {
    let mut time = Duration::ZERO;
    for word in keys.split_whitespace() {
        time += Duration::from_secs(5);
        let mut parts: Vec<&str> = word.split('+').collect();
        let key = parts.pop().expect("a key");
        let mods = Modifiers {
            shift: parts.contains(&"Shift"),
            ctrl: parts.contains(&"Ctrl"),
            ..Modifiers::default()
        };
        let named = match key {
            "Down" => Some(NamedKey::ArrowDown),
            "Up" => Some(NamedKey::ArrowUp),
            "Left" => Some(NamedKey::ArrowLeft),
            "Right" => Some(NamedKey::ArrowRight),
            "Home" => Some(NamedKey::Home),
            "End" => Some(NamedKey::End),
            "Enter" => Some(NamedKey::Enter),
            "Space" => Some(NamedKey::Space),
            "PageDown" => Some(NamedKey::PageDown),
            _ => None,
        };
        let keys = match named {
            Some(key) => vec![Key::Named(key)],
            None => key
                .chars()
                .map(|letter| Key::Character(letter.to_string()))
                .collect(),
        };
        for key in keys {
            time += Duration::from_millis(100);
            dispatch(KeyEvent::with_mods(key, mods).with_time(time));
        }
    }
}

#[test]
fn tree_view_pattern_keys() {
    // Keys from the first item on, the item they lead to, and what is open then.
    let table = [
        ("Down", "notes", "work"),
        ("Down Down Down", "archive", "work"),
        ("Down Down Down Down", "archive", "work"),
        ("Up", "work", "work"),
        ("End", "archive", "work"),
        ("End Home", "work", "work"),
        ("PageDown", "work", "work"),
        ("Ctrl+Down", "work", "work"),
        // Right opens an item or goes into it, Left closes it or goes to the one around it.
        ("Right", "notes", "work"),
        ("Right Right", "notes", "notes work"),
        ("Right Right Right", "draft", "notes work"),
        ("Right Right Right Right", "draft", "notes work"),
        ("Right Right Right Left", "notes", "notes work"),
        ("Right Right Right Left Left", "notes", "work"),
        ("Right Left", "work", "work"),
        ("Left", "work", ""),
        ("Left Left", "work", ""),
        ("Left Right", "work", "work"),
        ("Left Down", "archive", ""),
        // Letters find an item in sight by its name.
        ("p", "people", "work"),
        ("a", "archive", "work"),
        ("p Right a", "ada", "people work"),
        ("p Right a a", "archive", "people work"),
        ("p Right ar", "archive", "people work"),
        ("d", "work", "work"),
        // The others on its level open with it.
        ("*", "work", "work"),
        ("Down *", "notes", "notes people work"),
        ("Enter", "work", ""),
        ("Enter Enter", "work", "work"),
    ];
    for (keys, active, open) in table {
        let mut runner = runner(state(TreeSelectionMode::Explicit));
        let first = with_id(&runner.dom().borrow(), runner.root(), "outline-item-work");
        runner.set_focus(first);
        press(keys, |key| drop(runner.dispatch_key(key)));
        assert_eq!(runner.state().tree.active(), Some(&active), "{keys}");
        assert_eq!(
            focused(&runner.dom().borrow(), runner.focus()),
            active,
            "{keys}"
        );
        let mut expanded = runner.state().tree.expanded.clone();
        expanded.sort_unstable();
        assert_eq!(expanded.join(" "), open, "{keys}");
    }
}

#[test]
fn tree_items_are_selected() {
    use TreeSelectionMode::{Explicit, FollowsFocus, Several};
    let table = [
        (Explicit, "Down", ""),
        (Explicit, "Down Space", "notes"),
        (Explicit, "Down Enter", "notes"),
        (Explicit, "Down Space Down Space", "people"),
        (Explicit, "Down Ctrl+a", ""),
        (FollowsFocus, "Down", "notes"),
        (FollowsFocus, "Down Shift+Down", "people"),
        (Several, "Down", ""),
        (Several, "Down Space Down Space", "notes people"),
        (Several, "Down Space Space", ""),
        (Several, "Down Space Shift+Down", "notes people"),
        (
            Several,
            "Down Space Down Down Shift+Space",
            "archive notes people",
        ),
        (Several, "Down Space Shift+Down Shift+Up", "notes"),
        (Several, "Ctrl+a", "archive notes people work"),
        (Several, "Ctrl+a Enter", "work"),
    ];
    for (mode, keys, selected) in table {
        let mut runner = runner(state(mode));
        let first = with_id(&runner.dom().borrow(), runner.root(), "outline-item-work");
        runner.set_focus(first);
        press(keys, |key| drop(runner.dispatch_key(key)));
        let picked: Vec<Id> = runner.state().tree.all_selected().copied().collect();
        assert_eq!(picked.join(" "), selected, "{mode:?}: {keys}");
    }
}

#[test]
fn a_press_picks_and_opens_the_item_it_is_on() {
    let mut runner = runner(state(TreeSelectionMode::Several));
    let mut told = Vec::new();
    let presses = [
        ("people", Modifiers::default()),
        (
            "grace",
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
        ),
        (
            "archive",
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        ),
    ];
    for (item, mods) in presses {
        let node = with_id(
            &runner.dom().borrow(),
            runner.root(),
            &format!("outline-item-{item}"),
        );
        let node = node.expect(item);
        told.extend(runner.dispatch_click(node, PointerClick::at((2.0, 2.0)).with_modifiers(mods)));
        assert_eq!(runner.focus(), Some(node), "{item}");
    }
    assert_eq!(
        told,
        [
            TreeEvent::Pressed("people"),
            TreeEvent::Pressed("grace"),
            TreeEvent::Pressed("archive"),
        ],
        "the items around it hear nothing of a press"
    );
    assert!(
        runner.state().tree.is_expanded(&"people"),
        "only its own press opens or closes it"
    );
    let picked: Vec<Id> = runner.state().tree.all_selected().copied().collect();
    assert_eq!(
        picked,
        ["archive", "grace"],
        "from the last one that was picked alone"
    );
}

#[test]
fn enter_is_heard_by_the_app() {
    let mut runner = runner(state(TreeSelectionMode::FollowsFocus));
    let stop = runner.tab_stops();
    runner.set_focus(stop.first().copied());
    let mut told = Vec::new();
    press("Down Down Enter Right Enter Space", |key| {
        told.extend(runner.dispatch_key(key))
    });
    assert_eq!(
        told,
        [TreeEvent::Entered("people"), TreeEvent::Entered("ada")]
    );
}

#[test]
fn tree_view_pattern_attributes() {
    let runner = runner(state(TreeSelectionMode::Several).with_selected("people"));
    let dom = runner.dom();
    let dom = dom.borrow();
    let tree = runner.root();
    let item = |id: &str| with_id(&dom, tree, &format!("outline-item-{id}"));
    let is = |node: NodeId, wants: &[(&str, Option<&str>)]| {
        for (name, value) in wants {
            assert_eq!(attr(&dom, node, name), *value, "{name}");
        }
    };
    is(
        tree,
        &[
            ("role", Some("tree")),
            ("aria-label", Some("Tree")),
            ("aria-multiselectable", Some("true")),
            ("tabindex", None),
        ],
    );
    is(
        item("work").expect("work"),
        &[
            ("role", Some("treeitem")),
            ("aria-labelledby", Some("outline-item-work-label")),
            ("aria-level", Some("1")),
            ("aria-posinset", Some("1")),
            ("aria-setsize", Some("2")),
            ("aria-expanded", Some("true")),
            ("aria-selected", Some("false")),
            ("tabindex", Some("-1")),
        ],
    );
    is(
        item("people").expect("people"),
        &[
            ("aria-level", Some("2")),
            ("aria-posinset", Some("2")),
            ("aria-setsize", Some("2")),
            ("aria-expanded", Some("false")),
            ("aria-selected", Some("true")),
            ("tabindex", Some("0")),
        ],
    );
    is(
        item("archive").expect("archive"),
        &[("aria-expanded", None)],
    );
    assert!(
        item("ada").is_none(),
        "what a closed item holds is not there"
    );
    let group = dom
        .parent(item("people").expect("people"))
        .expect("a group");
    is(group, &[("role", Some("group"))]);
    assert_eq!(runner.tab_stops(), [item("people").expect("people")]);
}

#[test]
fn an_item_that_goes_leaves_the_focus_to_the_one_around_it() {
    let mut runner = runner(state(TreeSelectionMode::Explicit).with_selected("people"));
    let people = with_id(&runner.dom().borrow(), runner.root(), "outline-item-people");
    runner.set_focus(people);
    runner.update(|app| app.tree.set_expanded(&"work", false));
    assert_eq!(runner.state().tree.active(), Some(&"work"));
    assert_eq!(focused(&runner.dom().borrow(), runner.focus()), "work");
    assert_eq!(
        runner.state().tree.selected(),
        Some(&"people"),
        "it is out of sight, not gone"
    );
}

#[test]
#[should_panic(expected = "duplicate identity in TreeItem hierarchy")]
fn two_items_with_one_name_are_refused() {
    let items = [TreeItem::new("a", "A").with_children([TreeItem::new("a", "A")])];
    TreeState::new().reconcile(&items);
}
