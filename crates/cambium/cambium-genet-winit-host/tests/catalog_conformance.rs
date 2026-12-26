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

/// A grid that is wider than its place scrolls to its last column, but not from right to left:
/// Genet doesn't count what lies past a left edge yet.
fn cut_off() -> impl Iterator<Item = Waiver> {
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
    cells.into_iter().chain(headers).map(|(role, name)| {
        let cut = Excused::Named(role, name);
        Waiver::new(Rule::Reflow, cut, "Genet doesn't scroll to it")
    })
}

type Page = Harness<CatalogState, CatalogLogic, CatalogView>;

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

/// What the checker finds, under the name of the look.
fn faults(look: &Look) -> String {
    let name = &look.name;
    let mut waivers = close_buttons();
    waivers.push(always_focused());
    if look.right_to_left {
        waivers.extend(cut_off());
    }
    let report = page(look).conformance(&waivers);
    assert!(report.nodes > 300, "{name}: only {} nodes", report.nodes);
    match report.findings.len() {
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
