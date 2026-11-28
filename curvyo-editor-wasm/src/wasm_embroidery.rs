//! Thin host bridge of embroidery pages (`specs/0160-embroidery` slice 1, ADR 0098): the Add page
//! machine list.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

#[wasm_bindgen]
impl WasmSession {
    /// The machine list of Add page with Embroidery.
    pub fn embroidery_profiles_json(&self) -> String {
        self.session.embroidery_profiles_json()
    }
}
