//! Tabs on a panel with a drawn edge.
use cambium::{
    AnyView, GenetCtx, GenetElement, Orientation, PointerClick, TabBar, TabItem, TabMark, View, el,
    shaped_tabs,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;

use super::{CatalogRunner, assert_attr, attr, find_id, find_where};

pub struct ShapedTabs {
    selected: [usize; 4],
    papers: Vec<&'static str>,
}

impl Default for ShapedTabs {
    fn default() -> Self {
        Self {
            selected: [0, 1, 1, 0],
            papers: vec!["Letter", "Map", "Receipt"],
        }
    }
}

type Child = Box<dyn AnyView<ShapedTabs, (), GenetCtx, GenetElement>>;

const NAMES: [(&str, &str); 4] = [
    ("plain", "One can't be used"),
    ("closable", "With close buttons"),
    ("long", "Long names"),
    ("vertical", "Vertical, in the ordinary look"),
];

fn row(state: &ShapedTabs, at: usize) -> Child {
    let (id, name) = NAMES[at];
    let items: Vec<TabItem> = match id {
        "closable" => (state.papers.iter())
            .map(|paper| match *paper {
                "Map" => TabItem::new(*paper).with_mark(TabMark::Modified),
                paper => TabItem::new(paper),
            })
            .collect(),
        "long" => [
            "Notes on the long way round",
            "Sources that were hard to find",
            "History of the whole undertaking",
            "Links to everything else there is",
        ]
        .map(TabItem::new)
        .into(),
        _ => ["Notes", "Sources", "History", "Links"]
            .map(|name| TabItem::new(name).disabled(id == "plain" && name == "History"))
            .into(),
    };
    let selected = state.selected[at];
    let shown = items.get(selected).map(|item| item.label.clone());
    let bar = TabBar::new(&items, selected)
        .with_label(name)
        .with_orientation(match id {
            "vertical" => Orientation::Vertical,
            _ => Orientation::Horizontal,
        });
    let close = (id == "closable").then_some(|state: &mut ShapedTabs, closed: usize| {
        state.papers.remove(closed);
        let selected = &mut state.selected[1];
        if *selected > closed || *selected == state.papers.len() {
            *selected = selected.saturating_sub(1);
        }
    });
    let tabs = shaped_tabs(
        bar,
        el::<_, ShapedTabs, ()>("div", shown.unwrap_or_else(|| "Nothing is open".into())),
        move |state: &mut ShapedTabs, tab| state.selected[at] = tab,
        close,
    );
    Box::new(
        el("div", tabs)
            .attr("id", format!("catalog-tabs-{id}"))
            .attr("class", "catalog-shaped-tabs"),
    )
}

pub fn view(
    state: &mut ShapedTabs,
) -> impl View<ShapedTabs, (), GenetCtx, Element = GenetElement> + use<> {
    let rows: Vec<Child> = (0..NAMES.len()).map(|at| row(state, at)).collect();
    el(
        "section",
        (
            el::<_, ShapedTabs, ()>("h2", "Shaped tabs").attr("class", "catalog-label"),
            rows,
        ),
    )
    .attr("id", "shaped-tabs-section")
    .attr("class", "catalog-section")
}

fn with_role(dom: &ScriptedDom, root: NodeId, id: &str, role: &str) -> Vec<NodeId> {
    let row = find_id(dom, root, &format!("catalog-tabs-{id}"));
    let strip = find_where(dom, row, &|dom, node| {
        attr(dom, node, "role") == Some("tablist")
    });
    let tabs = dom.dom_children(strip.expect("a strip"));
    tabs.filter_map(|tab| find_where(dom, tab, &|dom, node| attr(dom, node, "role") == Some(role)))
        .collect()
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    let selected = ShapedTabs::default().selected;
    for ((id, _), selected) in NAMES.into_iter().zip(selected) {
        for (at, tab) in with_role(dom, root, id, "tab").into_iter().enumerate() {
            let is_selected = if at == selected { "true" } else { "false" };
            assert_attr(dom, tab, "aria-selected", is_selected);
            let disabled = (id == "plain" && at == 2).then_some("true");
            assert_eq!(attr(dom, tab, "aria-disabled"), disabled);
        }
        let row = find_id(dom, root, &format!("catalog-tabs-{id}"));
        let shape = find_where(dom, row, &|dom, node| {
            attr(dom, node, "class") == Some("shaped-tabs-shape")
        });
        assert_eq!(shape.is_some(), id != "vertical");
        if let Some(shape) = shape {
            assert_attr(dom, shape, "aria-hidden", "true");
        }
        let panel = find_where(dom, row, &|dom, node| {
            attr(dom, node, "role") == Some("tabpanel")
        });
        let named_by = attr(dom, panel.expect("a panel"), "aria-labelledby");
        let tab = with_role(dom, root, id, "tab")[selected];
        assert_eq!(named_by, attr(dom, tab, "id"));
    }
}

pub fn run_interactions(runner: &mut CatalogRunner, tabs: fn(&CatalogRunner) -> &ShapedTabs) {
    let root = runner.root();
    for (at, selected) in [(1, 1), (2, 1), (3, 3)] {
        let tab = with_role(&runner.dom().borrow(), root, "plain", "tab")[at];
        runner.dispatch_click(tab, PointerClick::at((4.0, 4.0)));
        assert_eq!(tabs(runner).selected[0], selected, "the third is disabled");
    }
    let close = with_role(&runner.dom().borrow(), root, "closable", "button")[0];
    runner.dispatch_click(close, PointerClick::at((4.0, 4.0)));
    assert_eq!(tabs(runner).papers, ["Map", "Receipt"]);
    assert_eq!(tabs(runner).selected[1], 0);
}
