//! The component catalog against WCAG 2.2 and ARIA, in both of its widths. Its other states are
//! checked where `component_catalog.scn` gets to them.
use accesskit::Role;
use cambium_genet_winit_host::{Harness, Init, inert_hooks};
use cambium_rootstock::conformance::{Excused, Rule, Waiver};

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

#[test]
fn the_catalog_conforms() {
    let mut wrong = String::new();
    for (name, width) in [("narrow", 420.0), ("regular", 1180.0)] {
        let mut hooks = inert_hooks();
        hooks.frame = Box::new(|ctx| {
            *ctx.leaves = component_catalog::catalog_leaves(ctx.runner.state());
            false
        });
        let init = Init {
            state: CatalogState::default(),
            logic: component_catalog::catalog as CatalogLogic,
            sheet: component_catalog::theme(),
            fonts: Vec::new(),
            images: Vec::new(),
        };
        let mut page: Harness<CatalogState, CatalogLogic, CatalogView> =
            Harness::with_hooks(init, hooks);
        page.prepare_frame();
        page.layout_at(width, 900.0);
        let report = page.conformance(&close_buttons());
        assert!(report.nodes > 300, "{name}: only {} nodes", report.nodes);
        if !report.findings.is_empty() {
            wrong += &format!("{name}, {} faults:\n{report}", report.findings.len());
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}
