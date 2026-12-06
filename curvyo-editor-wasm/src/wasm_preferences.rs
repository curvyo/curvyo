//! The `wasm-bindgen` surface of the per-user preferences (`specs/0175-editing-basics`
//! criteria 15 to 22): the page reads and writes the text of `preferences.toml` and hands it to
//! the session; the values and their format are `curvyo-ui-core`'s.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

#[wasm_bindgen]
impl WasmSession {
    /// Takes the text of `preferences.toml`; unreadable text gives the defaults.
    pub fn load_preferences(&mut self, text: &str) {
        self.session.load_preferences(text);
    }

    /// The text to write to `preferences.toml`, unknown keys kept.
    #[must_use]
    pub fn preferences_text(&self) -> String {
        self.session.preferences_text()
    }

    /// Whether a Select drag draws the outline of the original ("Show original while moving").
    #[must_use]
    pub fn show_drag_ghost(&self) -> bool {
        self.session.show_drag_ghost()
    }

    /// Switches the drag ghost: the next frame, also of a running drag, draws it or not.
    pub fn set_show_drag_ghost(&mut self, on: bool) {
        self.session.set_show_drag_ghost(on);
    }
}
