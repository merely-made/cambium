//! Fields for numbers, a search and a password.
use cambium::{
    El, FieldSpec, GenetCtx, GenetElement, Key, KeyEvent, NamedKey, NumberField, NumberFormat,
    PasswordField, PointerClick, SearchField, TextInput, ValueRange, View, el, lens, number_field,
    password_field, search_field,
};
use genet_scripted_dom::{NodeId, ScriptedDom};

use super::{CatalogRunner, assert_attr, attr, find_id, find_where, node_text};

const PASSPHRASE: &str = "moss under snow";

pub struct Entries {
    width: NumberField,
    tries: NumberField,
    copies: NumberField,
    search: SearchField,
    passphrase: PasswordField,
}

impl Default for Entries {
    fn default() -> Self {
        let pixels = NumberFormat {
            unit: "px".into(),
            ..NumberFormat::default()
        };
        let widths = ValueRange::new(40.0, 400.0).with_steps(5.0, 50.0);
        let mut tries = NumberField::new(ValueRange::new(1.0, 9.0), None);
        tries.text = TextInput::new("many");
        tries.commit();
        let mut passphrase = PasswordField::default();
        passphrase.text = TextInput::new(PASSPHRASE);
        passphrase.show(false);
        Self {
            width: NumberField::new(widths, Some(120.0)).with_format(pixels),
            tries,
            copies: NumberField::new(ValueRange::new(1.0, 99.0), Some(2.0)),
            search: SearchField {
                text: TextInput::new("moss"),
                ..SearchField::default()
            },
            passphrase,
        }
    }
}

fn row<V>(name: &str, field: V) -> El<V, Entries, ()>
where
    V: View<Entries, (), GenetCtx, Element = GenetElement>,
{
    el("div", field)
        .attr("id", format!("catalog-entry-{name}"))
        .attr("class", "catalog-row")
}

pub fn view(_: &mut Entries) -> impl View<Entries, (), GenetCtx, Element = GenetElement> + use<> {
    let width = lens(
        |field: &mut NumberField| {
            let spec = FieldSpec::new("Column width").with_hint("From 40 to 400 px.");
            number_field(field, &spec)
        },
        |state: &mut Entries| &mut state.width,
    );
    let tries = lens(
        |field: &mut NumberField| number_field(field, &FieldSpec::new("Tries")),
        |state: &mut Entries| &mut state.tries,
    );
    let copies = lens(
        |field: &mut NumberField| number_field(field, &FieldSpec::new("Copies").disabled(true)),
        |state: &mut Entries| &mut state.copies,
    );
    let search = lens(
        |field: &mut SearchField| search_field(field, &FieldSpec::new("Search the notes")),
        |state: &mut Entries| &mut state.search,
    );
    let passphrase = lens(
        |field: &mut PasswordField| password_field(field, &FieldSpec::new("Passphrase")),
        |state: &mut Entries| &mut state.passphrase,
    );
    let title = el::<_, Entries, ()>("h2", "Numbers, a search and a passphrase");
    el(
        "section",
        (
            title.attr("class", "catalog-label"),
            row("width", width),
            row("tries", tries),
            row("copies", copies),
            row("search", search),
            row("passphrase", passphrase),
        ),
    )
    .attr("id", "entries-section")
    .attr("class", "catalog-section")
}

fn field(dom: &ScriptedDom, root: NodeId, name: &str, role: &str) -> NodeId {
    let row = find_id(dom, root, &format!("catalog-entry-{name}"));
    find_where(dom, row, &|dom, node| attr(dom, node, "role") == Some(role))
        .unwrap_or_else(|| panic!("the {name} row has a {role}"))
}

fn button(dom: &ScriptedDom, root: NodeId, name: &str) -> NodeId {
    find_where(dom, root, &|dom, node| {
        attr(dom, node, "aria-label") == Some(name)
    })
    .unwrap_or_else(|| panic!("a button called {name}"))
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    let width = field(dom, root, "width", "spinbutton");
    for (name, value) in [
        ("aria-valuemin", "40"),
        ("aria-valuenow", "120"),
        ("aria-valuemax", "400"),
    ] {
        assert_attr(dom, width, name, value);
    }
    let said = attr(dom, width, "aria-describedby").unwrap_or_default();
    let said = said
        .split_whitespace()
        .map(|id| node_text(dom, find_id(dom, root, id)));
    let mut said: Vec<_> = said.collect();
    said.sort_unstable();
    assert_eq!(said, ["From 40 to 400 px.", "px"]);

    let tries = field(dom, root, "tries", "spinbutton");
    assert_attr(dom, tries, "aria-invalid", "true");
    assert_eq!(attr(dom, tries, "aria-valuenow"), None);
    let copies = field(dom, root, "copies", "spinbutton");
    assert_attr(dom, copies, "aria-disabled", "true");
    assert_attr(dom, button(dom, root, "Increase Copies"), "disabled", "");

    field(dom, root, "search", "searchbox");
    let clear = button(dom, root, "Clear Search the notes");
    assert_attr(dom, clear, "tabindex", "-1");
    let show = button(dom, root, "Show Passphrase");
    assert_attr(dom, show, "aria-pressed", "false");
    assert!(!dom.outer_html(root).contains(PASSPHRASE));
}

pub fn run_interactions(runner: &mut CatalogRunner, state: fn(&CatalogRunner) -> &Entries) {
    let root = runner.root();
    let the = |runner: &CatalogRunner, name: &str, role: &str| {
        field(&runner.dom().borrow(), root, name, role)
    };
    let press = |runner: &mut CatalogRunner, key: Key| {
        runner.dispatch_key(KeyEvent::new(key));
    };
    let click = |runner: &mut CatalogRunner, name: &str| {
        let node = button(&runner.dom().borrow(), root, name);
        runner.dispatch_click(node, PointerClick::at((4.0, 4.0)));
    };

    let width = the(runner, "width", "spinbutton");
    runner.set_focus(Some(width));
    press(runner, Key::Named(NamedKey::ArrowUp));
    press(runner, Key::Named(NamedKey::PageUp));
    assert_eq!(state(runner).width.value(), Some(175.0));
    click(runner, "Decrease Column width");
    assert_eq!(state(runner).width.value(), Some(170.0));
    press(runner, Key::Named(NamedKey::End));
    press(runner, Key::Named(NamedKey::Backspace));
    runner.set_focus(None);
    assert_eq!(
        state(runner).width.value(),
        Some(40.0),
        "it holds to its range"
    );

    let search = the(runner, "search", "searchbox");
    runner.set_focus(Some(search));
    press(runner, Key::Named(NamedKey::Escape));
    assert_eq!(state(runner).search.text.text(), "");

    click(runner, "Show Passphrase");
    let passphrase = the(runner, "passphrase", "textbox");
    let shown = node_text(&runner.dom().borrow(), passphrase);
    assert_eq!(shown, PASSPHRASE);
    click(runner, "Show Passphrase");
    assert!(!state(runner).passphrase.is_shown());
}
