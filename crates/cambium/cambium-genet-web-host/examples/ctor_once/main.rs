#![cfg(target_arch = "wasm32")]

use core::sync::atomic::{AtomicU32, Ordering};

use cambium_genet_web_host::run_static_constructors_once;
use wasm_bindgen::prelude::*;

static RUNS: AtomicU32 = AtomicU32::new(0);

extern "C" fn count_run() {
    RUNS.fetch_add(1, Ordering::Relaxed);
}

#[used]
#[unsafe(link_section = ".init_array")]
static COUNT_RUNS: extern "C" fn() = count_run;

#[wasm_bindgen(start)]
pub fn start() {
    run_static_constructors_once();
}

#[wasm_bindgen]
pub fn ctor_runs() -> u32 {
    RUNS.load(Ordering::Relaxed)
}

#[wasm_bindgen]
pub fn run_helper_again() {
    run_static_constructors_once();
}

#[wasm_bindgen]
pub fn echo(text: String) -> String {
    text
}
