//! The `wasm-bindgen` surface of a workspace link's sync state for the page's unsent rule
//! (`specs/yccg-cloud` criterion 51 f to j, `frontend/src/lib/unsentEdits.ts`). Pass-throughs to
//! `session::workspace_state` and `session::workspace_left`.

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
