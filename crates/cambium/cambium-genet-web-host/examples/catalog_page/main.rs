//! The component catalog on a page.
#![cfg(target_arch = "wasm32")]

#[allow(dead_code)]
#[path = "../../../cambium/examples/component_catalog.rs"]
mod component_catalog;
#[path = "../../../cambium-genet-winit-host/examples/catalog/look.rs"]
mod look;

use cambium_genet_web_host::mount;
use cambium_rootstock::{HostFont, HostHooks, HostOptions, Init, PresentationChoice};
use wasm_bindgen::prelude::*;

use component_catalog::{CatalogLogic, CatalogState};

#[wasm_bindgen]
pub async fn start(canvas_id: String, renderer: String) -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(&canvas_id))
        .ok_or_else(|| JsValue::from_str(&format!("no element with id {canvas_id:?}")))?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| JsValue::from_str(&format!("{canvas_id:?} is not a canvas")))?;
    let mut options = HostOptions {
        title: "Cambium catalog".into(),
        wgpu_portable_scene: renderer == "portable",
        ..Default::default()
    };
    if renderer == "webgl" {
        options.presentation_choice = PresentationChoice::WebGl2;
    }
    mount(
        canvas,
        options,
        |_window, _commands, _wake| Init {
            state: CatalogState::default(),
            logic: component_catalog::catalog as CatalogLogic,
            sheet: look::sheet(Default::default()),
            fonts: vec![HostFont {
                family: None,
                bytes: include_bytes!("../../../../../testing/assets/fonts/Roboto-Regular.ttf")
                    .to_vec(),
            }],
            images: Vec::new(),
        },
        HostHooks {
            frame: Box::new(|ctx| {
                look::follow(ctx);
                *ctx.leaves = component_catalog::catalog_leaves(ctx.runner.state());
                false
            }),
            after_dispatch: Box::new(look::follow),
            ..HostHooks::inert()
        },
    )
    .await
    .map_err(|error| JsValue::from_str(&error))?;
    Ok(())
}
