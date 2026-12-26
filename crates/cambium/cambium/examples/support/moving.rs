//! What can be dragged: the line between two parts, upright and level, and a corner.
use cambium::{
    AnyView, GenetCtx, GenetElement, Key, KeyEvent, NamedKey, ResizeBounds, Split, SplitAxis, View,
    el, resize_handle, split,
};
use genet_scripted_dom::{NodeId, ScriptedDom};

use super::{CatalogRunner, assert_attr, attr, find_id, find_where};

type Row = Box<dyn AnyView<Moving, (), GenetCtx, GenetElement>>;

pub struct Moving {
    list: Split,
    log: Split,
    card: (u32, u32),
}

impl Default for Moving {
    fn default() -> Self {
        Self {
            list: Split::new(SplitAxis::Horizontal, 0.35).with_label("List"),
            log: Split::new(SplitAxis::Vertical, 0.6).with_label("Page"),
            card: (220, 90),
        }
    }
}

fn parts(of: &Split, names: [&'static str; 2], set: fn(&mut Moving, f32)) -> Row {
    let part = |name| el::<_, Moving, ()>("div", name).attr("class", "catalog-part");
    Box::new(split(of, 320.0, 110.0, set, part(names[0]), part(names[1])))
}

pub fn view(
    moving: &mut Moving,
) -> impl View<Moving, (), GenetCtx, Element = GenetElement> + use<> {
    let row = |id: &str, child: Row| {
        let row = el::<_, Moving, ()>("div", child).attr("class", "catalog-row");
        row.attr("id", format!("catalog-moving-{id}"))
    };
    let list = parts(&moving.list, ["List", "Page"], |moving, to| {
        moving.list.ratio = to
    });
    let log = parts(&moving.log, ["Page", "Log"], |moving, to| {
        moving.log.ratio = to
    });
    let (width, height) = moving.card;
    let corner = resize_handle(
        moving.card,
        ResizeBounds::new(120, 60, 320, 160),
        "Card size",
        |moving: &mut Moving, event| moving.card = event.size(),
    );
    let card = el::<_, Moving, ()>("div", (format!("{width} by {height}"), corner))
        .attr("class", "catalog-card")
        .attr("data-cambium-pointer-area", "")
        .attr("style", format!("width: {width}px; height: {height}px;"));
    el(
        "section",
        (
            el::<_, Moving, ()>("h2", "Dividers and corners").attr("class", "catalog-label"),
            row("list", list),
            row("log", log),
            row("card", Box::new(card)),
        ),
    )
    .attr("id", "moving-section")
    .attr("class", "catalog-section")
}

fn with_role(dom: &ScriptedDom, root: NodeId, row: &str, role: &str, name: &str) -> NodeId {
    let around = find_id(dom, root, &format!("catalog-moving-{row}"));
    let found = find_where(dom, around, &|dom, node| {
        attr(dom, node, "role") == Some(role) && attr(dom, node, "aria-label") == Some(name)
    });
    found.unwrap_or_else(|| panic!("the {row} row has a {role} called {name}"))
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    for (row, name, orientation, value) in [
        ("list", "List", "vertical", "35"),
        ("log", "Page", "horizontal", "60"),
    ] {
        let line = with_role(dom, root, row, "separator", name);
        assert_attr(dom, line, "aria-orientation", orientation);
        assert_attr(dom, line, "aria-valuenow", value);
        assert_attr(dom, line, "tabindex", "0");
    }
    with_role(dom, root, "card", "group", "Card size");
    let width = with_role(dom, root, "card", "slider", "Width");
    assert_attr(dom, width, "aria-valuenow", "220");
}

pub fn run_interactions(runner: &mut CatalogRunner, moving: fn(&CatalogRunner) -> &Moving) {
    let root = runner.root();
    let mut press = |row: &str, role: &str, name: &str, keys: &[NamedKey]| {
        let node = with_role(&runner.dom().borrow(), root, row, role, name);
        runner.set_focus(Some(node));
        for key in keys {
            runner.dispatch_key(KeyEvent::new(Key::Named(*key)));
        }
    };
    press("list", "separator", "List", &[NamedKey::ArrowRight]);
    press(
        "log",
        "separator",
        "Page",
        &[NamedKey::Enter, NamedKey::Enter, NamedKey::ArrowUp],
    );
    press("card", "slider", "Width", &[NamedKey::ArrowRight]);
    let moving = moving(runner);
    assert_eq!((moving.list.ratio, moving.log.ratio), (0.37, 0.58));
    assert_eq!(moving.card, (236, 90));
}
