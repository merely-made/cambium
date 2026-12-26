use super::*;
use workbench::{ContentSource, DocumentRef, Edge, SplitAxis, Tile, TileBranch, TileMove};

const ADDRESS: FrisketA11yTarget = FrisketA11yTarget::ChromeAction(ChromeAction::Address);

fn tile(id: u64) -> Tile {
    Tile {
        id: TileId(id),
        title: format!("Page {id}"),
        content: ContentSource::Document(DocumentRef("fixture".into())),
        accent: None,
    }
}

/// Two panes, with two tabs in the first of them.
fn surface(change: impl FnOnce(&mut WorkspaceChrome)) -> FrisketSurface {
    let two = TileTree::stack(vec![tile(1), tile(2)], 0);
    let panes = [two, TileTree::single(tile(3))].map(|pane| TileBranch::new(0.5, pane));
    let mut chrome = WorkspaceChrome {
        title: "Page 1".into(),
        address: "fixture".into(),
        route: "Livery".into(),
        status: "Ready".into(),
        theme: AppearanceTheme::Dark,
        address_focused: false,
        can_go_back: true,
        can_go_forward: false,
        engine_label: "Auto".into(),
        engine_menu_open: false,
        pane_menu: None,
        engine_selected: Some(ChromeEngineChoice::Livery),
        engine_choices: vec![ChromeEngineChoice::Automatic, ChromeEngineChoice::Livery],
        inspector: None,
        appearance: None,
        diagnostic: None,
        native_caption_space: (0, 0),
        window_controls: true,
        maximized: false,
    };
    change(&mut chrome);
    let mut surface = FrisketSurface::new(&TileTree::split(SplitAxis::Row, panes.into()));
    surface.set_chrome(Some(chrome));
    surface.frame(1000, 480).expect("a frame");
    surface
}

fn of(action: ChromeAction) -> FrisketA11yTarget {
    FrisketA11yTarget::ChromeAction(action)
}

fn press(surface: &FrisketSurface, at: &FrisketA11yTarget, key: WinitNamedKey) -> ChromeKey {
    surface.key(Some(at), &WinitKey::Named(key), true, Modifiers::default())
}

/// All that Tab stops at from `from` on, until it leads back to the page.
fn walk(
    surface: &FrisketSurface,
    from: &FrisketA11yTarget,
    backward: bool,
) -> Vec<FrisketA11yTarget> {
    let modifiers = Modifiers {
        shift: backward,
        ..Modifiers::default()
    };
    let tab = WinitKey::Named(WinitNamedKey::Tab);
    let mut at = from.clone();
    let mut found = Vec::new();
    while let ChromeKey::Go(next) = surface.key(Some(&at), &tab, true, modifiers) {
        assert!(found.len() < 40, "Tab goes round in a circle: {found:?}");
        found.push(next.clone());
        at = next;
    }
    found
}

#[test]
fn f6_leads_to_the_address_and_tab_through_all_that_can_be_pressed() {
    let surface = surface(|_| ());
    let f6 = WinitKey::Named(WinitNamedKey::F6);
    let press_f6 =
        |at: Option<&FrisketA11yTarget>| surface.key(at, &f6, true, Modifiers::default());
    assert_eq!(press_f6(None), ChromeKey::Go(ADDRESS));
    assert_eq!(press_f6(Some(&ADDRESS)), ChromeKey::Leave);
    let letter = WinitKey::Character("a".into());
    let in_page = surface.key(None, &letter, true, Modifiers::default());
    assert_eq!(in_page, ChromeKey::Page);

    let split = FrisketA11yTarget::Divider(DividerTarget {
        path: TilePath(Vec::new()),
        index: 0,
    });
    assert_eq!(
        walk(&surface, &ADDRESS, false),
        [
            of(ChromeAction::ToggleEngineMenu),
            of(ChromeAction::TogglePaneMenu),
            of(ChromeAction::ToggleInspector),
            of(ChromeAction::ToggleAppearance),
            of(ChromeAction::Minimize),
            of(ChromeAction::ToggleMaximize),
            of(ChromeAction::CloseWindow),
            FrisketA11yTarget::Tab(TileId(1)),
            FrisketA11yTarget::Close(TileId(1)),
            split,
            FrisketA11yTarget::Tab(TileId(3)),
            FrisketA11yTarget::Close(TileId(3)),
        ],
        "one stop for the tabs of a pane, and none at a button that is disabled"
    );
    assert_eq!(
        walk(&surface, &ADDRESS, true),
        [of(ChromeAction::Reload), of(ChromeAction::Back)]
    );
    assert_eq!(
        surface.first_stop(true),
        Some(FrisketA11yTarget::Close(TileId(3)))
    );
    // A button that had the focus when it was disabled keeps its place.
    let after = walk(&surface, &of(ChromeAction::Forward), false);
    assert_eq!(after[0], of(ChromeAction::Reload));
}

