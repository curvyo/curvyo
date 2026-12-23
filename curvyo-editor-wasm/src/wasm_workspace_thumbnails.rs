//! The `wasm-bindgen` surface of a cloud workspace's thumbnails (`specs/yccg-cloud` plan C2.3,
//! criteria 46 and 48): the pictures the browser holds, asking for the missing ones, taking the
//! arrived ones for its store, which picture each document row shows, and whether a PNG may be
//! sent as a blob. Pass-throughs to `session::workspace_thumbnails`.
//!
//! Ids and hashes are 32 lowercase hex characters.

use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::session::{hex, unhex};
use crate::wasm_api::WasmSession;

/// Whether `png` may be a thumbnail blob as it is: the PNG signature and at most 16,384 bytes
/// (ADR 17n3 note 2026-12-22 decision 3); else the page draws it at 80 x 56 and asks again.
#[wasm_bindgen]
#[must_use]
pub fn thumbnail_fits_blob(png: &[u8]) -> bool {
    curvyo_sync_core::is_thumbnail_png(png)
}

/// Reads `[["<document>", "<hash>"], ...]`; pairs of another shape are skipped.
fn held(json: &str) -> Vec<([u8; 16], [u8; 16])> {
    let Ok(Value::Array(pairs)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    pairs
        .iter()
        .filter_map(|pair| {
            let pair = pair.as_array()?;
            Some((
                unhex::<16>(pair.first()?.as_str()?)?,
                unhex::<16>(pair.get(1)?.as_str()?)?,
            ))
        })
        .collect()
}

#[wasm_bindgen]
impl WasmSession {
    /// The pictures the browser holds for the open link's workspace, JSON
    /// `[["<document>", "<hash>"], ...]`, at the link's start.
    pub fn workspace_hold_thumbnails(&mut self, json: &str) {
        self.session.workspace_hold_thumbnails(&held(json));
    }

    /// Asks for every thumbnail the workspace's list names that the browser does not hold under
    /// that hash, once the list changed since the last look; how many were asked.
    pub fn workspace_ask_thumbnails(&mut self) -> u32 {
        u32::try_from(self.session.workspace_ask_thumbnails()).unwrap_or(u32::MAX)
    }

    /// One arrived picture for the store, `document [16] ‖ hash [16] ‖ png`; `undefined` when
    /// none waits.
    pub fn workspace_take_thumbnail(&mut self) -> Option<Vec<u8>> {
        self.session.workspace_take_thumbnail()
    }

    /// The document rows with a held picture to show, JSON `[{path, document, hash}]`.
    #[must_use]
    pub fn workspace_thumbnails_json(&self) -> String {
        let rows: Vec<Value> = self
            .session
            .workspace_shown_thumbnails()
            .into_iter()
            .map(|(path, document, hash)| {
                json!({ "path": path, "document": hex(&document), "hash": hex(&hash) })
            })
            .collect();
        Value::Array(rows).to_string()
    }
}
