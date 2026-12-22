//! The `wasm-bindgen` surface of a shared workspace's live tree (`specs/0095-workspace` criteria
//! 35 to 41): list edits, the disk plan, a new document's first records, the Deleted list,
//! Download again and the words of the tree. Pass-throughs to `session::workspace_tree` and
//! `workspace_tree_glue`.

use curvyo_ui_core::workspace_tree_text as texts;
use wasm_bindgen::prelude::*;

use crate::session::unhex;
use crate::wasm_api::WasmSession;
use crate::workspace_tree_glue::{deleted_json, disk_answer_json, disk_scan, list_edit, stamps};

fn seconds(now_ms: f64) -> i64 {
    // Date.now() is a whole number of milliseconds well inside i64.
    #[allow(clippy::cast_possible_truncation)]
    let seconds = (now_ms / 1000.0).floor() as i64;
    seconds
}

#[wasm_bindgen]
impl WasmSession {
    /// Records the maker's change (JSON, see `workspace_tree_glue::list_edit`) in the shared
    /// list at `now` (ms), new entries stamped with `seed` (16 random bytes): empty when done,
    /// else why not.
    pub fn workspace_list_edit(&mut self, edit: &str, now: f64, seed: &[u8]) -> String {
        let (Some(edit), Ok(seed)) = (list_edit(edit, seconds(now)), seed.try_into()) else {
            return "unreadable".to_owned();
        };
        let mut stamp = stamps(seed, seconds(now));
        match self.session.workspace_list_edit(edit, stamp()) {
            Ok(()) => String::new(),
            Err(error) => error.to_string(),
        }
    }

    /// The plan that brings the folder (the host's scan as JSON) to the list (JSON, see
    /// `workspace_tree_glue::disk_answer_json`); empty without a shared workspace.
    pub fn workspace_disk_plan(&mut self, scan: &str, now: f64, seed: &[u8]) -> String {
        let Some(workspace) = self.session.workspace_id() else {
            return String::new();
        };
        let (Some(scan), Ok(seed)) = (disk_scan(scan, workspace), seed.try_into()) else {
            return String::new();
        };
        self.session
            .workspace_disk_plan(&scan, stamps(seed, seconds(now)))
            .map(|answer| disk_answer_json(&answer))
            .unwrap_or_default()
    }

