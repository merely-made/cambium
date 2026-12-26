use genet_scripted_dom::NodeId;

use super::*;
use crate::test_page::{Page, PageView};
use crate::{Modifiers, clickable, lens, map_action};

struct Form {
    combo: ComboBox<u32>,
    items: Vec<ListItem<u32>>,
    spec: FieldSpec,
    heard: Vec<ItemEvent<u32>>,
    entered: usize,
}

/// The combo box and a button after it.
fn view(form: &Form) -> PageView<Form> {
    let (items, spec) = (form.items.clone(), form.spec.clone());
    let combo = lens(
        move |combo: &mut ComboBox<u32>| combo_box(combo, &items, &spec),
        |form: &mut Form| &mut form.combo,
    );
    let combo = map_action(combo, |form: &mut Form, event| form.heard.push(event));
    let next = clickable(el("button", "Next"), |_: &mut Form, _| ());
    let around = on_key(
        el("div", (combo, next)),
        |form: &mut Form, event: KeyEvent| {
            let is_enter = matches!(event.key, Key::Named(NamedKey::Enter));
            form.entered += usize::from(is_enter && !event.prop.default_prevented());
        },
    );
    Box::new(around.focusable(false))
}

const PLACES: [&str; 6] = [
    "Bern",
    "Berlin",
    "New Haven",
    "New York",
    "Basel",
    "Haarlem",
];

/// New York is out of use.
fn page(combo: ComboBox<u32>) -> Page<Form> {
    let item = |(id, name): (u32, &&str)| ListItem::new(id, *name).disabled(*name == "New York");
    let form = Form {
        combo,
        items: (0..).zip(&PLACES).map(item).collect(),
        spec: FieldSpec::new("Place"),
        heard: Vec::new(),
        entered: 0,
    };
    let mut page = Page::new(form, view);
    let field = page.the("combobox");
    page.focus(field);
    page
}

fn combo(completion: Completion, matching: Matching) -> ComboBox<u32> {
    ComboBox::default().with_completion(completion, matching)
}

impl Page<Form> {
    fn combo(&self) -> &ComboBox<u32> {
        &self.state().combo
    }

    /// The options in the open list.
    fn options(&self) -> String {
        let names: Vec<_> = self
            .all("option")
            .iter()
            .map(|node| self.name(*node))
            .collect();
        names.join(" ")
    }

    /// The option that the field points at.
    fn pointed(&self) -> String {
        let pointed = self.named_by(self.the("combobox"), "aria-activedescendant");
        pointed.iter().map(|node| self.name(*node)).collect()
    }

    fn option(&self, name: &str) -> NodeId {
        self.find("option", name)
    }

    /// The text, and the value by its name.
    fn holds(&self) -> (&str, Option<&'static str>) {
        let value = self.combo().value().map(|id| PLACES[*id as usize]);
        (self.combo().text.text(), value)
    }

    fn says(&self) -> String {
        self.text(self.the("status"))
    }
}

#[test]
fn it_says_what_it_is_and_what_belongs_to_it() {
    let mut page = page(combo(Completion::List, Matching::Anywhere));
    let field = page.the("combobox");
    assert_eq!(page.name(field), "Place");
    let says = |page: &Page<Form>| {
        ["aria-expanded", "aria-autocomplete"].map(|name| page.attr(field, name).unwrap())
    };
    assert_eq!(says(&page), ["false", "list"]);
    page.press(NamedKey::ArrowDown);
    assert_eq!(says(&page), ["true", "list"]);
    let list = page.named_by(field, "aria-controls");
    assert_eq!(list, [page.the("listbox")]);
    assert_eq!(page.name(list[0]), "Place");
    assert_eq!(page.pointed(), "Bern");
    assert_eq!(page.runner.focus(), Some(field), "the focus stays");
    let button = page.find("button", "Options for Place");
    assert_eq!(page.attr(button, "aria-expanded").as_deref(), Some("true"));
    assert!(!page.runner.tab_stops().contains(&button));
}

#[test]
fn typing_finds_options_and_enter_takes_one() {
    let mut page = page(combo(Completion::List, Matching::Anywhere));
    page.type_in("ha");
    assert_eq!(page.options(), "New Haven Haarlem");
    assert_eq!(page.says(), "2 options");
    // The one that begins with it comes before the one that only has it in it.
    assert_eq!(page.pointed(), "Haarlem");
    page.press(NamedKey::ArrowUp);
    assert_eq!(page.pointed(), "New Haven");
    assert_eq!(page.holds(), ("ha", None));
    assert!(page.press(NamedKey::Enter));
    assert_eq!(page.holds(), ("New Haven", Some("New Haven")));
    assert_eq!(page.state().heard, [ItemEvent::Entered(2)]);
    assert_eq!(
        (page.options(), page.says()),
        (String::new(), String::new())
    );
    // With the list closed Enter is for the form.
    assert_eq!(page.state().entered, 0);
    page.press(NamedKey::Enter);
    assert_eq!(page.state().entered, 1);
}

