//! Lists and menus that open near the edge of the window stay in view.
use cambium::{
    AnyView, COMMAND_MENU_BAR_CSS, CONTROLS_CSS, CommandEvent, CommandItem, CommandMenuBarState,
    CommandState, GenetCtx, GenetElement, SelectOption, SelectState, command_menu,
    command_menu_bar, el, map_action, map_state, select_options,
};
use cambium_genet_winit_host::{Harness, Init, inert_hooks};
use genet_scripted_dom::NodeId;
use layout_dom_api::LayoutDom as _;
use taproot::Selector;
use winit::keyboard::NamedKey;

const WIDTH: f32 = 400.0;
const HEIGHT: f32 = 300.0;

struct Page {
    bar: CommandMenuBarState,
    choice: SelectState,
    options: usize,
    /// Where a context menu is open.
    menu: Option<(f32, f32)>,
    commands: CommandState,
    direction: &'static str,
    /// The style of what holds the bar and the box.
    place: String,
}

type Child = Box<dyn AnyView<Page, (), GenetCtx, GenetElement>>;
type Logic = fn(&Page) -> Child;
type Host = Harness<Page, Logic, Child>;

fn items() -> Vec<CommandItem> {
    let last = CommandItem::new("As a table").with_children([CommandItem::new("With totals")]);
    let export = CommandItem::new("Export").with_children([last]);
    vec![CommandItem::new("File").with_children([export, CommandItem::new("Print")])]
}

fn page(page: &Page) -> Child {
    let bar = map_action(
        command_menu_bar(&page.bar, &items(), false),
        |_: &mut CommandMenuBarState, _: CommandEvent| (),
    );
    let options: Vec<_> = (0..page.options)
        .map(|at| SelectOption::new(format!("Option {at}")))
        .collect();
    let choice = select_options(&page.choice, &options);
    let menu = page.menu.map(|(x, y)| {
        let menu = command_menu(&page.commands, &items(), x, y);
        let menu = map_action(menu, |_: &mut CommandState, _: CommandEvent| ());
        map_state(menu, |page: &mut Page| &mut page.commands)
    });
    let parts = (
        map_state(bar, |page: &mut Page| &mut page.bar),
        map_state(choice, |page: &mut Page| &mut page.choice),
    );
    let place = el("div", (parts, menu)).attr("style", page.place.clone());
    let place = place.attr("class", "place");
    Box::new(
        el("div", place)
            .attr("dir", page.direction)
            .attr("style", "height:300px; overflow:hidden; position:relative;"),
    )
}

