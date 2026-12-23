//! The File tab's cloud sections as plain functions on the page's strings (`specs/yccg-cloud` c1,
//! `ux-notes.md` 18): the JSON and hex ids the page sends, the verdict words it reads and the
//! rows' texts. The `wasm-bindgen` surface (`wasm_cloud_list`) only passes through, so these are
//! tested with the exact strings the page produces.

use curvyo_document_core::{ByteCount, UnixMillis, WorkspaceSummary};
use curvyo_sync_core::Millis;
use curvyo_ui_core::cloud_list_text::{self as texts, NotMade, NotSaved, RowPlace};

use crate::DeviceGroupGlue;
use crate::session::{MakeVerdict, Session, unhex};

/// A summary as the page sends it, `{"modified": ms, "bytes": n, "documents": n}` with each value
/// `null` or absent when unknown; `None` for a text that is no summary.
#[must_use]
pub fn summary_of(json: &str) -> Option<WorkspaceSummary> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let number = |key: &str| value.get(key).and_then(serde_json::Value::as_i64);
    Some(WorkspaceSummary {
        modified: number("modified").map(UnixMillis::new),
        bytes: number("bytes")
            .and_then(|b| u64::try_from(b).ok())
            .map(ByteCount),
        documents: number("documents").and_then(|d| u32::try_from(d).ok()),
    })
}

/// A summary as the page reads it (the inverse of [`summary_of`]).
#[must_use]
pub fn summary_json(summary: &WorkspaceSummary) -> String {
    serde_json::json!({
        "modified": summary.modified.map(UnixMillis::get),
        "bytes": summary.bytes.map(|b| b.0),
        "documents": summary.documents,
    })
    .to_string()
}

#[allow(clippy::cast_possible_truncation)] // Date.now() is a whole number of milliseconds.
fn unix(now: f64) -> UnixMillis {
    UnixMillis::new(now.max(0.0) as i64)
}

fn millis(now: f64) -> Millis {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Millis(now.max(0.0) as u64)
}

/// Writes workspace `id` (hex) summary `json` into the group's devices list (answer A2).
pub fn write_summary(group: &mut DeviceGroupGlue, id: &str, json: &str, now: f64) -> bool {
    let (Some(id), Some(summary)) = (unhex::<16>(id), summary_of(json)) else {
        return false;
    };
    group.write_summary(id, &summary, millis(now))
}

/// The first summary of workspace `id` (hex), once per run and only where none exists (A1).
pub fn write_missing_summary(group: &mut DeviceGroupGlue, id: &str, json: &str, now: f64) -> bool {
    let (Some(id), Some(summary)) = (unhex::<16>(id), summary_of(json)) else {
        return false;
    };
    group.write_missing_summary(id, &summary, millis(now))
}

/// Why New workspace is greyed (18.4, A5): the words, empty when it may run.
#[must_use]
pub fn new_workspace_block(group: &DeviceGroupGlue, other_tab: bool, signed_in: bool) -> String {
    group
        .new_workspace_block(other_tab, signed_in)
        .unwrap_or_default()
        .to_owned()
}

/// Whether another key holder exists (A7): `yes`, `no` or `unknown`.
#[must_use]
pub fn other_key_holder(group: &DeviceGroupGlue) -> String {
    match group.other_key_holder() {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    }
    .to_owned()
}

/// A save of the open workspace document was written at `now` (ms): the registers with the
/// size that save packed and the save's thumbnail
/// ([`Session::workspace_record_saved_with_thumbnail`]).
pub fn record_save(session: &mut Session, now: f64, thumbnail: Option<&[u8]>) -> bool {
    session
        .workspace_record_saved_with_thumbnail(unix(now), thumbnail)
        .is_ok()
}

/// The summary after an own list commit, once (R5); empty when none is due.
pub fn take_summary_json(session: &mut Session) -> String {
    session
        .take_workspace_summary()
        .map(|summary| summary_json(&summary))
        .unwrap_or_default()
}

