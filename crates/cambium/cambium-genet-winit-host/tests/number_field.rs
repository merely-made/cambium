//! A number field in a window: what a reader is told of it, and what it may ask for.
use accesskit::{Action, Node, NodeId, Role};
use cambium::{
    FieldSpec, GenetCtx, GenetElement, NumberField, NumberFormat, ValueRange, View, lens,
    number_field,
};
use cambium_genet_winit_host::Harness;
use cambium_winit_a11y::A11yAction;

struct App {
    width: NumberField,
}

type Child = Box<dyn cambium::AnyView<App, (), GenetCtx, GenetElement>>;

type Logic = fn(&App) -> Child;

fn width_field(
    width: &mut NumberField,
) -> impl View<NumberField, (), GenetCtx, Element = GenetElement> + use<> {
    let spec = FieldSpec::new("Width").with_hint("Without the border");
    number_field(width, &spec)
}

fn view(_: &App) -> Child {
    Box::new(lens(width_field, |app: &mut App| &mut app.width))
}

fn harness() -> Harness<App, Logic, Child> {
    let format = NumberFormat {
        unit: "px".into(),
        ..NumberFormat::default()
    };
    let width = NumberField::new(ValueRange::new(0.0, 100.0), Some(20.0)).with_format(format);
    let mut harness = Harness::new(cambium::CONTROLS_CSS, App { width }, view as Logic);
    harness.layout_at(400.0, 300.0);
    harness
}

fn field(harness: &Harness<App, Logic, Child>) -> (NodeId, Node) {
    let (tree, _) = harness.a11y_tree();
    let mut nodes = tree.nodes.into_iter();
    nodes
        .find(|(_, node)| node.role() == Role::SpinButton)
        .expect("the field")
}

#[test]
fn a_reader_hears_the_number_and_its_text() {
    let harness = harness();
    let (_, node) = field(&harness);
    assert_eq!(node.label(), Some("Width"));
    assert_eq!(node.description(), Some("px Without the border"));
    assert_eq!(node.value(), Some("20"));
    let numbers = [
        node.numeric_value(),
        node.min_numeric_value(),
        node.max_numeric_value(),
        node.numeric_value_step(),
        node.numeric_value_jump(),
    ];
    assert_eq!(numbers, [20.0, 0.0, 100.0, 1.0, 10.0].map(Some));
    for action in [
        Action::Focus,
        Action::Increment,
        Action::Decrement,
        Action::SetValue,
        Action::ReplaceSelectedText,
        Action::SetTextSelection,
    ] {
        assert!(node.supports_action(action), "{action:?}");
    }
}

#[test]
fn a_reader_can_step_it_and_put_in_a_number_or_a_text() {
    let mut harness = harness();
    let id = field(&harness).0;
    let node = harness.a11y_dom_node(id).expect("an element of the page");
    let mut ask = |action| {
        harness.a11y_request(action, node);
        harness.state().width.value()
    };
    assert_eq!(ask(A11yAction::Increment), Some(21.0));
    assert_eq!(ask(A11yAction::SetValue(30.4)), Some(30.0));
    assert_eq!(ask(A11yAction::SetText("42 px".into())), Some(42.0));
    assert_eq!(ask(A11yAction::SetText("many".into())), Some(42.0));
    let (_, node) = field(&harness);
    assert_eq!(node.value(), Some("many"));
    assert_eq!(node.invalid(), Some(accesskit::Invalid::True));
}
