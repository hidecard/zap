//! Browser entry point: the real Zepa evaluator (zepa-native without
//! host features) behind one function. Host capabilities (filesystem,
//! network, process, environment) are capability-blocked in this build;
//! memory/output/depth/loop budgets from the native runtime still apply.
use wasm_bindgen::prelude::*;

/// Run Zepa source, return JSON: {"output": string, "error": string|null}
#[wasm_bindgen]
pub fn run_zepa(source: &str) -> String {
    let (output, error) = zepa_native::run_source_captured(source);
    serde_json::json!({ "output": output, "error": error }).to_string()
}

/// Version marker so the playground can prove which build loaded.
#[wasm_bindgen]
pub fn zepa_wasm_version() -> String {
    format!(
        "zepa-wasm {} (zepa-native {})",
        env!("CARGO_PKG_VERSION"),
        "2.12.0"
    )
}
