use super::*;
use crate::{
    AnyView, CompositionEvent, DomHandle, GenetAppRunner, Key, KeyEvent, MASK, NamedKey,
    SECRET_ATTRIBUTE, lens,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use std::cell::RefCell;
use std::rc::Rc;

struct Form {
    text: TextInput,
    spec: FieldSpec,
    bare: bool,
}

type Child = Box<dyn AnyView<Form, (), GenetCtx, GenetElement>>;
type Logic = fn(&Form) -> Child;
type Runner = GenetAppRunner<Form, Logic, Child>;

fn page(form: &Form) -> Child {
    let (spec, bare) = (form.spec.clone(), form.bare);
    let field = lens(
        move |text: &mut TextInput| -> Box<dyn AnyView<TextInput, (), GenetCtx, GenetElement>> {
            if bare {
                Box::new(text_field_with(text, &spec))
            } else {
                Box::new(form_field(text, &spec))
            }
        },
        |form: &mut Form| &mut form.text,
    );
    let other = lens(
        |text: &mut TextInput| form_field(text, &FieldSpec::new("Other")),
        |form: &mut Form| &mut form.text,
    );
    Box::new(el("div", (field, other)))
}

fn open(text: TextInput, spec: FieldSpec, bare: bool) -> (Runner, DomHandle) {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let form = Form { text, spec, bare };
    (Runner::new(dom.clone(), page as Logic, form), dom)
}

fn attr(dom: &DomHandle, node: NodeId, name: &str) -> Option<String> {
    let dom = dom.borrow();
    dom.attribute(node, &Namespace::from(""), &LocalName::from(name))
        .map(str::to_owned)
}

fn all(dom: &DomHandle, root: NodeId) -> Vec<NodeId> {
    let mut found = vec![root];
    let mut at = 0;
    while at < found.len() {
        let children: Vec<_> = dom.borrow().dom_children(found[at]).collect();
        found.extend(children);
        at += 1;
    }
    found
}

fn with(dom: &DomHandle, root: NodeId, name: &str, value: &str) -> Vec<NodeId> {
    let mut nodes = all(dom, root);
    nodes.retain(|&node| attr(dom, node, name).as_deref() == Some(value));
    nodes
}

fn text_of(dom: &DomHandle, node: NodeId) -> String {
    let nodes = all(dom, node);
    let dom = dom.borrow();
    nodes.iter().filter_map(|&node| dom.text(node)).collect()
}

fn field(runner: &Runner, dom: &DomHandle) -> NodeId {
    with(dom, runner.root(), "role", "textbox")[0]
}

/// The texts an attribute of the field points at, in its order.
fn named_by(runner: &Runner, dom: &DomHandle, attribute: &str) -> Vec<String> {
    let ids = attr(dom, field(runner, dom), attribute).unwrap_or_default();
    ids.split_ascii_whitespace()
        .map(|id| {
            let parts = with(dom, runner.root(), "id", id);
            assert_eq!(parts.len(), 1, "one element is {id}");
            text_of(dom, parts[0])
        })
        .collect()
}

fn letter(letter: &str) -> KeyEvent {
    KeyEvent::new(Key::Character(letter.into()))
}

fn compose(text: &str) -> KeyEvent {
    KeyEvent::new(Key::Composition(CompositionEvent::Preedit {
        text: text.into(),
        selection: None,
    }))
}

/// Every text and attribute value in the document.
fn everything(dom: &DomHandle, root: NodeId) -> Vec<String> {
    let nodes = all(dom, root);
    let dom = dom.borrow();
    let texts = nodes
        .iter()
        .filter_map(|&node| dom.text(node).map(str::to_owned));
    let values = nodes.iter().flat_map(|&node| {
        dom.attributes(node)
            .map(|attribute| attribute.value.to_owned())
    });
    texts.chain(values).collect()
}

#[test]
fn a_field_is_tied_to_its_label_hint_and_error() {
    let spec = FieldSpec::new("Email")
        .with_hint("We never share it.")
        .required(true);
    let (mut runner, dom) = open(TextInput::default(), spec, false);
    assert_eq!(named_by(&runner, &dom, "aria-labelledby"), ["Email*"]);
    assert_eq!(
        named_by(&runner, &dom, "aria-describedby"),
        ["We never share it."]
    );
    let on = |runner: &Runner, name| attr(&dom, field(runner, &dom), name);
    assert_eq!(on(&runner, "aria-required").as_deref(), Some("true"));
    assert_eq!(on(&runner, "aria-invalid"), None);
    assert!(with(&dom, runner.root(), "role", "alert").is_empty());
    let label = on(&runner, "aria-labelledby");

    runner.update(|form| form.spec.error = Some("Add an @.".into()));
    assert_eq!(
        named_by(&runner, &dom, "aria-describedby"),
        ["We never share it.", "Add an @."]
    );
    assert_eq!(on(&runner, "aria-invalid").as_deref(), Some("true"));
    assert_eq!(on(&runner, "aria-labelledby"), label, "ids stay");
    let alerts = with(&dom, runner.root(), "role", "alert");
    assert_eq!(text_of(&dom, alerts[0]), "Add an @.");

    runner.update(|form| form.spec.error = None);
    assert_eq!(
        named_by(&runner, &dom, "aria-describedby"),
        ["We never share it."]
    );
    assert_eq!(on(&runner, "aria-invalid"), None);
}

#[test]
fn a_field_without_room_for_words_still_has_them() {
    let spec = FieldSpec::new("Zoom")
        .with_hint("In percent.")
        .with_error(Some("Too large."));
    let (runner, dom) = open(TextInput::new("9000"), spec, true);
    let on = |name| attr(&dom, field(&runner, &dom), name);
    assert_eq!(on("aria-label").as_deref(), Some("Zoom"));
    assert_eq!(
        on("aria-description").as_deref(),
        Some("In percent. Too large.")
    );
    assert_eq!(on("aria-labelledby"), None);
    assert_eq!(text_of(&dom, field(&runner, &dom)), "9000");
}

#[test]
fn a_placeholder_shows_only_while_there_is_nothing_else() {
    let spec = FieldSpec::new("Search").with_placeholder("Find a page");
    let (mut runner, dom) = open(TextInput::default(), spec, false);
    let node = field(&runner, &dom);
    assert_eq!(text_of(&dom, node), "Find a page");
    assert_eq!(
        attr(&dom, node, "data-cambium-text-value").as_deref(),
        Some("")
    );
    assert_eq!(
        attr(&dom, node, "aria-placeholder").as_deref(),
        Some("Find a page")
    );

    runner.set_focus(Some(node));
    runner.dispatch_key(compose("k"));
    assert_eq!(text_of(&dom, node), "k");
    runner.dispatch_key(compose(""));
    assert_eq!(text_of(&dom, node), "Find a page");
    runner.dispatch_key(letter("a"));
    assert_eq!(text_of(&dom, node), "a");
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Backspace)));
    assert_eq!(text_of(&dom, node), "Find a page");
}

