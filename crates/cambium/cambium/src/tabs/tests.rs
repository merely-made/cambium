use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

use super::*;
use crate::{DomHandle, GenetAppRunner, Key, KeyEvent, NamedKey, PointerClick};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Closed(usize);
impl crate::Action for Closed {}

fn attr_of<'a>(dom: &'a ScriptedDom, node: NodeId, name: &str) -> Option<&'a str> {
    dom.attribute(node, &Namespace::default(), &LocalName::from(name))
}

fn find_attr(dom: &ScriptedDom, root: NodeId, name: &str, value: &str) -> Option<NodeId> {
    if attr_of(dom, root, name) == Some(value) {
        return Some(root);
    }
    dom.dom_children(root)
        .find_map(|child| find_attr(dom, child, name, value))
}

fn dom_handle() -> DomHandle {
    Rc::new(RefCell::new(ScriptedDom::new()))
}

fn items() -> Vec<TabItem> {
    vec![
        TabItem::from("One"),
        TabItem::new("Two")
            .with_key("two")
            .with_accent(TabAccentColors::new([1, 2, 3], [250, 251, 252])),
    ]
}

#[test]
fn a_marked_tab_hides_its_glyph_and_announces_its_state() {
    let dom = dom_handle();
    let runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| {
            tab_strip_items::<()>(
                s,
                &[
                    TabItem::from("One"),
                    TabItem::new("Two").with_mark(TabMark::Modified),
                ],
            )
        },
        TabStrip::new(0),
    );
    let dom = dom.borrow();
    let root = runner.root();
    let mark = find_attr(&dom, root, "data-mark", "modified").expect("the mark is drawn");
    assert_eq!(attr_of(&dom, mark, "class"), Some("tab-mark"));
    assert_eq!(attr_of(&dom, mark, "aria-hidden"), Some("true"));
    let tab = dom.parent(mark).expect("the mark sits in its tab");
    assert_eq!(attr_of(&dom, tab, "role"), Some("tab"));
    assert_eq!(
        attr_of(&dom, tab, "aria-description"),
        Some("Unsaved changes")
    );
    assert_eq!(
        dom.outer_html(root).matches("aria-description").count(),
        1,
        "only the marked tab carries a description"
    );
}

#[test]
fn a_tab_face_sits_before_the_label_and_is_hidden() {
    let dom = dom_handle();
    let runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| {
            tab_strip_items::<()>(
                s,
                &[
                    TabItem::new("Notes").with_face("face:6e"),
                    TabItem::from("Plain"),
                ],
            )
        },
        TabStrip::new(0),
    );
    let dom = dom.borrow();
    let root = runner.root();
    let face = find_attr(&dom, root, "src", "face:6e").expect("the face is drawn");
    assert_eq!(attr_of(&dom, face, "class"), Some(crate::FACE_CLASS));
    assert_eq!(attr_of(&dom, face, "aria-hidden"), Some("true"));
    assert_eq!(attr_of(&dom, face, "alt"), Some(""));
    let tab = dom.parent(face).expect("the face sits in its tab");
    assert_eq!(attr_of(&dom, tab, "role"), Some("tab"));
    assert_eq!(dom.dom_children(tab).next(), Some(face), "face first");
    assert!(dom.outer_html(tab).contains("Notes"));
    assert_eq!(dom.outer_html(root).matches("<img").count(), 1);
}

#[test]
fn new_holds_selection() {
    assert_eq!(TabStrip::new(2).selected, 2);
    assert_eq!(TabStrip::default().selected, 0);
    assert_eq!(TabStrip::default().label, "Tabs");
    assert_eq!(TabStrip::new(0).with_label("Roster").label, "Roster");
    assert!(!TabStrip::default().current);
    assert!(TabStrip::new(0).with_current(true).current);
}

#[test]
fn step_wraps_both_ways() {
    let mut s = TabStrip::new(0);
    s.step(-1, 4);
    assert_eq!(s.selected, 3, "left from the first wraps to the last");
    s.step(1, 4);
    assert_eq!(s.selected, 0, "right from the last wraps to the first");
    s.step(2, 4);
    assert_eq!(s.selected, 2);
}

#[test]
fn step_is_inert_without_tabs_and_clamps_a_stale_selection() {
    let mut s = TabStrip::new(3);
    s.step(1, 0);
    assert_eq!(s.selected, 3, "no tabs: the selection is left alone");
    let mut s = TabStrip::new(9);
    s.step(1, 3);
    assert_eq!(s.selected, 0);
}

