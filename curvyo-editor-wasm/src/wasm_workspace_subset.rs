//! The `wasm-bindgen` surface of a workspace link in subset mode (plan C2.2 stage 3, for the
//! browser's stage 3b): start from the stored cursors, open one document, its progress, cancel,
//! Keep, the stored state per stream and whether the room is known to be tagged. Pass-throughs to
//! `session::workspace_subset` and `session::workspace_known_tagged`.
//!
//! Ids are 32 lowercase hex characters; cursors are JSON numbers (relay sequences stay far
//! below 2^53).

use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::session::{HeldStreams, hex, unhex};
use crate::wasm_api::WasmSession;

/// Reads `{"untagged": n, "streams": [["<hex>", n], ...], "here": ["<hex>", ...]}` (`here`
/// optional); `None` for any other shape.
fn held(json: &str) -> Option<HeldStreams> {
    let value: Value = serde_json::from_str(json).ok()?;
    let untagged = value.get("untagged")?.as_u64()?;
    let streams = value
        .get("streams")?
        .as_array()?
        .iter()
        .map(|pair| {
            let pair = pair.as_array()?;
            Some((
                unhex::<16>(pair.first()?.as_str()?)?,
                pair.get(1)?.as_u64()?,
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    let here = match value.get("here") {
        None => Vec::new(),
        Some(list) => list
            .as_array()?
            .iter()
            .map(|id| unhex::<16>(id.as_str()?))
            .collect::<Option<Vec<_>>>()?,
    };
    Some(HeldStreams {
        untagged,
        streams,
        here,
    })
}

#[wasm_bindgen]
impl WasmSession {
    /// Makes the workspace link a subset session (a browser workspace that is not kept), from
    /// the host's stored cursors `held`: `{"untagged": n, "streams": [["<hex>", n], ...]}`, as
    /// [`WasmSession::workspace_stored_streams`] gave them (`{"untagged": 0, "streams": []}`
    /// when nothing is stored). `false` without a workspace link or for another shape.
    pub fn workspace_use_subset(&mut self, held_json: &str) -> bool {
        held(held_json).is_some_and(|held| self.session.workspace_use_subset(&held))
    }

    /// Keep on this device on (`keep`: the whole room; documents neither held nor in `here` are
    /// fetched first) or off (subset mode from `held_json`, the shape of
    /// [`WasmSession::workspace_use_subset`] with `here`, the documents whose file is on this
    /// device). `false` without a workspace link or for another shape.
    pub fn workspace_keep(&mut self, keep: bool, held_json: &str) -> bool {
        held(held_json).is_some_and(|held| self.session.workspace_keep(keep, &held))
    }

    /// Opens `document` (hex) from its stored cursor `since` (0 when not stored): `""` when its
    /// `Fetch` went out, `"offline"` when not online (nothing is queued), `"ended"` without a
    /// workspace link, `"invalid"` for an id that is not 32 hex characters.
    pub fn workspace_fetch_document(&mut self, document: &str, since: f64) -> String {
        let Some(id) = unhex::<16>(document) else {
            return "invalid".to_owned();
        };
        // A stored cursor is a whole number well inside u64.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let since = since.max(0.0) as u64;
        match self.session.workspace_fetch_document(id, since) {
            Ok(()) => String::new(),
            Err(curvyo_sync_core::SessionError::Offline) => "offline".to_owned(),
            Err(_) => "ended".to_owned(),
        }
    }

    /// Cancels the opening of `document` (hex): the link reconnects without it.
    pub fn workspace_cancel_document(&mut self, document: &str) {
        if let Some(id) = unhex::<16>(document) {
            self.session.workspace_cancel_document(id);
        }
    }

    /// The opening of `document` (hex) as JSON: `{"done": bool, "shown": n, "total": n}`, with
    /// `shown` and `total` `null` when no numbers are shown ("Receiving..." without numbers:
    /// a room not converted, or no `bytes` register); `""` for a document not being fetched.
    #[must_use]
    pub fn workspace_fetch_progress(&self, document: &str) -> String {
        let Some(shown) =
            unhex::<16>(document).and_then(|id| self.session.workspace_fetch_progress(id))
        else {
            return String::new();
        };
        let (received, total) = shown.numbers.unzip();
        json!({"done": shown.done, "shown": received, "total": total}).to_string()
    }

    /// The cursors the host stores now beside each stream's bytes, as JSON
    /// `{"untagged": n | null, "streams": [["<hex>", n], ...]}`: only streams whose catch-up
    /// ended, each below its oldest record not yet written; `untagged` `null` before the
    /// untagged part's catch-up ended. `""` without a subset link (all mode or no link).
    #[must_use]
    pub fn workspace_stored_streams(&self) -> String {
        let Some((untagged, streams)) = self.session.workspace_stored_streams() else {
            return String::new();
        };
        let streams: Vec<Value> = streams
            .iter()
            .map(|(stream, cursor)| json!([hex(stream), cursor]))
            .collect();
        json!({"untagged": untagged, "streams": streams}).to_string()
    }

    /// The host stored that the workspace's room is tagged (its `<id>|tagged` key, the desktop's
    /// marker file `room-tagged`): pushes go tagged from the first one. `false` without a
    /// workspace link.
    pub fn workspace_assume_tagged(&mut self) -> bool {
        self.session.workspace_assume_tagged()
    }

    /// Whether the workspace link knows its room is tagged, for the host to store.
    #[must_use]
    pub fn workspace_room_tagged(&self) -> bool {
        self.session.workspace_room_tagged()
    }
}
