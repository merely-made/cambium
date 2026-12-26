use genet_scripted_dom::NodeId;

use super::*;
use crate::test_page::{Page, PageView};
use crate::{Key, Modifiers, NamedKey, Pick, lens, map_action};

struct Form {
    list: ListBox<&'static str>,
    items: Vec<ListItem<&'static str>>,
    spec: FieldSpec,
    heard: Vec<ItemEvent<&'static str>>,
}

fn view(form: &Form) -> PageView<Form> {
    let (items, spec) = (form.items.clone(), form.spec.clone());
    let list = lens(
        move |list: &mut ListBox<&'static str>| list_box(list, &items, &spec),
        |form: &mut Form| &mut form.list,
    );
    Box::new(map_action(list, |form: &mut Form, event| {
        form.heard.push(event);
    }))
}

/// Two bulbs, two herbs of which one is out of use, and two in no group.
fn plants() -> Vec<ListItem<&'static str>> {
    vec![
        ListItem::new("garlic", "Garlic").in_group("Bulbs"),
        ListItem::new("onion", "Onion")
            .in_group("Bulbs")
            .with_detail("2 kinds"),
        ListItem::new("mint", "Mint")
            .in_group("Herbs")
            .disabled(true),
        ListItem::new("sage", "Sage").in_group("Herbs"),
        ListItem::new("oats", "Oats"),
        ListItem::new("beans", "Beans"),
    ]
}

fn page(mode: SelectionMode) -> Page<Form> {
    let form = Form {
        list: ListBox::new(mode).with_page(3),
        items: plants(),
        spec: FieldSpec::new("Plants").with_hint("For the south bed"),
        heard: Vec::new(),
    };
    Page::new(form, view)
}

const CTRL: Modifiers = Modifiers {
    ctrl: true,
    shift: false,
    alt: false,
    meta: false,
};
const SHIFT: Modifiers = Modifiers {
    ctrl: false,
    shift: true,
    ..CTRL
};
const BOTH: Modifiers = Modifiers {
    shift: true,
    ..CTRL
};

impl Page<Form> {
    fn option(&self, label: &str) -> NodeId {
        let options = self.all("option");
        let named = |node: &NodeId| self.name(*node).split(", ").next() == Some(label);
        options.into_iter().find(named).unwrap()
    }

    fn focused(&self) -> String {
        self.name(self.runner.focus().unwrap())
    }

    /// The labels of the options that say they are selected.
    fn selected(&self) -> String {
        let mut options = self.all("option");
        options.retain(|node| self.attr(*node, "aria-selected").as_deref() == Some("true"));
        let labels: Vec<_> = options.iter().map(|node| self.name(*node)).collect();
        labels.join(" ")
    }
}

#[test]
fn it_says_what_it_is_and_what_is_in_it() {
    let mut page = page(SelectionMode::Several);
    let list = page.the("listbox");
    assert_eq!(page.name(list), "Plants");
    assert_eq!(page.description(list), "For the south bed");
    assert_eq!(
        page.attr(list, "aria-multiselectable").as_deref(),
        Some("true")
    );
    let groups = page.all("group");
    let names: Vec<_> = groups.iter().map(|node| page.name(*node)).collect();
    assert_eq!(names, ["Bulbs", "Herbs"]);
    let held = page.within(groups[1]);
    assert!(held.contains(&page.option("Sage")) && !held.contains(&page.option("Oats")));
    assert_eq!(page.name(page.option("Onion")), "Onion, 2 kinds");
    let mint = page.option("Mint");
    assert_eq!(page.attr(mint, "aria-disabled").as_deref(), Some("true"));
    page.click(mint);
    assert_eq!(
        (page.selected(), page.state().heard.len()),
        (String::new(), 0)
    );
}