#[test]
fn a_menu_and_a_set_of_radio_buttons_are_one_stop_each() {
    let menu = surface(|chrome| chrome.engine_menu_open = true);
    let choice = |choice| of(ChromeAction::ChooseEngine(choice));
    let livery = choice(ChromeEngineChoice::Livery);
    let automatic = choice(ChromeEngineChoice::Automatic);
    let stops = walk(&menu, &ADDRESS, false);
    assert!(stops.contains(&livery) && !stops.contains(&automatic));
    let next = press(&menu, &livery, WinitNamedKey::ArrowRight);
    assert_eq!(next, ChromeKey::Go(automatic.clone()), "it goes round");
    let pressed = press(&menu, &automatic, WinitNamedKey::Enter);
    assert_eq!(pressed, ChromeKey::Press(automatic.clone()));
    let back = press(&menu, &automatic, WinitNamedKey::Escape);
    assert_eq!(back, ChromeKey::Back(automatic));

    let drawer = surface(|chrome| {
        let mut appearance = ChromeAppearance::basic(AppearanceTheme::Light, true);
        appearance.saved_themes = vec![("Moss".into(), false), ("Slate".into(), false)];
        chrome.appearance = Some(appearance);
    });
    let light = of(ChromeAction::ChooseTheme(AppearanceTheme::Light));
    let dark = of(ChromeAction::ChooseTheme(AppearanceTheme::Dark));
    let stops = walk(&drawer, &ADDRESS, false);
    let at = stops.iter().position(|stop| *stop == light).expect("Light");
    assert!(!stops.contains(&dark));
    assert_eq!(
        stops[at + 1],
        of(ChromeAction::ChooseSavedTheme(0)),
        "with none chosen, Tab enters a set at its start"
    );
    assert!(!stops.contains(&of(ChromeAction::ChooseSavedTheme(1))));
    assert_eq!(
        press(&drawer, &light, WinitNamedKey::ArrowUp),
        ChromeKey::GoAndPress(dark),
        "an arrow key chooses the radio button that it goes to"
    );
}

#[test]
fn a_tab_asks_for_the_ways_it_can_go() {
    let ways = [TileMove::Later, TileMove::Into(Edge::Right), TileMove::Out];
    let words = cambium::PaneMoveWords::default();
    let items = cambium::pane_move_items(ways, &words, false);
    let mut surface = surface(|chrome| chrome.pane_menu = Some(items));
    let tab = FrisketA11yTarget::Tab(TileId(1));
    let asks = ChromeKey::Menu(TileId(1));
    assert_eq!(press(&surface, &tab, WinitNamedKey::ContextMenu), asks);
    let f10 = WinitKey::Named(WinitNamedKey::F10);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    assert_eq!(surface.key(Some(&tab), &f10, true, shift), asks);
    let alone = surface.key(Some(&tab), &f10, true, Modifiers::default());
    assert_ne!(alone, asks, "F10 without Shift");

    let way = |at| of(ChromeAction::MovePane(at));
    let stops = walk(&surface, &of(ChromeAction::TogglePaneMenu), false);
    assert_eq!(stops[..2], [way(0), of(ChromeAction::ToggleInspector)]);
    let up = press(&surface, &way(0), WinitNamedKey::ArrowUp);
    assert_eq!(up, ChromeKey::Go(way(2)), "it goes round");

    // The menu lies over the panes. Beside its items a press does nothing.
    let menu = surface.frame(1000, 480).unwrap().menu_rect.expect("a menu");
    let item = surface.chrome_rect("pane-move-1").expect("an item");
    assert!(item.x >= menu.x && item.y + item.height <= menu.y + menu.height);
    let panes = surface.frame(1000, 480).unwrap().content_rects;
    let top = panes.iter().map(|(_, pane)| pane.y).fold(480.0, f32::min);
    assert!(menu.y < top && menu.y + menu.height > top, "{menu:?} {top}");
    assert!(menu.x + menu.width <= 1000.0, "{menu:?}");
    let at = |y| surface.hit(menu.x + 20.0, y);
    let chosen = FrisketHit::ChromeAction(ChromeAction::MovePane(1));
    assert_eq!(at(item.y + 5.0), Some(chosen));
    assert_eq!(at(menu.y + 2.0), Some(FrisketHit::Appearance));
}

