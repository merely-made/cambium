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

type Page = Harness<CatalogState, CatalogLogic, CatalogView>;

/// The catalog with `look` beside its own sheets.
fn page(look: &str, width: f32) -> Page {
    let mut hooks = inert_hooks();
    hooks.frame = Box::new(|ctx| {
        *ctx.leaves = component_catalog::catalog_leaves(ctx.runner.state());
        false
    });
    let init = Init {
        state: CatalogState::default(),
        logic: component_catalog::catalog as CatalogLogic,
        sheet: format!("{look}\n{}", component_catalog::theme()),
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let mut page = Harness::with_hooks(init, hooks);
    page.prepare_frame();
    page.layout_at(width, 900.0);
    page
}

/// What the checker finds, under the name of the look.
fn faults(name: &str, mut page: Page) -> String {
    let mut waivers = close_buttons();
    waivers.push(always_focused());
    let report = page.conformance(&waivers);
    assert!(report.nodes > 300, "{name}: only {} nodes", report.nodes);
    match report.findings.len() {
        0 => String::new(),
        count => format!("{name}, {count} faults:\n{report}"),
    }
}

#[test]
fn the_catalog_conforms() {
    let widths = [("narrow", 420.0), ("regular", 1180.0)];
    let wrong = widths.map(|(name, width)| faults(name, page("", width)));
    assert!(wrong.concat().is_empty(), "{}", wrong.concat());
}

/// One after another they take half an hour in a debug build, so several run at once.
fn in_every_look(looks: Vec<(String, String, f32)>) {
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, |all| all.get().div_ceil(2));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((name, look, width)) =
                    looks.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let found = faults(name, page(look, *width));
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
        modes.clone().map(|mode| {
            let look = theme.palette_for_mode(&mode).unwrap();
            let name = format!("{} in {}", theme.name, mode.as_key());
            (name, look.css_custom_properties(), 1180.0)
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
    let right_to_left = ":root { direction: rtl; }";
    let looks = [
        ("compact", density(Density::Compact), 1180.0),
        ("roomy", density(Density::Roomy), 1180.0),
        ("320 px", String::new(), 320.0),
        // Everything grows with the text, so the window has room for half as much.
        ("text at 200%", String::new(), 590.0),
        ("right to left", right_to_left.into(), 1180.0),
        ("right to left, narrow", right_to_left.into(), 420.0),
    ];
    in_every_look(
        looks
            .map(|(name, look, width)| (name.into(), look, width))
            .into(),
    );
}
