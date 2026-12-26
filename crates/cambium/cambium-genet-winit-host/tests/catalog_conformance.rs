//! The component catalog against WCAG 2.2 and ARIA, in both of its widths. Its other states are
//! checked where `component_catalog.scn` gets to them.
use accesskit::Role;
use cambium_genet_winit_host::{Harness, Init, inert_hooks};
use cambium_rootstock::conformance::{Excused, Rule, Waiver};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use tabard::measures::{Density, Measures};
use tabard::theme::registry::{Mode, ThemeRegistry};

#[allow(dead_code)]
#[path = "../../cambium/examples/component_catalog.rs"]
mod component_catalog;
use component_catalog::{CatalogLogic, CatalogState, CatalogView};

/// ARIA lets a tab list hold nothing but tabs, and a tab nothing that can be pressed. A button that
/// closes a tab fits nowhere, so it stays beside its tab, where Tab gets to it. Delete closes a tab
/// as well.
fn close_buttons() -> Vec<Waiver> {
    ["", "Notes", "With close buttons"]
        .map(|name| {
            let lists = Excused::Named(Role::TabList, name.into());
            Waiver::new(
                Rule::Children,
                lists,
                "it holds the buttons that close its tabs",
            )
        })
        .into()
}

/// The catalog shows what a drawn button looks like with the focus, so this one looks no different
/// when it gets it.
fn always_focused() -> Waiver {
    let shown = Excused::Named(Role::Button, "Focused".into());
    Waiver::new(
        Rule::FocusVisible,
        shown,
        "it is always drawn with its ring",
    )
}

/// A table that is wider than its place scrolls to its last column, but not from right to left:
/// Genet doesn't count what lies past a left edge yet.
fn past_the_left_edge() -> impl Iterator<Item = Waiver> {
    let hours = [
        (6, "Paint the shed"),
        (1, "Order seeds"),
        (2, "Mend the gate"),
        (1, "Call the vet"),
        (3, "Sharpen tools"),
        (2, "Clear the gutter"),
    ];
    let cells = hours.map(|(hours, task)| {
        let said = format!("{hours} Less hours for {task} More hours for {task}");
        (Role::GridCell, said)
    });
    let headers = [(Role::ColumnHeader, "Hours"), (Role::Button, "Status")];
    let headers = headers.map(|(role, name)| (role, name.to_owned()));
    let columns = cells.into_iter().chain(headers);
    let columns = columns.map(|(role, name)| (Rule::Reflow, role, name));
    let words = (Rule::Words, Role::Cell, "syncing".to_owned());
    columns.chain([words]).map(|(rule, role, name)| {
        let cut = Excused::Named(role, name);
        Waiver::new(rule, cut, "Genet doesn't scroll to it")
    })
}

/// The names of pane tabs that a narrow window cuts off, and the long ones of shaped tabs. Their
/// sheets ask for dots at the end.
fn without_dots(width: f32) -> impl Iterator<Item = Waiver> {
    let cut = match width {
        ..400.0 => 3,
        ..500.0 => 2,
        _ => 0,
    };
    let tabs = ["Settings", "Preview", "Activity"].into_iter();
    let long = [
        "Notes on the long way round",
        "Sources that were hard to find",
        "History of the whole undertaking",
        "Links to everything else there is",
    ];
    tabs.take(cut).chain(long).map(|name| {
        let tab = Excused::Named(Role::Tab, name.into());
        Waiver::new(Rule::Words, tab, "Genet draws no dots yet")
    })
}

type Page = Harness<CatalogState, CatalogLogic, CatalogView>;

/// What a reader may set by WCAG 1.4.12 without losing any words.
const SPACED: &str = "* { line-height:1.5 !important; letter-spacing:0.12em !important; \
    word-spacing:0.16em !important; } p { margin-bottom:2em !important; }";

/// The catalog with a look of its own.
struct Look {
    name: String,
    /// Stands beside the catalog's own sheets.
    sheet: String,
    width: f32,
    right_to_left: bool,
}

fn page(look: &Look) -> Page {
    let mut hooks = inert_hooks();
    hooks.frame = Box::new(|ctx| {
        *ctx.leaves = component_catalog::catalog_leaves(ctx.runner.state());
        false
    });
    let mut state = CatalogState::default();
    state.right_to_left = look.right_to_left;
    let init = Init {
        state,
        logic: component_catalog::catalog as CatalogLogic,
        sheet: format!("{}\n{}", look.sheet, component_catalog::theme()),
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let mut page = Harness::with_hooks(init, hooks);
    page.prepare_frame();
    page.layout_at(look.width, 900.0);
    page
}

/// What the checker finds under the name of the look, and the waivers that it has no use for.
fn faults(look: &Look) -> String {
    let name = &look.name;
    let mut waivers = close_buttons();
    waivers.push(always_focused());
    waivers.extend(without_dots(look.width));
    if look.right_to_left && look.width < 500.0 {
        waivers.extend(past_the_left_edge());
    }
    let report = page(look).conformance(&waivers);
    assert!(report.nodes > 300, "{name}: only {} nodes", report.nodes);
    match report.findings.len() + report.unused.len() {
        0 => String::new(),
        count => format!("{name}, {count} faults:\n{report}"),
    }
}

#[test]
fn the_catalog_conforms() {
    let widths = [("narrow", 420.0), ("regular", 1180.0)];
    let wrong = widths.map(|(name, width)| {
        faults(&Look {
            name: name.into(),
            sheet: String::new(),
            width,
            right_to_left: false,
        })
    });
    assert!(wrong.concat().is_empty(), "{}", wrong.concat());
}

/// One after another they take half an hour in a debug build, so several run at once.
fn in_every_look(looks: Vec<Look>) {
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, |all| all.get().div_ceil(2));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(look) = looks.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let found = faults(look);
                    if !found.is_empty() {
                        wrong.lock().unwrap().push(found);
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(wrong.is_empty(), "{}", wrong.concat());
}

#[test]
#[ignore = "minutes in a debug build"]
fn the_catalog_conforms_in_every_theme() {
    let registry = ThemeRegistry::default();
    let modes = [Mode::Light, Mode::Dark, Mode::HcLight, Mode::HcDark];
    let looks = registry.list().into_iter().flat_map(|theme| {
        modes.clone().map(|mode| Look {
            name: format!("{} in {}", theme.name, mode.as_key()),
            sheet: theme
                .palette_for_mode(&mode)
                .unwrap()
                .css_custom_properties(),
            width: 1180.0,
            right_to_left: false,
        })
    });
    in_every_look(looks.collect());
}

#[test]
#[ignore = "minutes in a debug build"]
fn the_catalog_conforms_in_every_size_and_from_right_to_left() {
    let density = |density: Density| {
        let measures = Measures {
            density,
            ..Measures::default()
        };
        measures.css_custom_properties()
    };
    let looks = [
        ("compact", density(Density::Compact), 1180.0, false),
        ("roomy", density(Density::Roomy), 1180.0, false),
        ("320 px", String::new(), 320.0, false),
        // Everything grows with the text, so the window has room for half as much.
        ("text at 200%", String::new(), 590.0, false),
        ("spaced words", SPACED.into(), 1180.0, false),
        ("spaced words, 320 px", SPACED.into(), 320.0, false),
        ("right to left", String::new(), 1180.0, true),
        ("right to left, narrow", String::new(), 420.0, true),
    ];
    let looks = looks.map(|(name, sheet, width, right_to_left)| Look {
        name: name.into(),
        sheet,
        width,
        right_to_left,
    });
    in_every_look(looks.into());
}
