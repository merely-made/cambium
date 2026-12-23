//! A form field in each of its states.
use cambium::{
    El, FieldSpec, GenetCtx, GenetElement, Key, KeyEvent, TextInput, View, el, form_field, lens,
};
use genet_scripted_dom::{NodeId, ScriptedDom};

use super::{CatalogRunner, assert_attr, attr, find_id, find_where, node_text};

const PASSWORD: &str = "correct horse";

pub struct Forms {
    name: TextInput,
    email: TextInput,
    password: TextInput,
    reference: TextInput,
    region: TextInput,
}

impl Default for Forms {
    fn default() -> Self {
        let mut password = TextInput::new(PASSWORD);
        password.set_secret(true);
        let mut reference = TextInput::new("CAT-014");
        reference.set_read_only(true);
        Self {
            name: TextInput::default(),
            email: TextInput::new("ada@"),
            password,
            reference,
            region: TextInput::new("North"),
        }
    }
}

fn email_error(email: &str) -> Option<&'static str> {
    let host = email.split_once('@').map_or("", |(_, host)| host);
    host.is_empty().then_some("Add the part after the @.")
}

fn row<V>(name: &str, field: V) -> El<V, Forms, ()>
where
    V: View<Forms, (), GenetCtx, Element = GenetElement>,
{
    el("div", field)
        .attr("id", format!("catalog-field-{name}"))
        .attr("class", "catalog-row")
}

pub fn view(_: &mut Forms) -> impl View<Forms, (), GenetCtx, Element = GenetElement> + use<> {
    el(
        "section",
        (
            el::<_, Forms, ()>("h2", "Form fields").attr("class", "catalog-label"),
            row(
                "name",
                lens(
                    |input: &mut TextInput| {
                        let spec = FieldSpec::new("Name")
                            .with_placeholder("Ada Lovelace")
                            .with_hint("As it should read on the card.")
                            .required(true);
                        form_field(input, &spec)
                    },
                    |forms: &mut Forms| &mut forms.name,
                ),
            ),
            row(
                "email",
                lens(
                    |input: &mut TextInput| {
                        let spec = FieldSpec::new("Email").with_error(email_error(input.text()));
                        form_field(input, &spec)
                    },
                    |forms: &mut Forms| &mut forms.email,
                ),
            ),
            row(
                "password",
                lens(
                    |input: &mut TextInput| form_field(input, &FieldSpec::new("Password")),
                    |forms: &mut Forms| &mut forms.password,
                ),
            ),
            row(
                "reference",
                lens(
                    |input: &mut TextInput| form_field(input, &FieldSpec::new("Reference")),
                    |forms: &mut Forms| &mut forms.reference,
                ),
            ),
            row(
                "region",
                lens(
                    |input: &mut TextInput| {
                        form_field(input, &FieldSpec::new("Region").disabled(true))
                    },
                    |forms: &mut Forms| &mut forms.region,
                ),
            ),
        ),
    )
    .attr("id", "form-fields-section")
    .attr("class", "catalog-section")
}

fn field(dom: &ScriptedDom, root: NodeId, name: &str) -> NodeId {
    let row = find_id(dom, root, &format!("catalog-field-{name}"));
    find_where(dom, row, &|dom, node| {
        attr(dom, node, "role") == Some("textbox")
    })
    .unwrap_or_else(|| panic!("the {name} row has a text field"))
}

/// The texts of the elements that an attribute of a field names.
fn named_by(dom: &ScriptedDom, root: NodeId, node: NodeId, name: &str) -> Vec<String> {
    attr(dom, node, name)
        .unwrap_or_default()
        .split_whitespace()
        .map(|id| node_text(dom, find_id(dom, root, id)))
        .collect()
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    for (name, label) in [
        ("name", "Name"),
        ("email", "Email"),
        ("password", "Password"),
        ("reference", "Reference"),
        ("region", "Region"),
    ] {
        let node = field(dom, root, name);
        assert_eq!(named_by(dom, root, node, "aria-labelledby"), [label]);
    }

    let name = field(dom, root, "name");
    assert_attr(dom, name, "aria-required", "true");
    assert_attr(dom, name, "aria-placeholder", "Ada Lovelace");
    assert_attr(dom, name, "data-cambium-text-value", "");
    assert_eq!(
        named_by(dom, root, name, "aria-describedby"),
        ["As it should read on the card."]
    );

    let email = field(dom, root, "email");
    assert_attr(dom, email, "aria-invalid", "true");
    assert_eq!(
        named_by(dom, root, email, "aria-describedby"),
        ["Add the part after the @."]
    );

    let mask = "\u{2022}".repeat(PASSWORD.len());
    let password = field(dom, root, "password");
    assert_attr(dom, password, "data-cambium-text-value", &mask);
    assert!(!dom.outer_html(root).contains(PASSWORD));

    assert_attr(dom, field(dom, root, "reference"), "aria-readonly", "true");
    let region = field(dom, root, "region");
    assert_attr(dom, region, "aria-disabled", "true");
    assert_attr(dom, region, "disabled", "");
}

pub fn run_interactions(runner: &mut CatalogRunner, forms: fn(&CatalogRunner) -> &Forms) {
    let root = runner.root();
    let mut type_into = |name: &str, letters: &str| {
        let node = field(&runner.dom().borrow(), root, name);
        runner.set_focus(Some(node));
        for letter in letters.chars() {
            runner.dispatch_key(KeyEvent::new(Key::Character(letter.into())));
        }
        node
    };
    let email = type_into("email", "home");
    type_into("password", "!");
    type_into("reference", "x");
    type_into("region", "x");

    let forms = forms(runner);
    assert_eq!(forms.email.text(), "ada@home");
    assert_eq!(forms.password.text(), format!("{PASSWORD}!"));
    assert_eq!(forms.reference.text(), "CAT-014", "it can be read only");
    assert_eq!(forms.region.text(), "North", "it is disabled");

    let dom = runner.dom();
    let dom = dom.borrow();
    assert_eq!(attr(&dom, email, "aria-invalid"), None);
    assert_eq!(attr(&dom, email, "aria-describedby"), None);
}