#[test]
fn whatever_the_width_the_controls_are_in_the_window() {
    for (captions, width) in [true, false]
        .into_iter()
        .flat_map(|captions| (360..=900).step_by(20).map(move |width| (captions, width)))
    {
        let mut surface = surface(|chrome| chrome.window_controls = captions);
        surface.frame(width, 480).expect("a frame");
        for stop in surface.stops() {
            let node = node_of(surface.document.dom(), &stop.target).unwrap();
            let [x, _, wide, _] = surface.document.fragment_rect(node).unwrap();
            assert!(
                x >= 0.0 && x + wide <= width as f32,
                "{:?} at {x} and {wide} wide, in {width}, captions: {captions}",
                stop.target
            );
        }
    }
}

#[test]
fn cambium_answers_for_the_tabs_and_the_dividers() {
    let surface = surface(|_| ());
    let tab = |id| FrisketA11yTarget::Tab(TileId(id));
    assert_eq!(
        press(&surface, &tab(1), WinitNamedKey::ArrowRight),
        ChromeKey::Panes(vec![TileEvent::Activated(TileId(2))], Some(tab(2)))
    );
    let ChromeKey::Panes(events, _) = press(&surface, &tab(1), WinitNamedKey::Delete) else {
        panic!("Delete is for the tab");
    };
    assert_eq!(events, [TileEvent::Closed(TileId(1))]);
    let close = FrisketA11yTarget::Close(TileId(3));
    let ChromeKey::Panes(events, _) = press(&surface, &close, WinitNamedKey::Enter) else {
        panic!("Enter presses the button");
    };
    assert_eq!(events, [TileEvent::Closed(TileId(3))]);

    let divider = FrisketA11yTarget::Divider(DividerTarget {
        path: TilePath(Vec::new()),
        index: 0,
    });
    let ChromeKey::Panes(events, focus) = press(&surface, &divider, WinitNamedKey::ArrowRight)
    else {
        panic!("an arrow key moves the divider");
    };
    let [TileEvent::DividerMoved { fractions, .. }] = &events[..] else {
        panic!("{events:?}");
    };
    assert!(fractions[0] > 0.5 && fractions[1] < 0.5, "{fractions:?}");
    assert_eq!(focus, Some(divider));
}

#[test]
fn the_ring_is_around_what_has_the_focus() {
    let mut surface = surface(|_| ());
    let style = |surface: &FrisketSurface, action, property| {
        let node = node_of(surface.document.dom(), &of(action)).expect("the control");
        surface.document.computed_style(node, property)
    };
    let reload = of(ChromeAction::Reload);
    surface.show_focus(Some(&reload));
    surface.frame(1000, 480).expect("a frame");
    let width = |surface: &FrisketSurface, action| style(surface, action, "outline-style");
    assert_eq!(
        width(&surface, ChromeAction::Reload).as_deref(),
        Some("solid")
    );
    assert_eq!(width(&surface, ChromeAction::Back).as_deref(), Some("none"));

    let projection = surface.accessibility_projection(Some(&reload)).unwrap();
    let focused = projection.nodes[&projection.tree.focus];
    assert_eq!(surface.accessibility_target(focused), Some(reload));
    surface.show_focus(None);
    surface.frame(1000, 480).expect("a frame");
    assert_eq!(
        width(&surface, ChromeAction::Reload).as_deref(),
        Some("none")
    );
}

#[test]
fn a_drawer_shows_what_has_the_focus_and_stays_where_it_was() {
    let mut appearance = ChromeAppearance::basic(AppearanceTheme::Dark, true);
    appearance.saved_themes = (0..18).map(|at| (format!("Theme {at}"), false)).collect();
    appearance.editor_available = true;
    let mut surface = surface(|chrome| chrome.appearance = Some(appearance));
    let place = |surface: &FrisketSurface| surface.chrome_rect("edit-themes").expect("the button");
    assert!(place(&surface).y > 480.0);

    surface.show_focus(Some(&of(ChromeAction::EditThemes)));
    surface.frame(1000, 480).expect("a frame");
    let shown = place(&surface);
    assert!(shown.y + shown.height <= 480.0, "{shown:?}");

    let mut chrome = surface.chrome.clone().expect("the chrome");
    chrome.status = "Saved".into();
    surface.set_chrome(Some(chrome));
    surface.frame(1000, 480).expect("a frame");
    assert_eq!(place(&surface), shown);
}