#[test]
fn a_label_strip_keeps_the_dom_it_always_had() {
    let dom = dom_handle();
    let runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| tab_strip::<()>(s, &["One", "Two"]),
        TabStrip::new(1).with_label("Roster"),
    );
    assert_eq!(
        dom.borrow().outer_html(runner.root()),
        "<div role=\"tablist\" class=\"tablist\" aria-label=\"Roster\">\
             <div role=\"tab\" aria-selected=\"false\" tabindex=\"-1\" class=\"tab\" data-cambium-focusable=\"true\">One</div>\
             <div role=\"tab\" aria-selected=\"true\" tabindex=\"0\" class=\"tab selected\" data-cambium-focusable=\"true\">Two</div>\
             </div>",
    );

    let items = dom_handle();
    let over_items = GenetAppRunner::new(
        items.clone(),
        |s: &TabStrip| tab_strip_items::<()>(s, &[TabItem::from("One"), TabItem::from("Two")]),
        TabStrip::new(1).with_label("Roster"),
    );
    assert_eq!(
        items.borrow().outer_html(over_items.root()),
        dom.borrow().outer_html(runner.root()),
    );
}

#[test]
fn the_current_strip_is_marked_on_the_tablist() {
    let dom = dom_handle();
    let runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| tab_strip::<()>(s, &["One"]),
        TabStrip::new(0).with_current(true),
    );
    let dom = dom.borrow();
    let root = runner.root();
    assert_eq!(attr_of(&dom, root, "aria-current"), Some("true"));
    assert_eq!(attr_of(&dom, root, "class"), Some("tablist current"));

    let plain = dom_handle();
    let plain_runner = GenetAppRunner::new(
        plain.clone(),
        |s: &TabStrip| tab_strip::<()>(s, &["One"]),
        TabStrip::new(0),
    );
    let plain = plain.borrow();
    let root = plain_runner.root();
    assert_eq!(attr_of(&plain, root, "aria-current"), None);
    assert_eq!(attr_of(&plain, root, "class"), Some("tablist"));
}

#[test]
fn an_item_carries_its_key_and_paints_its_accent() {
    let dom = dom_handle();
    let runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| tab_strip_items::<()>(s, &items()),
        TabStrip::new(0),
    );
    let dom = dom.borrow();
    let root = runner.root();
    let keyed = find_attr(&dom, root, "data-tabkey", "two").expect("the keyed tab");
    assert_eq!(attr_of(&dom, keyed, "role"), Some("tab"));
    assert_eq!(
        attr_of(&dom, keyed, "style"),
        Some("background-color: rgb(1, 2, 3); color: rgb(250, 251, 252);"),
    );
    let plain = find_attr(&dom, root, "class", "tab selected").expect("the first tab");
    assert_eq!(attr_of(&dom, plain, "data-tabkey"), None);
    assert_eq!(attr_of(&dom, plain, "style"), None);
}

#[test]
fn a_closable_tab_carries_a_close_control() {
    let dom = dom_handle();
    let runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| tab_strip_closable(s, &items(), Closed),
        TabStrip::new(0),
    );
    let dom = dom.borrow();
    let close = find_attr(&dom, runner.root(), "aria-label", "Close Two").expect("close");
    assert_eq!(attr_of(&dom, close, "role"), Some("button"));
    assert_eq!(attr_of(&dom, close, "class"), Some("tab-close"));
    let around = find_attr(&dom, runner.root(), "data-tabkey", "two").expect("the second tab");
    let tab = find_attr(&dom, around, "role", "tab").expect("the tab itself");
    let id = attr_of(&dom, tab, "id")
        .expect("the tab has an id")
        .to_owned();
    assert_eq!(
        dom.outer_html(around),
        format!(
            "<div class=\"tab\" data-tabkey=\"two\" \
             style=\"background-color: rgb(1, 2, 3); color: rgb(250, 251, 252);\" \
             data-cambium-focus-for=\"{id}\">\
             <span role=\"tab\" aria-selected=\"false\" tabindex=\"-1\" class=\"tab-main\" \
             id=\"{id}\" data-cambium-focusable=\"true\">Two</span>\
             <span class=\"tab-close\" role=\"button\" aria-label=\"Close Two\" tabindex=\"-1\" \
             data-cambium-focus-for=\"{id}\" data-cambium-focusable=\"true\">\u{00d7}</span>\
             </div>"
        ),
        "the button is beside what is read as the tab"
    );
}