#[test]
fn keys_go_through_it_and_leave_out_what_is_out_of_use() {
    let mut page = page(SelectionMode::FollowsFocus);
    assert_eq!(page.runner.tab_stops(), [page.option("Garlic")]);
    page.press(NamedKey::Tab);
    for (key, focused) in [
        (NamedKey::ArrowDown, "Onion, 2 kinds"),
        (NamedKey::ArrowDown, "Sage"),
        (NamedKey::ArrowUp, "Onion, 2 kinds"),
        (NamedKey::End, "Beans"),
        (NamedKey::ArrowDown, "Beans"),
        (NamedKey::PageUp, "Sage"),
        (NamedKey::Home, "Garlic"),
        (NamedKey::PageDown, "Sage"),
    ] {
        assert!(page.press(key), "{key:?}");
        assert_eq!(page.focused(), focused, "{key:?}");
        assert_eq!(page.selected(), focused, "the selection goes along");
    }
    page.type_in("o");
    assert_eq!(page.focused(), "Oats");
    page.press(NamedKey::Enter);
    assert_eq!(page.state().heard, [ItemEvent::Entered("oats")]);
    // Tab comes back to where the keys had got to.
    page.runner.set_focus(None);
    assert_eq!(page.runner.tab_stops(), [page.option("Oats")]);
}

#[test]
fn one_item_is_selected_by_a_press_space_or_enter() {
    let mut page = page(SelectionMode::Explicit);
    let onion = page.option("Onion");
    page.click(onion);
    assert_eq!(page.state().heard, [ItemEvent::Pressed("onion")]);
    page.focus(onion);
    page.press(NamedKey::End);
    assert_eq!(
        (page.focused(), page.selected()),
        ("Beans".into(), "Onion, 2 kinds".into())
    );
    page.press(NamedKey::Space);
    assert_eq!(page.selected(), "Beans");
    page.press(NamedKey::Home);
    page.press(NamedKey::Enter);
    assert_eq!(page.state().list.selected(), Some(&"garlic"));
}

#[test]
fn several_items_are_selected_as_in_a_list_of_the_system() {
    use NamedKey::{ArrowDown, End, Home, Space};
    let mut page = page(SelectionMode::Several);
    page.focus(page.option("Garlic"));
    let none = Modifiers::default();
    for (key, mods, selected) in [
        (Space, none, "Garlic"),
        (ArrowDown, none, "Garlic"),
        (ArrowDown, SHIFT, "Garlic Onion, 2 kinds Sage"),
        (End, none, "Garlic Onion, 2 kinds Sage"),
        (Space, none, "Garlic Onion, 2 kinds Sage Beans"),
        (Home, BOTH, "Garlic Onion, 2 kinds Sage Oats Beans"),
        (Space, none, "Onion, 2 kinds Sage Oats Beans"),
    ] {
        page.press_with(key, mods);
        assert_eq!(page.selected(), selected, "{key:?} {mods:?}");
    }
    page.key(KeyEvent::with_mods(Key::Character("a".into()), CTRL));
    assert_eq!(
        page.state().list.all_selected().len(),
        5,
        "all but the one out of use"
    );
    let (sage, oats) = (page.option("Sage"), page.option("Oats"));
    page.click(sage);
    assert_eq!(page.selected(), "Sage");
    page.runner
        .dispatch_click(oats, PointerClick::at((1.0, 1.0)).with_modifiers(CTRL));
    assert_eq!(page.selected(), "Sage Oats");
}

#[test]
fn what_is_selected_outlives_a_search_and_the_focus_finds_an_item() {
    let mut page = page(SelectionMode::Several);
    page.focus(page.option("Beans"));
    page.press(NamedKey::Space);
    page.runner.update(|form| form.items.truncate(4));
    assert_eq!(page.focused(), "Garlic", "beans had it");
    assert_eq!(page.selected(), "");
    page.runner.update(|form| form.items.clear());
    let list = page.the("listbox");
    assert_eq!(
        page.runner.focus(),
        Some(list),
        "it still can be left with Tab"
    );
    assert_eq!(page.text(list), "No items");
    assert_eq!(page.description(list), "No items For the south bed");
    page.runner.update(|form| form.items = plants());
    assert_eq!(page.selected(), "Beans");
    page.runner.update(|form| {
        let all = ["garlic", "onion"];
        form.list.selection_mut().select(Pick::Only, all[1], all);
    });
    assert_eq!(page.selected(), "Onion, 2 kinds");
}

#[test]
fn its_label_leads_into_it() {
    let mut page = page(SelectionMode::Explicit);
    let list = page.the("listbox");
    let label = page.named_by(list, "aria-labelledby")[0];
    page.runner.dispatch_press(label);
    assert_eq!(page.focused(), "Garlic");
    page.runner
        .update(|form| form.spec = form.spec.clone().disabled(true));
    assert_eq!(page.runner.tab_stops(), []);
    page.click(page.option("Oats"));
    assert_eq!(page.selected(), "");
}