fn host(change: impl FnOnce(&mut Page)) -> Host {
    let mut state = Page {
        bar: CommandMenuBarState::default(),
        choice: SelectState::new(0).with_label("Kind"),
        options: 4,
        menu: None,
        commands: CommandState::default(),
        direction: "ltr",
        place: String::new(),
    };
    change(&mut state);
    let sheet = format!(
        "{COMMAND_MENU_BAR_CSS}{CONTROLS_CSS} body {{ margin:0; }} \
         .command-menu-bar-menu {{ box-sizing:border-box; min-width:0; width:120px; }} \
         .select {{ width:60px; }} .select-list {{ width:200px; }}"
    );
    let init = Init {
        state,
        logic: page as Logic,
        sheet,
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let mut host = Harness::with_hooks(init, inert_hooks());
    host.layout_at(WIDTH, HEIGHT);
    host
}

fn all(host: &Host, class: &str) -> Vec<NodeId> {
    host.with_dom(|dom| dom.all_with_class(dom.document(), class))
}

fn rect(host: &Host, class: &str) -> (f32, f32, f32, f32) {
    let node = all(host, class)[0];
    host.painted_rect(node).expect(class)
}

#[track_caller]
fn assert_in_view(host: &Host, class: &str) {
    let (x, y, width, height) = rect(host, class);
    let inside = x > -0.5 && x + width < WIDTH + 0.5 && y > -0.5 && y + height < HEIGHT + 0.5;
    assert!(inside, "{class}: {:?}", (x, y, width, height));
    assert_eq!(host.viewport_scroll(), (0.0, 0.0));
}

/// The sides of the open menus, the first one first.
fn menus(host: &Host) -> Vec<(f32, f32)> {
    let sides = |node| {
        let (x, _, width, _) = host.painted_rect(node).expect("an open menu");
        (x.round(), (x + width).round())
    };
    let mut found = vec![sides(all(host, "command-menu-bar-menu")[0])];
    found.extend(all(host, "command-menu-bar-submenu").into_iter().map(sides));
    found
}

/// Opens the menu, and with it all that opens from its first items.
fn with_all_open(from: f32, direction: &'static str, into: NamedKey) -> Host {
    let mut host = host(|page| {
        page.direction = direction;
        page.place = format!("display:flex; padding-inline-start:{from}px;");
    });
    assert!(host.click_on(&Selector::role("menuitem").containing("File")));
    host.key_named(into);
    host.key_named(into);
    host.relayout();
    host
}

#[test]
fn a_menu_without_room_beside_its_item_opens_on_the_other_side() {
    let beside = menus(&with_all_open(0.0, "ltr", NamedKey::ArrowRight));
    assert_eq!(beside.len(), 3);
    assert!(beside[0].1 <= beside[1].0 + 8.0 && beside[1].1 <= beside[2].0 + 8.0);

    let near = with_all_open(270.0, "ltr", NamedKey::ArrowRight);
    let across = menus(&near);
    assert_eq!(across[0].0, 270.0, "the first menu has room");
    assert!(
        across[1].1 <= across[0].0 + 8.0 && across[2].1 <= across[1].0 + 8.0,
        "both go to the other side: {across:?}"
    );
    assert_eq!(near.viewport_scroll(), (0.0, 0.0));

    // From right to left it is the same the other way round.
    let mirrored = with_all_open(270.0, "rtl", NamedKey::ArrowLeft);
    let turned = across
        .iter()
        .map(|(left, right)| (WIDTH - right, WIDTH - left));
    assert_eq!(menus(&mirrored), turned.collect::<Vec<_>>());
}

#[test]
fn a_menu_with_room_on_neither_side_covers_its_item() {
    let mut host = with_all_open(20.0, "ltr", NamedKey::ArrowRight);
    host.layout_at(180.0, HEIGHT);
    for (left, right) in menus(&host) {
        assert!(left >= 0.0 && right <= 180.0, "{left} to {right}");
    }
}

#[test]
fn a_list_wider_than_its_box_stays_in_the_window() {
    for direction in ["ltr", "rtl"] {
        let host = host(|page| {
            page.direction = direction;
            page.place = "padding-inline-start:330px;".into();
            page.choice.open = true;
        });
        assert_eq!(rect(&host, "select-list").2, 200.0);
        assert_in_view(&host, "select-list");
    }
}

/// Nothing is laid out again when it gets scrolled to.
#[test]
fn a_list_out_of_sight_stays_in_what_cuts_it_off() {
    let host = host(|page| {
        page.place = "position:relative; overflow:clip; margin-top:900px; box-sizing:border-box; \
            width:300px; height:200px; padding:0 0 0 230px;"
            .into();
        page.choice.open = true;
    });
    let (around, list) = (rect(&host, "place"), rect(&host, "select-list"));
    assert!(around.1 > HEIGHT);
    assert_eq!((list.0 + list.2, around.2), (around.0 + around.2, 300.0));
}

/// The window shows the beginning of what cuts them off, and nothing yet of what they open from.
#[test]
fn what_opens_further_down_stays_in_what_cuts_it_off() {
    let host = host(|page| {
        page.place = "position:relative; overflow:clip; margin-top:200px; box-sizing:border-box; \
            height:400px; padding:340px 0 0;"
            .into();
        page.choice.open = true;
        page.menu = Some((0.0, 350.0));
        page.commands.submenu = Some(0);
    });
    let around = rect(&host, "place");
    assert_eq!((around.1, around.3), (200.0, 400.0));
    for class in ["select-list", "command-submenu"] {
        let open = rect(&host, class);
        let inside = open.1 > HEIGHT && open.1 + open.3 < 600.5;
        assert!(inside, "{class}: {open:?}");
    }
}

#[test]
fn a_list_at_the_lower_edge_opens_above_its_box() {
    let mut host = host(|page| page.place = "padding-top:220px;".into());
    host.update(|page| page.choice.open = true);
    host.relayout();
    let (own, around) = (rect(&host, "select-list"), rect(&host, "select"));
    assert_in_view(&host, "select-list");
    assert!(
        (own.1 + own.3 - around.1).abs() < 1.0,
        "{own:?} over {around:?}"
    );
}

#[test]
fn a_list_too_long_for_both_sides_scrolls_to_the_highlighted_option() {
    let mut host = host(|page| {
        page.options = 40;
        page.place = "padding-top:60px;".into();
    });
    let closed = rect(&host, "select");
    host.click_at(closed.0 + 5.0, closed.1 + 5.0);
    host.relayout();
    assert_in_view(&host, "select-list");
    host.key_named(NamedKey::End);
    host.relayout();
    let last = all(&host, "select-option")[39];
    let seen = host.visible_rect(last).expect("the last option shows");
    let (_, _, _, height) = host.painted_rect(last).unwrap();
    assert!((seen.3 - height).abs() < 1.0, "all of it: {seen:?}");
    assert_in_view(&host, "select-list");
}

#[test]
fn a_menu_at_the_pointer_opens_inside_the_window() {
    let host = host(|page| page.menu = Some((WIDTH - 10.0, HEIGHT - 10.0)));
    assert_in_view(&host, "command-menu");
}