#[test]
fn a_close_reports_its_index_and_leaves_the_selection_alone() {
    let dom = dom_handle();
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| tab_strip_closable(s, &items(), Closed),
        TabStrip::new(0),
    );
    let close = find_attr(&dom.borrow(), runner.root(), "aria-label", "Close Two")
        .expect("the second tab's close");
    let actions = runner.dispatch_click(close, PointerClick::at((1.0, 1.0)));
    assert_eq!(actions, [Closed(1)]);
    assert_eq!(
        runner.state().selected,
        0,
        "the close stops propagation, so it does not also activate its tab"
    );
    runner.set_focus(Some(close));
    assert_eq!(
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter))),
        [Closed(1)]
    );
    assert_eq!(
        runner.state().selected,
        0,
        "keyboard close preserves background focus too"
    );
}

#[test]
fn clicking_a_tab_selects_it_and_reports_nothing() {
    let dom = dom_handle();
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| tab_strip_closable(s, &items(), Closed),
        TabStrip::new(0),
    );
    let second =
        find_attr(&dom.borrow(), runner.root(), "data-tabkey", "two").expect("the second tab");
    let actions = runner.dispatch_click(second, PointerClick::at((1.0, 1.0)));
    assert!(
        actions.is_empty(),
        "activation is a state change, not an action"
    );
    assert_eq!(runner.state().selected, 1);
}

#[derive(Default)]
struct Notes {
    open: Vec<&'static str>,
    strip: TabStrip,
}

fn notes(manual: bool) -> Notes {
    Notes {
        open: vec!["One", "Two", "Three"],
        strip: TabStrip::new(1).with_activation(match manual {
            true => TabActivation::Manual,
            false => TabActivation::Automatic,
        }),
    }
}

type NotesView = Box<dyn crate::AnyView<Notes, (), GenetCtx, GenetElement>>;
type NotesRunner = GenetAppRunner<Notes, fn(&Notes) -> NotesView, NotesView>;

/// The tab that was open is gone after a close, and the one before it is open then.
fn notes_view(notes: &Notes) -> NotesView {
    let items: Vec<TabItem> = notes.open.iter().map(|name| TabItem::new(*name)).collect();
    Box::new(tab_bar_view(
        notes.strip.bar(&items),
        |notes: &mut Notes, at| notes.strip.selected = at,
        Some(|notes: &mut Notes, at: usize| {
            notes.open.remove(at);
            if notes.strip.selected >= at {
                notes.strip.selected = notes.strip.selected.saturating_sub(1);
            }
        }),
    ))
}

fn open_notes(manual: bool) -> NotesRunner {
    NotesRunner::new(dom_handle(), notes_view, notes(manual))
}

/// What has the focus, by its text, or by its label if it has one.
fn focused(runner: &NotesRunner) -> Option<String> {
    let dom = runner.dom();
    let dom = dom.borrow();
    let focus = runner.focus()?;
    let label = attr_of(&dom, focus, "aria-label").map(str::to_owned);
    label.or_else(|| {
        let text = dom.dom_children(focus).next()?;
        dom.text(text).map(str::to_owned)
    })
}

fn press_keys(runner: &mut NotesRunner, keys: &[NamedKey]) {
    for key in keys {
        runner.dispatch_key(KeyEvent::new(Key::Named(*key)));
    }
}

#[test]
fn keys_go_through_the_tabs_and_to_the_close_button() {
    use NamedKey::{ArrowDown, ArrowLeft, ArrowRight, End, Home, Tab};
    for (keys, selected, focus) in [
        (&[][..], 1, "Two"),
        (&[ArrowRight][..], 2, "Three"),
        (&[ArrowRight, ArrowRight], 0, "One"),
        (&[ArrowLeft, ArrowLeft], 2, "Three"),
        (&[Home], 0, "One"),
        (&[End], 2, "Three"),
        (&[ArrowDown], 1, "Two"),
        // The button beside the tab is the next stop, and leads to the tabs around it.
        (&[Tab], 1, "Close Two"),
        (&[Tab, ArrowRight], 2, "Three"),
        (&[Tab, ArrowLeft], 0, "One"),
        (&[Tab, Tab], 1, "Two"),
    ] {
        let mut runner = open_notes(false);
        press_keys(&mut runner, &[Tab]);
        press_keys(&mut runner, keys);
        assert_eq!(runner.state().strip.selected, selected, "{keys:?}");
        assert_eq!(focused(&runner).as_deref(), Some(focus), "{keys:?}");
    }
}

