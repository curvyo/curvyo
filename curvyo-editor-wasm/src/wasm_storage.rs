//! Thin host bridge for the server storage and "Delete from server" of a shared workspace, or of
//! the empty group room of a browser that lost the founding race (`specs/yccg-cloud` criteria 11,
//! 12, 16 and 133 e). The state is in `share_view_json`; the words
//! are `curvyo_ui_core::cloud_storage_text`'s.

use curvyo_sync_core::SessionError;
use curvyo_ui_core::cloud_storage_text as texts;
use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;
use crate::wasm_devices::WasmDeviceGroup;

#[wasm_bindgen]
impl WasmSession {
    /// Asks the server to delete this shared workspace's room. Empty when the request went out
    /// (the answer is the share view's `deleted` or `delete.failed`), else the sentence why not.
    pub fn delete_from_server(&mut self) -> String {
        refusal(self.session.delete_from_server())
    }
}

#[wasm_bindgen]
impl WasmDeviceGroup {
    /// Asks the server to delete this group's own room. Empty when the request went out (the
    /// answer is `deleted`), else the sentence why not.
    pub fn delete_from_server(&mut self) -> String {
        refusal(self.glue.delete_room())
    }
}

/// The sentence of a deletion that was not asked, empty when it was.
fn refusal(asked: Result<(), SessionError>) -> String {
    match asked {
        Ok(()) => String::new(),
        Err(SessionError::NotAdmin) => texts::ONLY_ADMIN.to_owned(),
        Err(SessionError::Offline) => curvyo_ui_core::membership_text::NOT_CONNECTED.to_owned(),
        Err(_) => curvyo_ui_core::membership_text::COULD_NOT.to_owned(),
    }
}

/// `{"button", "confirm", "cancel", "deleting", "deletedState", "ok"}`: the fixed words of
/// "Delete from server" (UX notes 7.4 and 7.5).
#[wasm_bindgen]
#[must_use]
pub fn cloud_storage_texts_json() -> String {
    serde_json::json!({
        "button": texts::DELETE_BUTTON,
        "confirm": texts::DELETE_CONFIRM,
        "cancel": texts::DELETE_CANCEL,
        "deleting": texts::DELETING,
        "deletedState": texts::DELETED_STATE,
        "ok": texts::OK,
    })
    .to_string()
}

/// "Could not delete Box job from the server: the server did not answer in time. Nothing was
/// deleted."
#[wasm_bindgen]
#[must_use]
pub fn cloud_delete_timeout(name: &str) -> String {
    texts::delete_timeout(name)
}