#[test]
fn keys_open_and_close_it_and_go_through_it() {
    use NamedKey::{ArrowDown, ArrowUp, End, Enter, Escape, Home, PageDown, PageUp};
    let mut page = page(combo(Completion::None, Matching::Start));
    let none = Modifiers::default();
    let alt = Modifiers { alt: true, ..none };
    page.runner.update(|form| form.combo.page = 2);
    for (key, mods, pointed, is_open) in [
        (PageDown, none, "", false),
        (ArrowDown, alt, "", true),
        (ArrowDown, none, "Bern", true),
        (ArrowDown, none, "Berlin", true),
        (ArrowDown, none, "New Haven", true),
        (ArrowDown, none, "Basel", true),
        (PageUp, none, "New Haven", true),
        (Escape, none, "", false),
        (ArrowUp, none, "Haarlem", true),
        (ArrowDown, none, "Haarlem", true),
        // These are for the text.
        (Home, none, "Haarlem", true),
        (End, none, "Haarlem", true),
        (ArrowUp, alt, "", false),
        (ArrowDown, none, "Haarlem", true),
        (Enter, none, "", false),
    ] {
        page.press_with(key, mods);
        let state = (page.pointed(), page.combo().is_open());
        assert_eq!(state, (pointed.to_owned(), is_open), "{key:?} {mods:?}");
    }
    assert_eq!(page.holds(), ("Haarlem", Some("Haarlem")));
}

#[test]
fn the_rest_of_an_option_shows_behind_the_caret() {
    let mut page = page(combo(Completion::Both, Matching::Start).free());
    page.type_in("be");
    assert_eq!(page.combo().text.ghost(), "rn");
    assert_eq!(page.pointed(), "Bern");
    // It is not in the field yet.
    assert_eq!(page.holds(), ("be", None));
    page.type_in("rl");
    assert_eq!(page.combo().text.ghost(), "in");
    assert!(page.press(NamedKey::ArrowRight));
    assert_eq!(page.combo().text.text(), "berlin");
    // What was deleted does not come back at once.
    page.press(NamedKey::Backspace);
    let ghost = page.combo().text.ghost().to_owned();
    assert_eq!((page.pointed(), ghost), (String::new(), String::new()));
    page.type_in("n");
    page.press(NamedKey::Tab);
    assert_eq!(
        page.holds(),
        ("Berlin", Some("Berlin")),
        "it is written as the option is"
    );
    assert_eq!(page.runner.focus(), Some(page.find("button", "Next")));
}

#[test]
fn a_text_that_is_no_option_stays_or_is_refused() {
    for free in [true, false] {
        let mut page = page(ComboBox {
            free,
            ..combo(Completion::List, Matching::Anywhere)
        });
        page.type_in("bern");
        page.press(NamedKey::Escape);
        page.press(NamedKey::Enter);
        assert_eq!(page.holds(), ("Bern", Some("Bern")), "it is called that");
        page.type_in("ese");
        assert_eq!(
            (page.options(), page.says()),
            (String::new(), "No options".into())
        );
        let field = page.the("combobox");
        assert_eq!(page.attr(field, "aria-expanded").as_deref(), Some("false"));
        page.runner.set_focus(None);
        let (text, value) = page.holds();
        assert_eq!((text, value.is_none()), ("Bernese", free));
        assert_eq!(page.combo().is_refused(), !free);
        let wrong = page.attr(field, "aria-invalid").is_some();
        assert_eq!(wrong, !free);
        assert_eq!(page.description(field).is_empty(), free);
        // Escape brings the last option back, where there has to be one.
        page.focus(field);
        page.press(NamedKey::Escape);
        assert_eq!(page.holds().0, if free { "Bernese" } else { "Bern" });
    }
}

#[test]
fn a_press_takes_an_option_and_the_button_shows_them_all() {
    let mut page = page(combo(Completion::List, Matching::Start));
    page.type_in("ba");
    assert_eq!(page.options(), "Basel");
    let button = page.find("button", "Options for Place");
    page.click(button);
    assert_eq!(page.options(), "");
    page.click(button);
    assert_eq!(page.options(), PLACES.join(" "), "whatever is typed");
    page.click(page.option("New York"));
    assert!(page.combo().is_open(), "that one is out of use");
    page.click(page.option("Berlin"));
    assert_eq!(page.holds(), ("Berlin", Some("Berlin")));
    assert_eq!(page.state().heard, [ItemEvent::Pressed(1)]);
    page.press(NamedKey::ArrowDown);
    assert_eq!(
        (page.options(), page.pointed()),
        (PLACES.join(" "), "Berlin".into())
    );
    let berlin = page.option("Berlin");
    assert_eq!(page.attr(berlin, "aria-selected").as_deref(), Some("true"));
}

#[test]
fn an_app_can_look_for_the_options_itself() {
    let mut page = page(combo(Completion::List, Matching::ByApp));
    page.runner.update(|form| {
        form.items.clear();
        form.combo.loading = true;
    });
    page.type_in("sea");
    assert_eq!(
        (page.options(), page.says()),
        (String::new(), "Loading".into())
    );
    page.runner.update(|form| {
        form.items = vec![ListItem::new(4, "Basel").with_detail("on the Rhine")];
        form.combo.loading = false;
    });
    assert_eq!(page.options(), "Basel, on the Rhine");
    assert_eq!(page.says(), "1 option");
    page.press(NamedKey::ArrowDown);
    page.press(NamedKey::Enter);
    assert_eq!(page.holds(), ("Basel", Some("Basel")));
}

#[test]
fn what_is_out_of_use_or_fixed_does_not_open() {
    let mut page = page(combo(Completion::List, Matching::Anywhere));
    page.runner
        .update(|form| form.combo.text.set_read_only(true));
    page.press(NamedKey::ArrowDown);
    page.click(page.find("button", "Options for Place"));
    assert_eq!(page.options(), "");
    page.runner.update(|form| {
        form.combo.text.set_read_only(false);
        form.combo.set(Some(&ListItem::new(0, "Bern")));
        form.spec = FieldSpec::new("Place").disabled(true);
    });
    assert_eq!(page.holds(), ("Bern", Some("Bern")));
    let next = page.find("button", "Next");
    assert_eq!(page.runner.tab_stops(), [next]);
}