#[test]
fn a_disabled_field_is_passed_over() {
    let spec = FieldSpec::new("Name").disabled(true);
    let (mut runner, dom) = open(TextInput::new("Ann"), spec, false);
    let node = field(&runner, &dom);
    assert_eq!(attr(&dom, node, "aria-disabled").as_deref(), Some("true"));
    assert_eq!(runner.focusables().len(), 1, "only the other field");
    runner.set_focus(Some(node));
    runner.dispatch_key(letter("a"));
    assert_eq!(runner.state().text.text(), "Ann");

    runner.update(|form| form.spec.disabled = false);
    assert_eq!(attr(&dom, node, "aria-disabled"), None);
    assert_eq!(runner.focusables().len(), 2);
    runner.dispatch_key(letter("a"));
    assert_eq!(runner.state().text.text(), "Anna");
}

#[test]
fn a_secret_is_nowhere_in_the_document() {
    let mut text = TextInput::default();
    text.set_secret(true);
    let (mut runner, dom) = open(text, FieldSpec::new("Password"), true);
    let node = field(&runner, &dom);
    runner.set_focus(Some(node));
    for typed in ["h", "u", "n", "t", "e", "r", "2"] {
        runner.dispatch_key(letter(typed));
    }
    runner.dispatch_key(compose("zz"));
    let mask = |count| MASK.to_string().repeat(count);
    assert_eq!(attr(&dom, node, SECRET_ATTRIBUTE).as_deref(), Some(""));
    assert_eq!(attr(&dom, node, "data-cambium-text-value"), Some(mask(7)));
    assert_eq!(text_of(&dom, node), mask(9));
    let page = everything(&dom, runner.root());
    assert!(page.contains(&mask(7)), "the search sees the field");
    for hidden in ["hunter2", "zz"] {
        assert!(
            !page.iter().any(|part| part.contains(hidden)),
            "{hidden} in {page:?}"
        );
    }
    assert_eq!(runner.state().text.text(), "hunter2");
}

#[test]
fn a_field_that_is_read_only_says_so_and_keeps_its_text() {
    let mut text = TextInput::new("fixed");
    text.set_read_only(true);
    let (mut runner, dom) = open(text, FieldSpec::new("Key"), false);
    let node = field(&runner, &dom);
    assert_eq!(attr(&dom, node, "aria-readonly").as_deref(), Some("true"));
    assert!(
        runner.focusables().contains(&node),
        "it can still be read by keyboard"
    );
    runner.set_focus(Some(node));
    runner.dispatch_key(letter("x"));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Backspace)));
    assert_eq!(runner.state().text.text(), "fixed");
}

#[test]
fn a_multiline_field_keeps_its_lines() {
    let (mut runner, dom) = open(
        TextInput::default(),
        FieldSpec::new("Notes").multiline(),
        false,
    );
    let node = field(&runner, &dom);
    assert_eq!(attr(&dom, node, "aria-multiline").as_deref(), Some("true"));
    runner.set_focus(Some(node));
    runner.dispatch_key(letter("a"));
    runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Enter)));
    runner.dispatch_key(letter("b"));
    assert_eq!(runner.state().text.text(), "a\nb");
}
