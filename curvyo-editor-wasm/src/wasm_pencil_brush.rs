//! The Pencil's brushes on the `wasm-bindgen` surface (`specs/0158-pen-display` slice 4, ADR 0095
//! amendment B9): what the Pencil bar and the pen strip set for the next stroke. A further
//! `impl WasmSession` block, every method a pass-through to `Session`.

use curvyo_ui_core::{Brush, DrawProfile};
use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

#[wasm_bindgen]
impl WasmSession {
    /// The brush: `"round"`, `"calligraphy"` or `"marker"`.
    #[must_use]
    pub fn pencil_brush(&self) -> String {
        self.session.pencil_brush().code().to_owned()
    }

    /// Sets the brush by code; false for an unknown code.
    pub fn set_pencil_brush(&mut self, code: &str) -> bool {
        let Some(brush) = Brush::from_code(code) else {
            return false;
        };
        self.session.set_pencil_brush(brush);
        true
    }

    /// The Calligraphy nib angle in whole degrees, 0 to 179.
    #[must_use]
    pub fn pencil_nib_angle(&self) -> f64 {
        self.session.pencil_nib_angle()
    }

    /// Sets the nib angle in degrees (rounded, clamped to 0 to 179); false for not a number.
    pub fn set_pencil_nib_angle(&mut self, degrees: f64) -> bool {
        self.session.set_pencil_nib_angle(degrees)
    }

    /// Whether Blob is on.
    #[must_use]
    pub fn pencil_blob(&self) -> bool {
        self.session.pencil_blob()
    }

    /// Turns Blob on or off.
    pub fn set_pencil_blob(&mut self, on: bool) {
        self.session.set_pencil_blob(on);
    }

    /// The draw-time profile: `"pressure"`, `"uniform"`, `"taper-start"`, `"taper-end"` or
    /// `"taper-both"`.
    #[must_use]
    pub fn pencil_profile(&self) -> String {
        self.session.pencil_profile().code().to_owned()
    }

    /// Sets the draw-time profile by code; false for an unknown code.
    pub fn set_pencil_profile(&mut self, code: &str) -> bool {
        let Some(profile) = DrawProfile::from_code(code) else {
            return false;
        };
        self.session.set_pencil_profile(profile);
        true
    }
}