#[test]
fn a_manual_strip_opens_a_tab_on_enter_or_space() {
    use NamedKey::{ArrowRight, Enter, Space, Tab};
    let mut runner = open_notes(true);
    press_keys(&mut runner, &[Tab, ArrowRight]);
    assert_eq!(focused(&runner).as_deref(), Some("Three"));
    assert_eq!(runner.state().strip.selected, 1);
    press_keys(&mut runner, &[Enter]);
    assert_eq!(runner.state().strip.selected, 2);
    press_keys(&mut runner, &[ArrowRight, Space]);
    assert_eq!(runner.state().strip.selected, 0);
}

#[test]
fn a_closed_tab_leaves_the_focus_on_the_tabs() {
    use NamedKey::{ArrowLeft, ArrowRight, Delete, Enter, Space, Tab};
    for (manual, keys, open, focus) in [
        // The tab that is open then.
        (false, &[Delete][..], &["One", "Three"][..], "One"),
        (false, &[Tab, Enter], &["One", "Three"], "One"),
        (false, &[Tab, Space], &["One", "Three"], "One"),
        (false, &[Tab, Delete], &["One", "Three"], "One"),
        // One that was not open: the next one, or the last.
        (true, &[ArrowLeft, Delete], &["Two", "Three"], "Two"),
        (true, &[ArrowRight, Delete], &["One", "Two"], "Two"),
    ] {
        let mut runner = open_notes(manual);
        press_keys(&mut runner, &[Tab]);
        press_keys(&mut runner, keys);
        assert_eq!(runner.state().open, open, "{keys:?}");
        assert_eq!(focused(&runner).as_deref(), Some(focus), "{keys:?}");
    }
    // Nothing is left to have it.
    let mut runner = open_notes(false);
    press_keys(&mut runner, &[Tab, Delete, Delete, Delete]);
    assert!(runner.state().open.is_empty());
    assert_eq!(runner.focus(), None);
}

#[test]
fn a_press_beside_the_label_or_on_the_button_focuses_the_tab() {
    let mut runner = open_notes(false);
    let button = find_attr(
        &runner.dom().borrow(),
        runner.root(),
        "aria-label",
        "Close Three",
    );
    let button = button.expect("the button");
    let around = runner
        .dom()
        .borrow()
        .parent(button)
        .expect("the tab around it");
    for pressed in [around, button] {
        runner.set_focus(None);
        runner.note_press(pressed);
        assert_eq!(focused(&runner).as_deref(), Some("Three"));
        assert_eq!(runner.state().strip.selected, 1, "no click yet");
    }
    runner.dispatch_click(button, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.state().open, ["One", "Two"]);
    assert_eq!(focused(&runner).as_deref(), Some("Two"), "it is open");
}

#[test]
fn a_strip_without_a_selected_tab_can_be_reached() {
    let mut runner = open_notes(false);
    runner.update(|notes| notes.strip.selected = 9);
    press_keys(&mut runner, &[NamedKey::Tab]);
    assert_eq!(focused(&runner).as_deref(), Some("One"));
}

#[test]
fn a_vertical_strip_says_so_and_goes_up_and_down() {
    let dom = dom_handle();
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| tab_strip::<()>(s, &["One", "Two"]),
        TabStrip::new(0).with_orientation(Orientation::Vertical),
    );
    let root = runner.root();
    assert_eq!(
        attr_of(&dom.borrow(), root, "aria-orientation"),
        Some("vertical")
    );
    for (key, selected) in [
        (NamedKey::ArrowRight, 0),
        (NamedKey::ArrowDown, 1),
        (NamedKey::ArrowUp, 0),
    ] {
        let first = runner.tab_stops()[0];
        runner.set_focus(Some(first));
        runner.dispatch_key(KeyEvent::new(Key::Named(key)));
        assert_eq!(runner.state().selected, selected, "{key:?}");
    }
}

#[test]
fn a_tab_and_its_panel_can_name_each_other() {
    let dom = dom_handle();
    let runner = GenetAppRunner::new(
        dom.clone(),
        |s: &TabStrip| {
            let one = TabItem::new("One").with_id("one").controls("panel-one");
            tab_strip_items::<()>(s, &[one, TabItem::from("Two")])
        },
        TabStrip::new(0),
    );
    let dom = dom.borrow();
    let one = find_attr(&dom, runner.root(), "id", "one").expect("the tab has its id");
    assert_eq!(attr_of(&dom, one, "aria-controls"), Some("panel-one"));
}
