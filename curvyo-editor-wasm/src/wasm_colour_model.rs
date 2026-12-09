//! The Picker tab's colour model fields and the CMYK profile as a `wasm-bindgen` surface
//! (`specs/0022-color-management` R10, ADR p9z7): strings, scalars and byte arrays only (ADR 0001
//! §5). Every method passes straight to `Session` (`session/colour_model.rs`).

use curvyo_ui_core::MAX_CMYK_PROFILE_BYTES;
use wasm_bindgen::prelude::*;

use crate::session::ColourSide;
use crate::wasm_api::WasmSession;

#[wasm_bindgen]
impl WasmSession {
    /// The fields of the chosen model for `side` (`"stroke"` or `"fill"`) as JSON; `{}` for another
    /// side.
    pub fn colour_model_json(&mut self, side: &str) -> String {
        ColourSide::from_name(side)
            .map_or_else(|| "{}".to_owned(), |s| self.session.colour_model_json(s))
    }

    /// Chooses the model of the strip (`"rgb"`, `"hsl"`, `"hsv"`, `"cmyk"`) for both blocks.
    pub fn set_colour_model(&mut self, name: &str) -> bool {
        self.session.set_colour_model(name)
    }

    /// A tick of a drag on field `index`, shown without writing; the release is
    /// `commit_style_preview`.
    pub fn preview_colour_field(&mut self, side: &str, index: u32, value: f64) {
        if let Some(side) = ColourSide::from_name(side) {
            self.session
                .preview_colour_field(side, index as usize, value);
        }
    }

    /// Enter or Tab in field `index`: `"committed"`, `"unchanged"` or `"invalid:<code>"`.
    pub fn set_colour_field_text(&mut self, side: &str, index: u32, text: &str) -> String {
        ColourSide::from_name(side).map_or_else(
            || "unchanged".to_owned(),
            |s| self.session.set_colour_field_text(s, index as usize, text),
        )
    }

    /// An arrow key on field `index`: `steps` whole units, one commit.
    pub fn step_colour_field(&mut self, side: &str, index: u32, steps: i32) {
        if let Some(side) = ColourSide::from_name(side) {
            self.session.step_colour_field(side, index as usize, steps);
        }
    }

    /// Loads the CMYK profile `bytes` of the file `file_name`: empty when taken, else the line the
    /// panel shows ("Not a CMYK profile.", "File is too large.").
    pub fn load_cmyk_profile(&mut self, bytes: &[u8], file_name: &str) -> String {
        self.session
            .load_cmyk_profile(bytes, file_name)
            .err()
            .map_or_else(String::new, |e| e.to_string())
    }

    /// The app's stored profile, read at start; one that no longer reads is no profile.
    pub fn restore_cmyk_profile(&mut self, bytes: &[u8], file_name: &str) {
        self.session.restore_cmyk_profile(bytes, file_name);
    }

    /// Forget profile.
    pub fn forget_cmyk_profile(&mut self) -> bool {
        self.session.forget_cmyk_profile()
    }
}

/// The most bytes of a CMYK profile the host reads (criterion 87), one more than which is refused.
#[wasm_bindgen]
#[must_use]
pub fn max_cmyk_profile_bytes() -> u32 {
    u32::try_from(MAX_CMYK_PROFILE_BYTES).unwrap_or(u32::MAX)
}
