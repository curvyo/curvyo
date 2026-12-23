//! The File tab's cloud sections and New workspace on the `wasm-bindgen` surface (`specs/yccg-cloud`
//! c1, `ux-notes.md` 18). Pass-throughs to `cloud_list_glue`, which holds and tests the rules.

use wasm_bindgen::prelude::*;

use crate::cloud_list_glue as glue;
use crate::wasm_api::WasmSession;
use crate::wasm_devices::WasmDeviceGroup;

#[wasm_bindgen]
impl WasmDeviceGroup {
    /// Writes workspace `id` (hex) summary `summary_json` into the devices list at once; the
    /// group room hears it by the 15 s rule (answer A2). Whether the list changed.
    pub fn write_summary(&mut self, id: &str, summary_json: &str, now: f64) -> bool {
        glue::write_summary(&mut self.glue, id, summary_json, now)
    }

    /// The first summary of workspace `id` (hex), once per run and only where the list names
    /// none (answer A1). Whether it wrote.
    pub fn write_missing_summary(&mut self, id: &str, summary_json: &str, now: f64) -> bool {
        glue::write_missing_summary(&mut self.glue, id, summary_json, now)
    }

    /// Why New workspace is greyed: the words to show, empty when it may run (18.4, answer A5).
    #[must_use]
    pub fn new_workspace_block(&self, other_tab: bool, signed_in: bool) -> String {
        glue::new_workspace_block(&self.glue, other_tab, signed_in)
    }

    /// Whether another key holder than this device exists (answer A7): `yes`, `no`, or
    /// `unknown` while the group has not been admitted since the page started.
    #[must_use]
    pub fn other_key_holder(&self) -> String {
        glue::other_key_holder(&self.glue)
    }
}

#[wasm_bindgen]
impl WasmSession {
    /// A save of the open workspace document was written at `now` (ms): its registers (the size
    /// that save packed, without this device's previews) go into the workspace list in one
    /// commit, with the `thumb` of `thumbnail` (a PNG that `thumbnail_fits_blob`, sealed and put
    /// before the list push; `undefined` for none). `false` without an open workspace document
    /// or before a written save.
    #[allow(clippy::needless_pass_by_value)] // wasm-bindgen takes an optional array by value
    pub fn workspace_record_save(&mut self, now: f64, thumbnail: Option<Vec<u8>>) -> bool {
        glue::record_save(&mut self.session, now, thumbnail.as_deref())
    }

    /// The registers of the workspace document `document` (hex) that Save to cloud stored as
    /// `file` (size and its own page count) at `now` (ms).
    pub fn workspace_record_document(&mut self, document: &str, file: &[u8], now: f64) -> bool {
        glue::record_document(&mut self.session, document, file, now)
    }

    /// The workspace's summary from its list replica, `{"modified", "bytes", "documents"}`;
    /// empty without a shared workspace.
    #[must_use]
    pub fn workspace_summary_json(&self) -> String {
        glue::session_summary_json(&self.session)
    }

    /// The workspace's summary once after this session committed a list change (a save, a
    /// document created, deleted, restored or moved); empty when none is due (criterion 45a).
    pub fn take_workspace_summary_json(&mut self) -> String {
        glue::take_summary_json(&mut self.session)
    }

    /// The summary a first write may take (answer A1): empty while the list replica is not
    /// caught up with its room.
    #[must_use]
    pub fn workspace_first_summary_json(&self) -> String {
        glue::first_summary_json(&self.session)
    }

    /// Whether the relay admitted this new workspace's room at least once (Cancel deletes it).
    #[must_use]
    pub fn workspace_room_admitted(&self) -> bool {
        self.session.workspace_room_admitted()
    }

    /// Where a new workspace's making stands: `waiting`, `stored`, or why nothing was made
    /// (`cloud-full`, `login-required`, `account-disabled`, `refused`).
    #[must_use]
    pub fn workspace_make_verdict(&self) -> String {
        glue::make_verdict(&self.session)
    }

    /// Create pressed again after "not made": the same session reconnects and asks for the
    /// snapshot again (answer A4).
    pub fn workspace_retry_make(&mut self, now: f64) {
        glue::retry_make(&mut self.session, now);
    }
}

/// A fixed word of the File tab's cloud sections by key; empty for another key.
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_text(key: &str) -> String {
    glue::text(key).to_owned()
}

/// The cloud a held workspace's room lives on, from its marker's `share.json` bytes; empty when
/// they are no room record (criterion 66).
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_marker_server(share_json: &[u8]) -> String {
    glue::marker_server(share_json)
}

/// "Workspaces on cloud.lan".
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_section_name(cloud: &str) -> String {
    curvyo_ui_core::cloud_list_text::section_name(cloud)
}

/// "Box job was not made: ..." for `reason`: `no-answer`, `cloud-full`, `login-required`,
/// `account-disabled`, `storage-full`; any other word is the server's refusal.
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_not_made(name: &str, reason: &str) -> String {
    glue::not_made(name, reason)
}

/// "Box job is not deleted from the server yet. ..." after a Cancel the server did not confirm.
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_not_deleted(name: &str) -> String {
    curvyo_ui_core::cloud_list_text::not_deleted_yet(name)
}

/// "This cloud is full. New changes to Box job stay on this device until ..." (answer A3).
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_cloud_full_alert(name: &str) -> String {
    curvyo_ui_core::cloud_list_text::cloud_full_alert(name)
}

/// "Save Poster to cloud.lan".
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_save_name(project: &str, cloud: &str) -> String {
    curvyo_ui_core::cloud_list_text::save_to_cloud_name(project, cloud)
}

/// "A document with this name exists in Box job."
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_document_exists(workspace: &str) -> String {
    curvyo_ui_core::cloud_list_text::document_exists(workspace)
}

/// "Not saved to Box job: ..." for the browser's full storage (`reason` empty), a switch that
/// runs (`switching`), a workspace held nowhere here (`unavailable`) or the system's reason.
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_not_saved(workspace: &str, reason: &str) -> String {
    glue::not_saved(workspace, reason)
}

/// One workspace row's texts as JSON `{count, line, tooltip, name}`: `place` is `cloud`,
/// `device-only` or a state sentence ("Receiving 7 of 20"), `here` what a browser holds of it
/// (`on-device`, `kept` or ""), `now` in ms, `offset_minutes` east of UTC.
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_row(
    name: &str,
    summary_json: &str,
    place: &str,
    shared_with: u32,
    here: &str,
    now: f64,
    offset_minutes: i32,
) -> String {
    glue::row(
        name,
        summary_json,
        (place, here),
        shared_with,
        now,
        offset_minutes,
    )
}

/// The refusal of a typed workspace or document name, empty when it is fine.
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_name_refusal(name: &str) -> String {
    glue::name_refusal(name)
}

/// The first free name: `wanted`, then "`wanted` 2", ... among the names of `taken_json`.
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_free_name(wanted: &str, taken_json: &str) -> String {
    glue::free_name(wanted, taken_json)
}

/// Whether `name` is among the names of `taken_json` (a JSON array), case aside.
#[wasm_bindgen]
#[must_use]
pub fn cloud_list_name_taken(name: &str, taken_json: &str) -> bool {
    glue::name_taken(name, taken_json)
}
