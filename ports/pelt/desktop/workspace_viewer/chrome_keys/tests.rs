use super::*;

const THEME: FrisketA11yTarget = FrisketA11yTarget::ChromeAction(ChromeAction::ToggleAppearance);

/// Two panes, with two tabs in the first of them.
fn app() -> WorkspaceApp {
    let page = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("pelt desktop has a parent")
        .join("examples/workspace/p6-accessibility/index.html")
        .to_string_lossy()
        .into_owned();
    let pages = vec![page; 3];
    #[cfg(target_os = "windows")]
    let registries = workspace_registries(None);
    #[cfg(not(target_os = "windows"))]
    let registries = workspace_registries();
    let workspace = PeltWorkspace::try_routed(
        tree_from_urls(&pages),
        registries,
        |tile| {
            let ContentSource::Document(DocumentRef(address)) = &tile.content else {
                unreachable!("only documents");
            };
            Ok(PeltTileRequest::new(address, (960, 640)))
        },
        || Box::new(WorkspaceClock(Instant::now())),
    )
    .expect("the pages open");
    let frisket = FrisketSurface::new(workspace.tree());
    let config = WorkspaceViewerConfig::new(pages, WindowingMode::Headed).with_size(1000, 700);
    #[cfg(target_os = "windows")]
    let mut app = WorkspaceApp::new(config, workspace, frisket, None);
    #[cfg(not(target_os = "windows"))]
    let mut app = WorkspaceApp::new(config, workspace, frisket);
    show(&mut app);
    app
}

/// Lays the window out, and says which control a screen reader finds the focus on.
fn show(app: &mut WorkspaceApp) -> Option<String> {
    let tree = app.prepare_accessibility_tree().expect("a tree");
    let focused = tree.nodes.iter().find(|(id, _)| *id == tree.focus)?;
    focused.1.label().map(str::to_owned)
}

fn press(app: &mut WorkspaceApp, key: NamedKey) -> Option<String> {
    assert!(app.handle_chrome_key(&Key::Named(key), ElementState::Pressed));
    show(app)
}

fn focus(app: &WorkspaceApp) -> Option<&FrisketA11yTarget> {
    app.accessibility.frisket_focus()
}

#[test]
fn the_keyboard_goes_into_the_window_and_back_to_the_page() {
    let mut app = app();
    let tab = Key::Named(NamedKey::Tab);
    assert!(
        !app.handle_chrome_key(&tab, ElementState::Pressed),
        "Tab stays with the page"
    );
    assert_eq!(press(&mut app, NamedKey::F6).as_deref(), Some("Address"));
    assert!(app.handle_chrome_key(&Key::Character("x".into()), ElementState::Pressed));
    assert_eq!(
        app.chrome_address.as_ref().map(|input| &*input.value),
        Some("x")
    );

    let engine = press(&mut app, NamedKey::Tab);
    assert_eq!(engine.as_deref(), Some("Choose engine for focused tile"));
    assert!(app.chrome_address.is_none(), "what was typed is dropped");
    assert!(app.handle_chrome_key(&Key::Character("x".into()), ElementState::Pressed));
    assert!(app.chrome_address.is_none(), "a letter is not for a button");
    let refresh = Key::Named(NamedKey::F5);
    assert!(
        !app.handle_chrome_key(&refresh, ElementState::Pressed),
        "F5 loads the page again from everywhere"
    );

    press(&mut app, NamedKey::Escape);
    assert_eq!(focus(&app), None);
    press(&mut app, NamedKey::F6);
    press(&mut app, NamedKey::F6);
    assert_eq!(focus(&app), None);
    assert!(app.chrome_address.is_none());
}

#[test]
fn a_menu_and_a_drawer_give_the_focus_back_to_their_button() {
    let mut app = app();
    press(&mut app, NamedKey::F6);
    let button = press(&mut app, NamedKey::Tab);
    assert_eq!(
        press(&mut app, NamedKey::Enter).as_deref(),
        Some("Automatic")
    );
    assert!(app.chrome_menu.is_some());
    press(&mut app, NamedKey::ArrowRight);
    assert_eq!(press(&mut app, NamedKey::Escape), button);
    assert!(app.chrome_menu.is_none());
    press(&mut app, NamedKey::Enter);
    assert_eq!(
        press(&mut app, NamedKey::Enter),
        button,
        "a choice closes it"
    );

    app.focus_chrome(THEME);
    press(&mut app, NamedKey::Enter);
    assert!(app.chrome_appearance_open);
    assert_eq!(
        focus(&app),
        Some(&THEME),
        "a drawer does not take the focus"
    );
    let dark = FrisketA11yTarget::ChromeAction(ChromeAction::ChooseTheme(AppearanceTheme::Dark));
    while focus(&app) != Some(&dark) {
        assert!(focus(&app).is_some(), "Tab leads to the drawer");
        press(&mut app, NamedKey::Tab);
    }
    assert_eq!(
        press(&mut app, NamedKey::ArrowRight).as_deref(),
        Some("Light")
    );
    assert_eq!(app.chrome_theme(), AppearanceTheme::Light);
    press(&mut app, NamedKey::Escape);
    assert!(!app.chrome_appearance_open);
    assert_eq!(focus(&app), Some(&THEME));
}

