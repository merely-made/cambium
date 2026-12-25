//! Goes through the component catalog by role and name alone, as `component_catalog.scn` says.
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use cambium_genet_winit_host::{Harness, HostHooks, Init, inert_hooks};
use taproot::{Outcome, ProbeSnapshot, Scenario};

#[allow(dead_code)]
#[path = "../../cambium/examples/component_catalog.rs"]
mod component_catalog;
use component_catalog::{CatalogLogic, CatalogState, CatalogView};

struct Catalog {
    sheet: String,
    outcome: Rc<RefCell<Option<Outcome>>>,
}

impl mandrake::Product for Catalog {
    type State = CatalogState;
    type Logic = CatalogLogic;
    type View = CatalogView;
    const KIND: &'static str = "catalog";
    const SURFACE: &'static str = "catalog";
    const LOG_PREFIX: &'static str = "catalog";

    fn sheet(&self) -> &str {
        &self.sheet
    }

    fn snapshot(&self, _: &mandrake::Ctx<'_, Self>, _: usize, _: f32) -> ProbeSnapshot {
        ProbeSnapshot::default()
    }

    fn complete(
        &mut self,
        _: &mut mandrake::Ctx<'_, Self>,
        outcome: &Outcome,
    ) -> Result<(), String> {
        *self.outcome.borrow_mut() = Some(outcome.clone());
        Ok(())
    }
}

#[test]
fn the_catalog_is_used_by_role_and_name() {
    let script = include_str!("../../cambium/examples/component_catalog.scn");
    let scenario = Scenario::parse(script).expect("the script reads");
    let outcome = Rc::new(RefCell::new(None));
    let sheet = component_catalog::theme();
    let product = Catalog {
        sheet: sheet.clone(),
        outcome: outcome.clone(),
    };
    let exit = Rc::new(Cell::new(0));
    let mut lane = mandrake::Lane::new(product, Some(scenario), None::<PathBuf>, None, exit);
    let hooks: HostHooks<CatalogState, CatalogLogic, CatalogView> = HostHooks {
        after_frame: Box::new(move |ctx| lane.after_frame(ctx)),
        ..inert_hooks()
    };
    let init = Init {
        state: CatalogState::default(),
        logic: component_catalog::catalog as CatalogLogic,
        sheet,
        fonts: Vec::new(),
        images: Vec::new(),
    };
    let mut host = Harness::with_hooks(init, hooks);
    while !host.close_requested() {
        host.layout_at(900.0, 700.0);
        host.after_frame();
        host.drain_pointer();
        host.after_dispatch();
    }
    let outcome = outcome.borrow_mut().take().expect("an outcome");
    assert!(outcome.ok, "{:#?}", outcome.log);
}
