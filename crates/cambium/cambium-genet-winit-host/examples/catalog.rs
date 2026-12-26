//! The component catalog in a window. On macOS `--operate` works through it and says what it found.
use cambium_genet_winit_host::{HostFont, HostHooks, HostOptions, Init, run};

#[allow(dead_code)]
#[path = "../../cambium/examples/component_catalog.rs"]
mod component_catalog;
#[path = "catalog/look.rs"]
mod look;
#[cfg(target_os = "macos")]
#[path = "catalog/macos.rs"]
mod macos;
use component_catalog::{CatalogLogic, CatalogState, CatalogView};

fn main() -> Result<(), winit::error::EventLoopError> {
    let mut hooks: HostHooks<CatalogState, CatalogLogic, CatalogView> = HostHooks::inert();
    hooks.frame = Box::new(|ctx| {
        look::follow(ctx);
        *ctx.leaves = component_catalog::catalog_leaves(ctx.runner.state());
        false
    });
    hooks.after_dispatch = Box::new(look::follow);
    #[cfg(target_os = "macos")]
    if std::env::args().any(|said| said == "--operate") {
        macos::operate(&mut hooks);
    }
    let options = HostOptions {
        title: "Cambium catalog".into(),
        ..Default::default()
    };
    run(
        options,
        |_, _, _| Init {
            state: CatalogState::default(),
            logic: component_catalog::catalog as CatalogLogic,
            sheet: look::sheet(Default::default()),
            fonts: vec![HostFont {
                family: None,
                bytes: include_bytes!("../../../../testing/assets/fonts/Roboto-Regular.ttf")
                    .to_vec(),
            }],
            images: Vec::new(),
        },
        hooks,
    )
}
