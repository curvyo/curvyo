//! The `wasm-bindgen` surface of a workspace link's sync state for the page (`specs/yccg-cloud`
//! criterion 51 f to j, `frontend/src/lib/unsentEdits.ts`, ux-notes 20.8). Pass-throughs to
//! `session::workspace_state`, `session::workspace_left` and `session::workspace_stuck`.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

#[wasm_bindgen]
impl WasmSession {
    /// The facts of the page's unsent rule as bits (`lib/unsentEdits.ts`): 1 a cloud document,
    /// 2 every edit acknowledged, 4 the link online, 8 the workspace settled (criterion 51 f to
    /// j, c1 fix round 10).
    #[must_use]
    pub fn workspace_unsent_facts(&self) -> u8 {
        self.session.workspace_unsent_facts()
    }

    /// How many documents have changes the room has not acknowledged (the list counting as one
    /// when no document waits): a browser stops the background link of a workspace it does not
    /// keep once this is 0 (`specs/yccg-cloud` c2, ux-notes 20.13 A2).
    #[must_use]
    pub fn workspace_waiting(&self) -> u32 {
        u32::try_from(self.session.workspace_waiting()).unwrap_or(u32::MAX)
    }

    /// The file paths of the documents that read "Not in sync" (ux-notes 20.8), as JSON
    /// `[["Folder", "Lid.curvyo"], ...]`.
    #[must_use]
    pub fn workspace_stuck_paths_json(&self) -> String {
        serde_json::to_string(&self.session.workspace_stuck_paths()).unwrap_or_default()
    }

    /// Download again on the stuck document at `path_json` (a file path as JSON): its stream is
    /// read again by its own `Fetch` ("Get again from the cloud"). `false` when the list names
    /// no document there.
    pub fn workspace_get_again(&mut self, path_json: &str) -> bool {
        let Ok(path) = serde_json::from_str::<Vec<String>>(path_json) else {
            return false;
        };
        self.session.workspace_get_again_at(&path)
    }

    /// The maker answered Discard for the open cloud document: its edits not sent yet are never
    /// sent (criterion 51 h).
    pub fn workspace_discard_unsent(&mut self) {
        self.session.workspace_discard_unsent();
    }

    /// Whether a Discard still keeps edits of the open cloud document back after its action ran
    /// (the action did not leave the document): the page opens the document again from its file
    /// (c1 fix round 11, N42).
    #[must_use]
    pub fn workspace_discard_pending(&self) -> bool {
        self.session.workspace_discard_pending()
    }
}
