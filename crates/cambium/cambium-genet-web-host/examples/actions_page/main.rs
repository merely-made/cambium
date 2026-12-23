#![cfg(target_arch = "wasm32")]

mod page;

use cambium_genet_web_host::mount;
use cambium_rootstock::{CloseDisposition, HostFont, HostHooks, HostOptions, Init};
use wasm_bindgen::prelude::*;

use page::{Board, Child, DIAL};

#[wasm_bindgen]
pub async fn start(canvas_id: String) -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(&canvas_id))
        .ok_or_else(|| JsValue::from_str(&format!("no element with id {canvas_id:?}")))?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| JsValue::from_str(&format!("{canvas_id:?} is not a canvas")))?;
    let options = HostOptions {
        title: "Actions page".into(),
        ..Default::default()
    };
    mount(
        canvas,
        options,
        |_window, _commands, _wake| Init {
            state: Board::default(),
            logic: page::page as fn(&Board) -> Child,
            sheet: page::SHEET.to_string(),
            fonts: vec![HostFont {
                family: None,
                bytes: include_bytes!("../../../../../testing/assets/fonts/Roboto-Regular.ttf")
                    .to_vec(),
            }],
            images: Vec::new(),
        },
        HostHooks {
            prepare_presentation: Box::new(|_, _| None),
            frame: Box::new(|ctx| {
                let missing = !ctx.leaves.contains(&DIAL);
                if missing {
                    ctx.leaves.insert(DIAL, Box::new(page::dial()));
                }
                missing
            }),
            after_dispatch: Box::new(|_ctx| {}),
            after_frame: Box::new(|_ctx| {}),
            after_wake: Box::new(|_ctx| {}),
            close_request: Box::new(|_ctx, _request| CloseDisposition::KeepVisible),
            focused_text: Box::new(|_runner| None),
            key_intercept: Box::new(|_runner, _press| false),
        },
    )
    .await
    .map_err(|error| JsValue::from_str(&error))?;
    Ok(())
}
