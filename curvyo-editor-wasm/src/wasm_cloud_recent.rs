//! A cloud section's Recent on the `wasm-bindgen` surface (`specs/yccg-cloud` c3, `ux-notes.md`
//! 21). Pass-throughs to `cloud_recent_glue`, which holds and tests the rules.

use wasm_bindgen::prelude::*;

use crate::cloud_recent_glue as glue;
use crate::wasm_api::WasmSession;
use crate::wasm_devices::WasmDeviceGroup;

#[wasm_bindgen]
impl WasmDeviceGroup {
    /// Records the session's opening `opening_json` (`take_recent_opening_json`) at `now` (ms):
    /// in the list at once, out by c1's 15 s rule. Whether it wrote.
    pub fn record_recent_opening(&mut self, opening_json: &str, now: f64) -> bool {
        glue::record_opening(&mut self.glue, opening_json, now)
    }

    /// Remove of the entry of `document` (hex), at once on every device.
    pub fn remove_recent(&mut self, document: &str, now: f64) -> bool {
        glue::remove(&mut self.glue, document, now)
    }

    /// Clear list, at once on every device.
    pub fn clear_recent(&mut self, now: f64) -> bool {
        glue::clear(&mut self.glue, now)
    }

    /// "Keep a recent list" on or off; off also clears.
    pub fn set_keep_recent(&mut self, on: bool, now: f64) -> bool {
        glue::set_keep(&mut self.glue, on, now)
    }

    /// One section's Recent rows as JSON (`cloud_recent_glue::rows_json`): `section_json` the
    /// section's workspace rows `[{id, name}]`, `held_json` the held lists `[{workspace,
    /// documents}]`.
    #[must_use]
    pub fn recent_rows_json(
        &self,
        section_json: &str,
        held_json: &str,
        now: f64,
        offset_minutes: i32,
    ) -> String {
        glue::rows_json(&self.glue, section_json, held_json, now, offset_minutes)
    }
}

#[wasm_bindgen]
impl WasmSession {
    /// The opening of the document this session bound to its workspace link, once, as
    /// `{"workspace", "document", "path"}`; empty when none is due.
    pub fn take_recent_opening_json(&mut self) -> String {
        self.session
            .take_recent_opening()
            .map(|opening| glue::opening_json(&opening))
            .unwrap_or_default()
    }

    /// The held list's documents with their paths, `{"workspace", "documents": {hex: [path]}}`;
    /// empty without a workspace link.
    #[must_use]
    pub fn workspace_recent_paths_json(&self) -> String {
        glue::held_paths_json(self.session.workspace_recent_paths())
    }
}

/// A fixed word of a cloud's Recent by key; empty for another key.
#[wasm_bindgen]
#[must_use]
pub fn cloud_recent_text(key: &str) -> String {
    glue::text(key).to_owned()
}

/// "Recent on cloud.lan".
#[wasm_bindgen]
#[must_use]
pub fn cloud_recent_section_name(cloud: &str) -> String {
    curvyo_ui_core::cloud_recent_text::recent_section_name(cloud)
}

/// A row's accessible name with its state (`receiving`, `not-available-offline`,
/// `not-on-this-computer`, else normal).
#[wasm_bindgen]
#[must_use]
pub fn cloud_recent_row_name(name: &str, line: &str, state: &str) -> String {
    glue::row_name(name, line, state)
}

/// The group line of a page on another site whose cloud requires a login (criterion 59 d).
#[wasm_bindgen]
#[must_use]
pub fn cloud_login_required_other_site(cloud: &str) -> String {
    curvyo_ui_core::cloud_access_text::login_required_other_site(cloud)
}