/// The summary a first write may take (A1, S6); empty while the replica is not caught up.
#[must_use]
pub fn first_summary_json(session: &Session) -> String {
    session
        .workspace_first_summary()
        .map(|summary| summary_json(&summary))
        .unwrap_or_default()
}

/// The workspace's summary from its list replica; empty without a shared workspace.
#[must_use]
pub fn session_summary_json(session: &Session) -> String {
    session
        .workspace_summary()
        .map(|summary| summary_json(&summary))
        .unwrap_or_default()
}

/// The verdict of a new workspace's making as a word: `waiting`, `stored`, `cloud-full`,
/// `login-required`, `account-disabled` or `refused`.
#[must_use]
pub fn make_verdict(session: &Session) -> String {
    match session.workspace_make_verdict() {
        MakeVerdict::Waiting => "waiting",
        MakeVerdict::Stored => "stored",
        MakeVerdict::Refused(NotMade::CloudFull) => "cloud-full",
        MakeVerdict::Refused(NotMade::LoginRequired) => "login-required",
        MakeVerdict::Refused(NotMade::AccountDisabled) => "account-disabled",
        MakeVerdict::Refused(_) => "refused",
    }
    .to_owned()
}

/// Retry of a new workspace's making at `now` (ms).
pub fn retry_make(session: &mut Session, now: f64) {
    session.workspace_retry_make(millis(now));
}

/// The cloud a workspace's own room lives on, from its marker's `share.json` (criterion 66,
/// ux-notes 18.1); empty for bytes that are no room record.
#[must_use]
pub fn marker_server(share_json: &[u8]) -> String {
    curvyo_document_core::WorkspaceRoomRecord::from_bytes(share_json)
        .map(|record| record.server)
        .unwrap_or_default()
}

/// A fixed word of the File tab's cloud sections by key; empty for another key.
#[must_use]
pub fn text(key: &str) -> &'static str {
    match key {
        "new-workspace" => texts::NEW_WORKSPACE,
        "new-name-field" => texts::NEW_NAME_FIELD,
        "create" => texts::CREATE,
        "making" => texts::MAKING,
        // Cancel after "not made" deletes the room it made (c1 UX pass 3, N4b).
        "deleting" => curvyo_ui_core::cloud_storage_text::DELETING,
        "workspace-exists" => texts::WORKSPACE_EXISTS,
        "frozen-reason" => texts::FROZEN_REASON,
        "keys-reason" => texts::KEYS_REASON,
        "not-now" => texts::NOT_NOW,
        "on-this-device-only" => texts::ON_THIS_DEVICE_ONLY,
        "not-on-this-computer" => texts::NOT_ON_THIS_COMPUTER,
        "save-to-cloud" => texts::SAVE_TO_CLOUD,
        "document-name-field" => texts::DOCUMENT_NAME_FIELD,
        "workspace-pick" => texts::WORKSPACE_PICK,
        "save" => texts::SAVE,
        "saving" => texts::SAVING,
        "no-workspace-yet" => texts::NO_WORKSPACE_YET,
        "download-copy" => texts::DOWNLOAD_COPY,
        "download-label" => texts::DOWNLOAD_LABEL,
        "untitled" => texts::UNTITLED,
        "offline" => texts::OFFLINE_WORD,
        _ => "",
    }
}

/// "Box job was not made: ..." for `reason`: `no-answer`, `cloud-full`, `login-required`,
/// `account-disabled`, `storage-full`; any other word is the server's refusal.
#[must_use]
pub fn not_made(name: &str, reason: &str) -> String {
    texts::not_made(
        name,
        match reason {
            "no-answer" => NotMade::NoAnswer,
            "cloud-full" => NotMade::CloudFull,
            "login-required" => NotMade::LoginRequired,
            "account-disabled" => NotMade::AccountDisabled,
            "storage-full" => NotMade::StorageFull,
            _ => NotMade::Refused,
        },
    )
}