    /// A document joins the shared workspace as `document` (hex): its file bytes with
    /// `share.json` v2; its whole state goes out as the first records of its stream.
    ///
    /// # Errors
    /// When there is no shared workspace or the bytes do not open.
    pub fn workspace_adopt_document(
        &mut self,
        document: &str,
        bytes: &[u8],
    ) -> Result<Vec<u8>, JsError> {
        let id = unhex::<16>(document).ok_or_else(|| JsError::new("bad document id"))?;
        self.session
            .workspace_adopt_document(id, bytes)
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// The file of `bytes` as workspace document `document` (hex), packed, with nothing sent:
    /// Save to cloud stores it before the list edit and the adoption go out.
    ///
    /// # Errors
    /// The refusal's sentence: no shared workspace, bytes that do not open, or a document with
    /// editable curves or width profiles.
    pub fn workspace_mark_document(
        &self,
        document: &str,
        bytes: &[u8],
    ) -> Result<Vec<u8>, JsError> {
        let id = unhex::<16>(document).ok_or_else(|| JsError::new("bad document id"))?;
        self.session
            .workspace_mark_document(id, bytes)
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// Sends what the room has not acknowledged of workspace document `document` (hex), whose
    /// file is `file`: its changes and the pictures not in the room (criterion 14; a refused or
    /// cut-off push after a reload). The file is not rewritten.
    ///
    /// # Errors
    /// When there is no shared workspace, the file does not open or the push is refused.
    pub fn workspace_send_unsent(&mut self, document: &str, file: &[u8]) -> Result<(), JsError> {
        let id = unhex::<16>(document).ok_or_else(|| JsError::new("bad document id"))?;
        self.session
            .workspace_send_unsent(id, file)
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// The documents (hex, JSON array) whose file lacks the room's acknowledgement.
    #[must_use]
    pub fn workspace_stored_documents(&self) -> String {
        let documents: Vec<String> = self
            .session
            .workspace_stored_documents()
            .iter()
            .map(|id| crate::session::hex(id))
            .collect();
        serde_json::to_string(&documents).unwrap_or_default()
    }

    /// The file `file` of document `document` (hex) with the room's acknowledgement written in;
    /// `undefined` when it says so already.
    ///
    /// # Errors
    /// When the file does not open.
    pub fn workspace_mark_stored(
        &mut self,
        document: &str,
        file: &[u8],
    ) -> Result<Option<Vec<u8>>, JsError> {
        let id = unhex::<16>(document).ok_or_else(|| JsError::new("bad document id"))?;
        self.session
            .workspace_mark_stored(id, file)
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// The file of document `document` (hex) was written with its mark.
    pub fn workspace_stored_written(&mut self, document: &str) {
        if let Some(id) = unhex::<16>(document) {
            self.session.workspace_stored_written(id);
        }
    }

    /// The open workspace document's file read again after a link was handed to this session:
    /// what the previous holder's writer wrote into it after the document was read goes in as
    /// received records (c1 fix round 8, N22). `true` when the document changed.
    pub fn workspace_merge_open_file(&mut self, file: &[u8]) -> bool {
        self.session.workspace_merge_open_file(file)
    }

    /// Whether the open document is one of a workspace, linked here or not.
    #[must_use]
    pub fn is_workspace_document(&self) -> bool {
        self.session.is_workspace_document()
    }

    /// The file a save of the open document is about to replace: what a workspace's writer wrote
    /// into it goes into the document first (c1 fix round 12, N47). `false`: it holds changes
    /// that cannot go in, so the save must not replace it.
    pub fn workspace_join_file(&mut self, file: &[u8]) -> bool {
        self.session.workspace_join_file(file)
    }

    /// The documents to sweep now (JSON `[{document, path}]`): the page reads each file, sends it
    /// with `workspace_send_unsent` and reports `workspace_swept`.
    pub fn workspace_sweep_due(&mut self) -> String {
        let due: Vec<serde_json::Value> = self
            .session
            .workspace_sweep_due()
            .into_iter()
            .map(|(id, path)| serde_json::json!({"document": crate::session::hex(&id), "path": path}))
            .collect();
        serde_json::Value::Array(due).to_string()
    }

    /// The page swept `document` (hex).
    pub fn workspace_swept(&mut self, document: &str) {
        if let Some(id) = unhex::<16>(document) {
            self.session.workspace_swept(id);
        }
    }

    /// The link leaves this session for another holder; its socket closes here (`now` in ms).
    pub fn detach_workspace_link(&mut self, now: f64) {
        self.session
            .detach_workspace_link(crate::wasm_sync::millis(now));
    }

    /// The Deleted list's rows (JSON), times local `offset_minutes` east of UTC.
    #[must_use]
    pub fn workspace_deleted_json(&self, now: f64, offset_minutes: i32) -> String {
        let me = self.session.workspace_label().unwrap_or_default();
        #[allow(clippy::cast_sign_loss)]
        let now = seconds(now).max(0) as u64;
        deleted_json(&self.session.workspace_deleted(), me, now, offset_minutes)
    }

    /// The shared workspace's id as hex, empty without one.
    #[must_use]
    pub fn workspace_id_hex(&self) -> String {
        self.session
            .workspace_id()
            .map(|id| crate::session::hex(&id))
            .unwrap_or_default()
    }

    /// Download again: the room is read anew from its snapshot (criterion 41).
    pub fn workspace_download_again(&mut self) {
        self.session.workspace_download_again();
    }
}

/// The project block's status for an open document another member deleted (criterion 40).
#[wasm_bindgen]
#[must_use]
pub fn workspace_deleted_while_open_text(by: &str) -> String {
    texts::deleted_while_open_text(by)
}

/// "Restored Lid." (`ux-notes.md` section 5).
#[wasm_bindgen]
#[must_use]
pub fn workspace_restored_text(name: &str) -> String {
    texts::restored_text(name)
}

/// "Added Lid to the workspace." (criterion 41).
#[wasm_bindgen]
#[must_use]
pub fn workspace_added_text(name: &str) -> String {
    texts::added_text(name)
}

/// The fixed words of the live tree: `{notInWorkspace, missing, receiving, noDeleted}`.
#[wasm_bindgen]
#[must_use]
pub fn workspace_tree_words_json() -> String {
    serde_json::json!({
        "notInWorkspace": texts::NOT_IN_WORKSPACE_TEXT,
        "missing": texts::MISSING_TEXT,
        "receiving": texts::RECEIVING_TEXT,
        "noDeleted": texts::NO_DELETED_TEXT,
    })
    .to_string()
}
