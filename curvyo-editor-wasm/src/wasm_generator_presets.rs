//! The generator presets' `wasm-bindgen` surface (`specs/0151-generator-ui-polish` slice 3, ADR
//! 0105): the record texts in, the host writes out, the preset row and the Library's Generators
//! set as JSON; strings and scalars only (ADR 0001 §5). Every method passes straight to `Session`
//! (`session/generators/presets.rs`).

use curvyo_document_core::Point;
use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

/// Unix milliseconds from the page's clock (a clock before 1970 reads as 0).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a clock far inside u64
fn millis(now_ms: f64) -> u64 {
    now_ms.max(0.0) as u64
}

#[wasm_bindgen]
impl WasmSession {
    /// Reads the listed preset records, `[{"name": "<id>.json", "text": "..."}]`.
    pub fn load_generator_presets(&mut self, json: &str) {
        self.session.load_generator_presets_json(json);
    }

    /// The host writes made since the last call, as a JSON array.
    pub fn take_generator_preset_writes(&mut self) -> String {
        self.session.take_generator_preset_writes_json()
    }

    /// The preset row of the Generator block as JSON, or `null` without a block.
    #[must_use]
    pub fn generator_presets_json(&self) -> String {
        self.session.generator_presets_json()
    }

    /// Save as preset; an empty `name` takes the automatic name.
    pub fn save_generator_preset(&mut self, name: &str, keep_content: bool, now_ms: f64) -> String {
        let name = (!name.is_empty()).then_some(name);
        self.session
            .save_generator_preset(name, keep_content, millis(now_ms))
    }

    /// Applies the preset `id` to the block's object.
    pub fn apply_generator_preset(&mut self, id: &str) -> String {
        self.session.apply_generator_preset(id)
    }

    /// Update preset from the block's values.
    pub fn update_generator_preset(&mut self, id: &str, keep_content: bool, now_ms: f64) -> String {
        self.session
            .update_generator_preset(id, keep_content, millis(now_ms))
    }

    /// Renames the preset `id`.
    pub fn rename_generator_preset(&mut self, id: &str, name: &str, now_ms: f64) -> String {
        self.session
            .rename_generator_preset(id, name, millis(now_ms))
    }

    /// Deletes the preset `id`.
    pub fn delete_generator_preset(&mut self, id: &str) -> bool {
        self.session.delete_generator_preset(id)
    }

    /// The Library's Generators set as JSON.
    #[must_use]
    pub fn library_generators_json(&self) -> String {
        self.session.library_generators_json()
    }

    /// The drawing of a kind's Library tile as JSON `{d, width, height}`, empty for none.
    #[must_use]
    pub fn library_generator_ghost_json(&self, kind: &str) -> String {
        self.session.library_generator_ghost_json(kind)
    }

    /// Places `kind` from the Library with the preset `preset` (empty: the values last used), at
    /// the document point `(x, y)` when `at` is set, else the visible middle. Empty on success,
    /// else the reason.
    pub fn place_from_library(
        &mut self,
        kind: &str,
        preset: &str,
        at: bool,
        x: f64,
        y: f64,
    ) -> String {
        let preset = (!preset.is_empty()).then_some(preset);
        let at = at.then(|| Point::new(x, y));
        self.session.place_from_library(kind, preset, at)
    }
}
