//! A menu bar with room for its titles and one without, and a context menu.
use cambium::{
    AnyView, CommandEvent, CommandItem, CommandMenuBarState, CommandState, GenetCtx, GenetElement,
    Key, KeyEvent, NamedKey, View, command_menu, command_menu_bar, el, lens, map_action,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;

use super::{CatalogRunner, assert_attr, attr, find_id, find_where};

type Row = Box<dyn AnyView<Menus, (), GenetCtx, GenetElement>>;

const ZOOMS: [&str; 3] = ["Half", "Actual size", "Double"];

pub struct Menus {
    wide: CommandMenuBarState,
    narrow: CommandMenuBarState,
    context: CommandState,
    grid: bool,
    zoom: usize,
    chosen: String,
}

impl Default for Menus {
    fn default() -> Self {
        let mut wide = CommandMenuBarState::default()
            .with_id("catalog-menu-wide")
            .with_label("Page commands");
        (wide.active, wide.open) = (1, true);
        let mut narrow = CommandMenuBarState::default()
            .with_id("catalog-menu-narrow")
            .with_label("Page commands in one menu");
        narrow.open = true;
        let mut context = CommandState::default()
            .with_id("catalog-menu-context")
            .with_label("Page");
        context.submenu = Some(0);
        Self {
            wide,
            narrow,
            context,
            grid: true,
            zoom: 1,
            chosen: "nothing".into(),
        }
    }
}

fn exports() -> CommandItem {
    CommandItem::new("Export").with_children([
        CommandItem::new("Text"),
        CommandItem::new("Picture").with_children([
            CommandItem::new("PNG"),
            CommandItem::new("JPEG").disabled_because("There is no encoder for it"),
        ]),
    ])
}

fn view_items(grid: bool, zoom: usize) -> Vec<CommandItem> {
    let zooms = ZOOMS.iter().enumerate();
    let zooms = zooms.map(|(at, name)| CommandItem::choice(*name, at == zoom));
    [
        CommandItem::check("Grid", grid).with_shortcut("Ctrl+G"),
        CommandItem::check("Rulers", false).disabled_because("This page has no edges"),
        CommandItem::separator(),
    ]
    .into_iter()
    .chain(zooms)
    .collect()
}

fn titles(menus: &Menus) -> Vec<CommandItem> {
    vec![
        CommandItem::new("File").with_children([
            CommandItem::new("New page").with_shortcut("Ctrl+N"),
            exports(),
        ]),
        CommandItem::new("View").with_children(view_items(menus.grid, menus.zoom)),
        CommandItem::new("Help"),
    ]
}

fn answer(menus: &mut Menus, event: CommandEvent) {
    let (CommandEvent::Activate(path) | CommandEvent::Toggle(path)) = event else {
        menus.chosen = "dismissed".into();
        return;
    };
    match path.as_slice() {
        [1, 0] => menus.grid = !menus.grid,
        [1, at] if *at > 2 => menus.zoom = at - 3,
        _ => {},
    }
    menus.chosen = format!("{path:?}");
}

fn row(id: &str, child: impl View<Menus, (), GenetCtx, Element = GenetElement> + 'static) -> Row {
    let id = format!("catalog-menus-{id}");
    Box::new(
        el("div", child)
            .attr("id", id)
            .attr("class", "catalog-row catalog-menu-stage"),
    )
}

pub fn view(menus: &mut Menus) -> impl View<Menus, (), GenetCtx, Element = GenetElement> + use<> {
    let (wide, narrow) = (titles(menus), titles(menus));
    let context = vec![
        exports(),
        CommandItem::separator(),
        CommandItem::new("Delete").with_shortcut("Del"),
    ];
    let bar =
        |items: Vec<CommandItem>, compact, state: fn(&mut Menus) -> &mut CommandMenuBarState| {
            map_action(
                lens(
                    move |state: &mut CommandMenuBarState| command_menu_bar(state, &items, compact),
                    state,
                ),
                answer,
            )
        };
    let context = map_action(
        lens(
            move |state: &mut CommandState| command_menu(state, &context, 0.0, 0.0),
            |menus: &mut Menus| &mut menus.context,
        ),
        answer,
    );
    el(
        "section",
        (
            el::<_, Menus, ()>("h2", "Menus").attr("class", "catalog-label"),
            row("wide", bar(wide, false, |menus| &mut menus.wide)),
            row("narrow", bar(narrow, true, |menus| &mut menus.narrow)),
            row("context", context),
        ),
    )
    .attr("id", "menus-section")
    .attr("class", "catalog-section")
}

fn within(dom: &ScriptedDom, root: NodeId, row: &str, role: &str, name: &str) -> NodeId {
    let around = find_id(dom, root, &format!("catalog-menus-{row}"));
    find_where(dom, around, &|dom, node| {
        attr(dom, node, "role") == Some(role) && attr(dom, node, "aria-label") == Some(name)
    })
    .unwrap_or_else(|| panic!("the {row} row has the {role} {name}"))
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    let bar = within(dom, root, "wide", "menubar", "Page commands");
    assert_attr(dom, bar, "aria-orientation", "horizontal");
    let file = within(dom, root, "wide", "menuitem", "File");
    assert_attr(dom, file, "aria-haspopup", "menu");
    assert_attr(dom, file, "aria-expanded", "false");
    let help = within(dom, root, "wide", "menuitem", "Help");
    assert_eq!(attr(dom, help, "aria-haspopup"), None);

    let view = within(dom, root, "wide", "menuitem", "View");
    assert_attr(dom, view, "aria-expanded", "true");
    let menu = within(dom, root, "wide", "menu", "View");
    assert_eq!(attr(dom, view, "aria-controls"), attr(dom, menu, "id"));
    let grid = within(dom, root, "wide", "menuitemcheckbox", "Grid");
    assert_attr(dom, grid, "aria-checked", "true");
    assert_attr(dom, grid, "aria-keyshortcuts", "Control+G");
    assert_eq!(
        attr(dom, menu, "aria-activedescendant"),
        attr(dom, grid, "id")
    );
    let rulers = within(dom, root, "wide", "menuitemcheckbox", "Rulers");
    assert_attr(dom, rulers, "aria-disabled", "true");
    assert_attr(dom, rulers, "aria-description", "This page has no edges");
    for (name, on) in ZOOMS.iter().zip(["false", "true", "false"]) {
        let zoom = within(dom, root, "wide", "menuitemradio", name);
        assert_attr(dom, zoom, "aria-checked", on);
        let group = dom.parent(zoom).expect("the choices stand together");
        assert_attr(dom, group, "role", "group");
    }

    within(dom, root, "narrow", "menu", "Menu");
    let export = within(dom, root, "context", "menuitem", "Export");
    assert_attr(dom, export, "aria-expanded", "true");
    let exports = within(dom, root, "context", "menu", "Export");
    assert_eq!(attr(dom, export, "aria-controls"), attr(dom, exports, "id"));
    let picture = within(dom, root, "context", "menuitem", "Picture");
    assert_attr(dom, picture, "aria-expanded", "false");
}

pub fn run_interactions(runner: &mut CatalogRunner, menus: fn(&CatalogRunner) -> &Menus) {
    let root = runner.root();
    let focus = |runner: &mut CatalogRunner, row: &str, role: &str, name: &str| {
        let node = within(&runner.dom().borrow(), root, row, role, name);
        runner.set_focus(Some(node));
    };
    let press = |runner: &mut CatalogRunner, keys: &[Key]| {
        for key in keys {
            runner.dispatch_key(KeyEvent::new(key.clone()));
        }
    };
    let named = |keys: &[NamedKey]| -> Vec<Key> { keys.iter().copied().map(Key::Named).collect() };

    // A box is switched with the menu left open, and a letter finds the item.
    focus(runner, "wide", "menu", "View");
    press(runner, &named(&[NamedKey::Space]));
    assert!(!menus(runner).grid && menus(runner).wide.open);
    press(runner, &[Key::Character("d".into())]);
    press(runner, &named(&[NamedKey::Enter]));
    assert_eq!((menus(runner).zoom, menus(runner).wide.open), (2, false));

    // Two menus in, and from there on to the next title.
    press(runner, &named(&[NamedKey::ArrowLeft, NamedKey::ArrowDown]));
    let picture = [
        NamedKey::ArrowDown,
        NamedKey::ArrowRight,
        NamedKey::ArrowDown,
        NamedKey::ArrowRight,
    ];
    press(runner, &named(&picture));
    let png = within(&runner.dom().borrow(), root, "wide", "menuitem", "PNG");
    let menu = runner.focus().expect("the menu keeps the focus");
    assert_eq!(
        attr(&runner.dom().borrow(), menu, "aria-activedescendant"),
        attr(&runner.dom().borrow(), png, "id")
    );
    press(runner, &named(&[NamedKey::ArrowRight]));
    assert_eq!(
        (menus(runner).wide.active, menus(runner).wide.open),
        (1, true)
    );
    press(runner, &named(&[NamedKey::Escape]));
    assert_eq!(menus(runner).chosen, "dismissed");

    focus(runner, "context", "menu", "Page");
    press(runner, &named(&[NamedKey::Enter]));
    assert_eq!(menus(runner).chosen, "[0, 0]");
}
