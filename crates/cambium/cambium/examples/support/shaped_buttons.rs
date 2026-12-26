//! Buttons with a drawn shape: every kind in every state.
use cambium::{
    AnyView, BUTTON_SHOWS_ATTRIBUTE, ButtonKind, GenetCtx, GenetElement, PointerClick, View,
    button_group, el, shaped_button,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;

use super::{CatalogRunner, assert_attr, attr, find_id, find_where, node_text};

#[derive(Default)]
pub struct ShapedButtons {
    presses: usize,
}

type Child = Box<dyn AnyView<ShapedButtons, (), GenetCtx, GenetElement>>;

const KINDS: [(ButtonKind, &str, &str); 3] = [
    (ButtonKind::Ordinary, "ordinary", "Ordinary"),
    (ButtonKind::Primary, "primary", "Primary"),
    (ButtonKind::Toolbar, "toolbar", "Toolbar"),
];

/// The states that a pointer or the keyboard gives are drawn without either.
const STATES: [(&str, &str); 6] = [
    ("At rest", ""),
    ("Hovered", "hover"),
    ("Held", "hover press"),
    ("Focused", "focus"),
    ("Selected", ""),
    ("Disabled", ""),
];

fn specimen(kind: ButtonKind, (state, shows): (&str, &str)) -> Child {
    let button = shaped_button(kind, state, |state: &mut ShapedButtons, _: PointerClick| {
        state.presses += 1;
    });
    let button = match shows {
        "" => button,
        shows => button.attr(BUTTON_SHOWS_ATTRIBUTE, shows),
    };
    Box::new(match state {
        "Selected" => button.pressed(true),
        state => button.disabled(state == "Disabled"),
    })
}

pub fn view(
    _: &mut ShapedButtons,
) -> impl View<ShapedButtons, (), GenetCtx, Element = GenetElement> + use<> {
    let rows = KINDS.map(|(kind, id, name)| {
        let buttons = STATES.map(|state| specimen(kind, state));
        let buttons = el("div", buttons.into_iter().collect::<Vec<_>>())
            .attr("role", "group")
            .attr("aria-label", format!("{name} buttons"))
            .attr("class", "catalog-shaped-buttons");
        let name = el::<_, ShapedButtons, ()>("div", name).attr("class", "catalog-shaped-kind");
        el("div", (name, buttons))
            .attr("id", format!("catalog-shaped-{id}"))
            .attr("class", "catalog-row")
    });
    let group = [
        (ButtonKind::Ordinary, "Open"),
        (ButtonKind::Ordinary, "Copy address"),
        (ButtonKind::Primary, "Save note"),
    ];
    let group = group.map(|(kind, name)| specimen(kind, (name, "")));
    let group = button_group("A group", group.into_iter().collect::<Vec<_>>());
    el(
        "section",
        (
            el::<_, ShapedButtons, ()>("h2", "Shaped buttons").attr("class", "catalog-label"),
            rows.into_iter().collect::<Vec<_>>(),
            el("div", group)
                .attr("id", "catalog-shaped-group")
                .attr("class", "catalog-row"),
        ),
    )
    .attr("id", "shaped-buttons-section")
    .attr("class", "catalog-section")
}

fn button(dom: &ScriptedDom, root: NodeId, kind: &str, state: &str) -> NodeId {
    let row = find_id(dom, root, &format!("catalog-shaped-{kind}"));
    let label = find_where(dom, row, &|dom, node| {
        attr(dom, node, "class") == Some("shaped-button-label") && node_text(dom, node) == state
    });
    label
        .and_then(|label| dom.parent(label))
        .unwrap_or_else(|| panic!("the {kind} row has a button for {state}"))
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    for (_, kind, _) in KINDS {
        for (state, _) in STATES {
            let node = button(dom, root, kind, state);
            let pressed = (state == "Selected").then_some("true");
            assert_eq!(attr(dom, node, "aria-pressed"), pressed);
            let disabled = (state == "Disabled").then_some("true");
            assert_eq!(attr(dom, node, "aria-disabled"), disabled);
            let shape = find_where(dom, node, &|dom, node| {
                attr(dom, node, "class") == Some("shaped-button-shape")
            });
            assert_attr(dom, shape.expect("a shape"), "aria-hidden", "true");
        }
    }
}

pub fn run_interactions(runner: &mut CatalogRunner, buttons: fn(&CatalogRunner) -> &ShapedButtons) {
    let root = runner.root();
    for (_, kind, _) in KINDS {
        let before = buttons(runner).presses;
        for state in ["At rest", "Disabled"] {
            let node = button(&runner.dom().borrow(), root, kind, state);
            runner.dispatch_click(node, PointerClick::at((4.0, 4.0)));
        }
        assert_eq!(
            buttons(runner).presses,
            before + 1,
            "{kind}: only the first can be used"
        );
    }
}