#[test]
fn tabs_and_dividers_work_from_the_keyboard() {
    let mut app = app();
    let tab = |id| FrisketA11yTarget::Tab(TileId(id));
    app.focus_chrome(tab(1));
    show(&mut app);
    press(&mut app, NamedKey::ArrowRight);
    assert_eq!(focus(&app), Some(&tab(2)));
    assert_eq!(app.workspace.focused_tile(), Some(TileId(2)));
    press(&mut app, NamedKey::Delete);
    let tiles = app.workspace.tree().tiles();
    assert!(tiles.iter().all(|tile| tile.id != TileId(2)));
    assert_eq!(focus(&app), Some(&tab(1)));

    let at = cambium::DividerTarget {
        path: workbench::TilePath(Vec::new()),
        index: 0,
    };
    app.focus_chrome(FrisketA11yTarget::Divider(at.clone()));
    show(&mut app);
    let share = |app: &WorkspaceApp| app.workspace.tree().fractions_at(&at.path).unwrap()[0];
    let before = share(&app);
    press(&mut app, NamedKey::ArrowLeft);
    let moved = share(&app);
    assert!(moved < before, "{moved} after {before}");
    assert!(app.step_divider(at.clone(), true), "an assistive request");
    assert!(share(&app) > moved);
}

#[test]
fn a_tab_goes_elsewhere_from_a_menu() {
    let mut app = app();
    let tab = |id| FrisketA11yTarget::Tab(TileId(id));
    let panes = |app: &WorkspaceApp| {
        let of_pane = |stack: &workbench::TabStack| {
            let ids = stack.tabs.iter().map(|tab| tab.id.0);
            ids.collect::<Vec<_>>()
        };
        let mut found = Vec::new();
        let mut left = vec![app.workspace.tree()];
        while let Some(tree) = left.pop() {
            match tree {
                TileTree::Stack(stack) => found.push(of_pane(stack)),
                TileTree::Split { children, .. } => {
                    left.extend(children.iter().rev().map(|child| &child.tree));
                },
            }
        }
        found
    };
    assert_eq!(panes(&app), [vec![1, 2], vec![3]]);
    app.focus_chrome(tab(2));
    show(&mut app);
    let first = press(&mut app, NamedKey::ContextMenu);
    assert_eq!(first.as_deref(), Some("Move tab left"));
    assert_eq!(app.workspace.focused_tile(), Some(TileId(2)));
    let next = press(&mut app, NamedKey::ArrowDown);
    assert_eq!(next.as_deref(), Some("Move into the pane on the right"));
    press(&mut app, NamedKey::Enter);
    assert_eq!(panes(&app), [vec![1], vec![3, 2]]);
    assert_eq!(focus(&app), Some(&tab(2)), "the focus goes with the tab");

    press(&mut app, NamedKey::ContextMenu);
    press(&mut app, NamedKey::Escape);
    assert!(app.chrome_menu.is_none());
    assert_eq!(focus(&app), Some(&tab(2)));

    // The same from the toolbar, with the pointer. A window needs the event loop.
    app.click_chrome_physical("pane-menu").unwrap();
    show(&mut app);
    let ways = app.chrome_model().pane_menu.expect("the menu");
    let last = ways.last().unwrap();
    assert_eq!(last.label, "Move into a new window");
    let out = format!("pane-move-{}", ways.len() - 1);
    app.click_chrome_physical(&out).unwrap();
    assert_eq!(app.tearout_requested, Some(TileId(2)));
    assert!(app.chrome_menu.is_none());
}

#[test]
fn the_pointer_takes_the_keyboard_with_it() {
    let mut app = app();
    app.click_chrome_physical("address").unwrap();
    assert_eq!(show(&mut app).as_deref(), Some("Address"));
    press(&mut app, NamedKey::Tab);
    app.click_chrome_physical("reload").unwrap();
    show(&mut app);
    assert_eq!(focus(&app), None);

    app.focus_chrome(THEME);
    show(&mut app);
    let page = app.workspace.content_rect(TileId(1)).expect("the page");
    app.cursor = (page.x + 5.0, page.y + 5.0);
    app.pointer_down();
    app.pointer_up();
    assert_eq!(focus(&app), None);
}