/// "Not saved to Box job: ..." for the browser's full storage (`reason` empty), a switch that
/// runs (`switching`), a workspace held nowhere here (`unavailable`) or the system's reason.
#[must_use]
pub fn not_saved(workspace: &str, reason: &str) -> String {
    texts::not_saved_to(
        workspace,
        match reason {
            "" => NotSaved::StorageFull,
            "switching" => NotSaved::Switching,
            "unavailable" => NotSaved::Unavailable,
            _ => NotSaved::System(reason),
        },
    )
}

/// One workspace row's texts as JSON `{count, line, tooltip, name}`: `summary_json` as the view
/// gives it, `place` `cloud`, `device-only` or a state sentence ("Receiving 7 of 20"), `here`
/// what a browser holds of it (`on-device`, `kept`, else nothing; ux-notes 20.12).
#[must_use]
pub fn row(
    name: &str,
    summary_json: &str,
    (place, here): (&str, &str),
    shared_with: u32,
    now: f64,
    offset_minutes: i32,
) -> String {
    let here = match here {
        "on-device" => texts::RowHere::OnDevice,
        "kept" => texts::RowHere::Kept,
        _ => texts::RowHere::Nothing,
    };
    let summary = summary_of(summary_json).unwrap_or_default();
    let place = match place {
        "cloud" => RowPlace::InTheCloud {
            shared_with: shared_with as usize,
        },
        "device-only" => RowPlace::OnThisDeviceOnly,
        state => RowPlace::State(state),
    };
    let now = unix(now);
    serde_json::json!({
        "count": summary.documents.map(texts::documents_count).unwrap_or_default(),
        // A state replaces line 2 (18.3).
        "line": match place {
            RowPlace::State(state) => state.to_owned(),
            RowPlace::OnThisDeviceOnly => texts::ON_THIS_DEVICE_ONLY.to_owned(),
            RowPlace::InTheCloud { .. } => texts::row_line(&summary, now, offset_minutes),
        },
        "tooltip": texts::row_tooltip_here(&summary, now, offset_minutes, place, here),
        "name": texts::row_name_here(name, &summary, now, offset_minutes, place, here),
    })
    .to_string()
}

/// The refusal of a name typed for a new workspace or a new document, empty when the name is
/// fine: the names a desktop folder cannot take (`0095`'s `NameRefusal` texts), because the
/// workspace becomes a folder on every desktop of the group.
#[must_use]
pub fn name_refusal(name: &str) -> String {
    curvyo_document_core::check_entry_name(name)
        .err()
        .map(|refusal| refusal.to_string())
        .unwrap_or_default()
}

/// The first free name for a new workspace or document: `wanted`, then "`wanted` 2", ...
/// (`taken_json` is a JSON array of the names in use, compared case aside).
#[must_use]
pub fn free_name(wanted: &str, taken_json: &str) -> String {
    let taken: Vec<String> = serde_json::from_str(taken_json).unwrap_or_default();
    curvyo_document_core::free_entry_name(wanted, taken.iter().map(String::as_str))
}

/// Whether `name` is one of `taken_json`'s (a JSON array), under the list's naming rule.
#[must_use]
pub fn name_taken(name: &str, taken_json: &str) -> bool {
    let taken: Vec<String> = serde_json::from_str(taken_json).unwrap_or_default();
    taken
        .iter()
        .any(|other| curvyo_document_core::same_entry_name(other, name))
}

/// The registers of the workspace document `document` (hex) that Save to cloud stored as `file`:
/// its size, its own page count (architect review R6) and `now` (ms). `false` for a file that
/// does not open or a document the list does not name.
pub fn record_document(session: &mut Session, document: &str, file: &[u8], now: f64) -> bool {
    let Some(document) = unhex::<16>(document) else {
        return false;
    };
    let Ok(opened) = curvyo_document_core::unpack(0, file) else {
        return false;
    };
    let pages = u32::try_from(opened.pages().len()).unwrap_or(u32::MAX);
    session
        .workspace_record_document(document, ByteCount(file.len() as u64), pages, unix(now))
        .is_ok()
}
