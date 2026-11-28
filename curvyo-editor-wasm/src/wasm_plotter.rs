//! Thin host bridge of plotter pages (`specs/0159-cutting-plotter` slice 1, ADR 0098): the Add page
//! machine list.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

#[wasm_bindgen]
impl WasmSession {
    /// The machine list of Add page with Plotter.
    pub fn plotter_profiles_json(&self) -> String {
        self.session.plotter_profiles_json()
    }

    /// Pick work area `index` of the active plotter or embroidery page's machine (lead decision
    /// 2026-11-28); whether it changed.
    pub fn pick_work_area(&mut self, index: usize) -> bool {
        self.session.pick_work_area(index)
    }
}
