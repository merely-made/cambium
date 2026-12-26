//! A tree in which several items can be selected, a toolbar along a line, and an upright one.
use cambium::{
    AnyView, FieldSpec, GenetCtx, GenetElement, Key, KeyEvent, NamedKey, ShellControl, TextInput,
    TreeEvent, TreeItem, TreeSelectionMode, TreeState, View, clickable, el, lens, map_action,
    shell_control, text_field_with, toolbar, tree_view,
};
use genet_scripted_dom::{NodeId, ScriptedDom};

use super::{CatalogRunner, assert_attr, attr, find_id, find_where};

type Slot = Box<dyn AnyView<Outlines, (), GenetCtx, GenetElement>>;

const STYLES: [&str; 3] = ["Bold", "Italic", "Struck"];
const TOOLS: [&str; 4] = ["Select", "Draw", "Fill", "Erase"];

pub struct Outlines {
    beds: TreeState<&'static str>,
    opened: Option<&'static str>,
    styles: [bool; 3],
    size: TextInput,
    tool: usize,
}

impl Default for Outlines {
    fn default() -> Self {
        Self {
            beds: TreeState::new()
                .with_id("catalog-beds")
                .with_label("Beds")
                .with_expanded(["herbs", "roots"])
                .with_selection_mode(TreeSelectionMode::Several)
                .with_selected("sage"),
            opened: None,
            styles: [true, false, false],
            size: TextInput::new("12"),
            tool: 1,
        }
    }
}

fn beds() -> Vec<TreeItem<&'static str>> {
    let leaf = |(id, label)| TreeItem::new(id, label);
    vec![
        TreeItem::new("herbs", "Herbs")
            .with_children([("sage", "Sage"), ("thyme", "Thyme")].map(leaf)),
        TreeItem::new("roots", "Roots")
            .with_children([("beet", "Beet"), ("carrot", "Carrot")].map(leaf)),
        TreeItem::new("beans", "Beans").with_children([("runner", "Runner beans")].map(leaf)),
    ]
}

fn press(label: &str, on: bool, set: impl Fn(&mut Outlines) + 'static) -> Slot {
    let look = ShellControl {
        pressed: Some(on),
        ..ShellControl::default()
    };
    shell_control(label, label, look, move |state, _| set(state))
}

pub fn view(
    state: &mut Outlines,
) -> impl View<Outlines, (), GenetCtx, Element = GenetElement> + use<> {
    let row = |id: &str, child: Slot| {
        let row = el::<_, Outlines, ()>("div", child).attr("class", "catalog-row");
        row.attr("id", format!("catalog-outline-{id}"))
    };
    let tree = map_action(
        lens(
            |beds_state: &mut TreeState<&'static str>| tree_view(beds_state, &beds()),
            |state: &mut Outlines| &mut state.beds,
        ),
        |state: &mut Outlines, event| {
            if let TreeEvent::Entered(id) = event {
                state.opened = Some(id);
            }
        },
    );

    let mut text: Vec<Slot> = STYLES
        .iter()
        .enumerate()
        .map(|(at, name)| {
            press(name, state.styles[at], move |state| {
                state.styles[at] ^= true
            })
        })
        .collect();
    let plain = ShellControl {
        disabled: state.styles == [false; 3],
        ..ShellControl::default()
    };
    text.push(shell_control(
        "Plain",
        "Plain",
        plain,
        |state: &mut Outlines, _| {
            state.styles = [false; 3];
        },
    ));
    let size = FieldSpec::new("Text size");
    text.push(Box::new(lens(
        move |input: &mut TextInput| text_field_with(input, &size),
        |state: &mut Outlines| &mut state.size,
    )));
    let help = el::<_, Outlines, ()>("a", "Help")
        .attr("role", "link")
        .attr("class", "catalog-link");
    text.push(Box::new(clickable(help, |_: &mut Outlines, _| ())));

    let tools: Vec<Slot> = TOOLS
        .iter()
        .enumerate()
        .map(|(at, name)| press(name, state.tool == at, move |state| state.tool = at))
        .collect();
    el(
        "section",
        (
            el::<_, Outlines, ()>("h2", "Trees and toolbars").attr("class", "catalog-label"),
            row("beds", Box::new(tree)),
            row(
                "text",
                Box::new(toolbar("Text", text).attr("class", "catalog-toolbar")),
            ),
            row(
                "tools",
                Box::new(
                    toolbar("Tools", tools)
                        .attr("class", "catalog-toolbar catalog-toolbar-upright")
                        .attr("aria-orientation", "vertical"),
                ),
            ),
        ),
    )
    .attr("id", "outlines-section")
    .attr("class", "catalog-section")
}

fn with_role(dom: &ScriptedDom, root: NodeId, row: &str, role: &str) -> NodeId {
    let around = find_id(dom, root, &format!("catalog-outline-{row}"));
    let found = find_where(dom, around, &|dom, node| {
        attr(dom, node, "role") == Some(role)
    });
    found.unwrap_or_else(|| panic!("the {row} row has a {role}"))
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    let tree = with_role(dom, root, "beds", "tree");
    assert_attr(dom, tree, "aria-multiselectable", "true");
    let sage = find_id(dom, tree, "catalog-beds-item-sage");
    for (name, value) in [
        ("role", "treeitem"),
        ("aria-level", "2"),
        ("aria-selected", "true"),
        ("aria-labelledby", "catalog-beds-item-sage-label"),
        ("tabindex", "0"),
    ] {
        assert_attr(dom, sage, name, value);
    }
    assert_attr(
        dom,
        find_id(dom, tree, "catalog-beds-item-beans"),
        "aria-expanded",
        "false",
    );
    assert_attr(
        dom,
        with_role(dom, root, "text", "toolbar"),
        "aria-label",
        "Text",
    );
    let tools = with_role(dom, root, "tools", "toolbar");
    assert_attr(dom, tools, "aria-orientation", "vertical");
}

pub fn run_interactions(runner: &mut CatalogRunner, outlines: fn(&CatalogRunner) -> &Outlines) {
    let root = runner.root();
    let mut press = |row: &str, keys: &[NamedKey]| {
        let stop = {
            let dom = runner.dom();
            let dom = dom.borrow();
            let row = find_id(&dom, root, &format!("catalog-outline-{row}"));
            let mut stops = runner.tab_stops().into_iter();
            stops.find(|stop| find_where(&dom, row, &|_, node| node == *stop).is_some())
        };
        runner.set_focus(stop);
        for key in keys {
            runner.dispatch_key(KeyEvent::new(Key::Named(*key)));
        }
    };
    use NamedKey::{ArrowDown, ArrowRight, ArrowUp, Enter, Space};
    press("beds", &[ArrowDown, Space, ArrowDown, Enter]);
    press("text", &[ArrowRight, Space]);
    press("tools", &[ArrowUp, Enter]);
    let outlines = outlines(runner);
    assert_eq!(outlines.opened, Some("roots"));
    assert_eq!(outlines.beds.selected(), Some(&"roots"));
    assert_eq!(outlines.styles, [true, true, false]);
    assert_eq!(outlines.tool, 3, "Up goes around to the last");
}
