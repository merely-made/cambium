use super::*;
use cambium::{TextCommand, TextInput, text_field, textarea};

fn line_view(field: &TextInput) -> Built<TextInput> {
    Box::new(text_field(field))
}

fn area_view(field: &TextInput) -> Built<TextInput> {
    Box::new(textarea(field))
}

fn field(make: Make<TextInput>, text: &str) -> (Shown<TextInput>, crate::NodeId) {
    let host = host_of(make, TextInput::new(text));
    let node = host.s.runner.as_ref().unwrap().focusables()[0];
    (host, node)
}

fn edit(host: &mut Shown<TextInput>, node: crate::NodeId, action: Do) -> D {
    let result = host.apply_a11y_requests(&[A11yRequest::node(action, node)]);
    host.relayout(640.0, 480.0);
    result[0]
}

fn value(host: &Shown<TextInput>) -> String {
    host.s.runner.as_ref().unwrap().state().text().to_owned()
}

fn undo(host: &mut Shown<TextInput>) {
    let runner = host.s.runner.as_mut().unwrap();
    runner.update(|field| {
        field.apply(TextCommand::Undo);
    });
}

#[test]
fn a_reader_edits_through_the_fields_own_undo() {
    let (mut host, node) = field(line_view as Make<TextInput>, "one two");
    assert_eq!(
        edit(&mut host, node, Do::SetText("three".into())),
        D::Handled
    );
    assert_eq!(value(&host), "three");
    assert_eq!(
        edit(&mut host, node, Do::SetText("three".into())),
        D::Unchanged
    );
    undo(&mut host);
    assert_eq!(value(&host), "one two", "one request is one undo step");

    let at = |byte| cambium::CaretPosition {
        byte,
        ..Default::default()
    };
    let select = Do::SetTextSelection(cambium::CaretSelection {
        anchor: at(4),
        focus: at(7),
    });
    assert_eq!(edit(&mut host, node, select.clone()), D::Handled);
    assert_eq!(edit(&mut host, node, select), D::Unchanged);
    let said = edit(&mut host, node, Do::ReplaceSelectedText("2".into()));
    assert_eq!(said, D::Handled);
    assert_eq!(value(&host), "one 2");
    undo(&mut host);
    assert_eq!(value(&host), "one two");
}

#[test]
fn line_breaks_stay_only_in_a_field_that_has_lines() {
    for (make, kept) in [
        (line_view as Make<TextInput>, "a b"),
        (area_view as Make<TextInput>, "a\nb"),
    ] {
        let (mut host, node) = field(make, "");
        assert_eq!(
            edit(&mut host, node, Do::SetText("a\nb".into())),
            D::Handled
        );
        assert_eq!(value(&host), kept);
    }
}

#[test]
fn clicking_a_field_focuses_it_and_a_number_is_not_its_value() {
    let (mut host, node) = field(line_view as Make<TextInput>, "");
    assert_eq!(edit(&mut host, node, Do::Click), D::Handled);
    assert_eq!(host.s.runner.as_ref().unwrap().focus(), Some(node));
    assert_eq!(edit(&mut host, node, Do::Click), D::Unchanged);
    assert_eq!(
        edit(&mut host, node, Do::SetValue(2.0)),
        D::Rejected(R::Unsupported)
    );
}
