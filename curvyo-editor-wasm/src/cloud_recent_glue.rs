//! A cloud section's Recent as plain functions on the page's strings (`specs/yccg-cloud` c3,
//! `ux-notes.md` 21.1, 21.2 and 21.8): which entries a section shows, named by a held list where
//! the page has one, and the opening the page hands back from the session. The `wasm-bindgen`
//! surface only passes through, so these are tested with the strings the page sends.

use std::collections::BTreeMap;

use curvyo_document_core::{RecentEntry, UnixMillis};
use curvyo_sync_core::Millis;
use curvyo_ui_core::cloud_recent_text::{self as texts, RecentRowState};

use crate::DeviceGroupGlue;
use crate::session::{HeldPaths, RecentOpening, hex, unhex};

/// The most entries one cloud section shows (ADR 17n3 decision 5; 50 are kept).
pub const RECENT_SHOWN: usize = 12;

/// The held lists the page passes: workspace to document to list path.
pub type HeldLists = BTreeMap<[u8; 16], BTreeMap<[u8; 16], Vec<String>>>;

/// One workspace of a section that a Recent entry may belong to: its id and the row's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionWorkspace {
    /// The workspace id.
    pub id: [u8; 16],
    /// The name its row shows.
    pub name: String,
}

/// An entry as a section shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownRecent {
    /// The entry.
    pub entry: RecentEntry,
    /// The workspace's row name.
    pub workspace_name: String,
    /// The document's name: the held list's, else the entry's.
    pub name: String,
    /// Its folders: the held list's, else the entry's.
    pub folders: Vec<String>,
}

/// The entries `section` shows (ux-notes 21.1, criteria 49, 63, 66): newest first, only those
/// whose workspace is a row of the section (its cloud, switched on, reachable), named by the held
/// list of `held` (workspace to document to path) where there is one, left out when a held list
/// lacks the document, at most [`RECENT_SHOWN`]. Left out is hidden, never deleted.
#[must_use]
pub fn shown(
    entries: &[RecentEntry],
    section: &[SectionWorkspace],
    held: &HeldLists,
) -> Vec<ShownRecent> {
    entries
        .iter()
        .filter_map(|entry| {
            let workspace = section.iter().find(|w| w.id == entry.workspace)?;
            let (name, folders) = match held.get(&entry.workspace) {
                Some(documents) => {
                    let path = documents.get(&entry.document)?;
                    let (name, folders) = path.split_last()?;
                    (name.clone(), folders.to_vec())
                }
                None => (entry.name.clone(), entry.folders.clone()),
            };
            Some(ShownRecent {
                entry: entry.clone(),
                workspace_name: workspace.name.clone(),
                name,
                folders,
            })
        })
        .take(RECENT_SHOWN)
        .collect()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Date.now() is whole ms.
fn millis(now: f64) -> Millis {
    Millis(now.max(0.0) as u64)
}

/// The section's workspaces as the page sends them, `[{"id": hex, "name": "Box job"}]`.
fn section_of(json: &str) -> Vec<SectionWorkspace> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    rows.iter()
        .filter_map(|row| {
            Some(SectionWorkspace {
                id: unhex(row.get("id")?.as_str()?)?,
                name: row.get("name")?.as_str()?.to_owned(),
            })
        })
        .collect()
}

fn path_of(value: &serde_json::Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|p| p.as_str().map(str::to_owned))
        .collect()
}

/// The held lists as the page sends them, `[{"workspace": hex, "documents": {hex: [path]}}]`.
fn held_of(json: &str) -> HeldLists {
    let lists: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    lists
        .iter()
        .filter_map(|list| {
            let workspace = unhex(list.get("workspace")?.as_str()?)?;
            let documents = list
                .get("documents")?
                .as_object()?
                .iter()
                .filter_map(|(id, path)| Some((unhex(id)?, path_of(path)?)))
                .collect();
            Some((workspace, documents))
        })
        .collect()
}

/// The rows of one section's Recent as JSON: `[{document, workspace, name, line, tooltip,
/// label, remove, path, file}]` (`path` the list path, `file` the tree's file path with
/// `.curvyo`); `now` in ms, `offset_minutes` east of UTC. Empty while the group keeps none.
#[must_use]
pub fn rows_json(
    group: &DeviceGroupGlue,
    section_json: &str,
    held_json: &str,
    now: f64,
    offset_minutes: i32,
) -> String {
    let shown = shown(
        &group.recent(),
        &section_of(section_json),
        &held_of(held_json),
    );
    let seconds = |ms: i64| u64::try_from(ms / 1_000).unwrap_or(0);
    #[allow(clippy::cast_possible_truncation)]
    let now_ms = now.max(0.0) as i64;
    let rows: Vec<serde_json::Value> = shown
        .iter()
        .map(|row| {
            let line = texts::recent_line(&row.workspace_name, &row.folders);
            let mut path = row.folders.clone();
            path.push(row.name.clone());
            let mut file = path.clone();
            if let Some(last) = file.last_mut() {
                last.push_str(".curvyo");
            }
            serde_json::json!({
                "document": hex(&row.entry.document),
                "workspace": hex(&row.entry.workspace),
                "name": row.name,
                "tooltip": texts::recent_tooltip(
                    &row.workspace_name,
                    &row.folders,
                    &row.name,
                    seconds(row.entry.at.get()),
                    seconds(now_ms),
                    offset_minutes,
                ),
                "label": texts::recent_row_name(&row.name, &line, RecentRowState::Normal),
                "remove": texts::remove_from_recent(&row.name),
                "line": line,
                "path": path,
                "file": file,
            })
        })
        .collect();
    serde_json::Value::Array(rows).to_string()
}

/// The session's opening as the page carries it, `{"workspace", "document", "path", "at"}`
/// (`at` the binding's time, Unix ms).
#[must_use]
pub fn opening_json(opening: &RecentOpening) -> String {
    serde_json::json!({
        "workspace": hex(&opening.workspace),
        "document": hex(&opening.document),
        "path": opening.path,
        "at": opening.at.0,
    })
    .to_string()
}

/// Records the opening `json` (from [`opening_json`]) at its `at`, else at `now` (criterion
/// 49 a); whether it wrote.
pub fn record_opening(group: &mut DeviceGroupGlue, json: &str, now: f64) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    let workspace = value
        .get("workspace")
        .and_then(|v| v.as_str())
        .and_then(unhex);
    let document = value
        .get("document")
        .and_then(|v| v.as_str())
        .and_then(unhex);
    let path = value.get("path").and_then(path_of);
    let (Some(workspace), Some(document), Some(path)) = (workspace, document, path) else {
        return false;
    };
    let Some((name, folders)) = path.split_last() else {
        return false;
    };
    let at = value
        .get("at")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(0);
    group.record_recent_opening(
        RecentEntry {
            document,
            workspace,
            at: UnixMillis::new(at),
            name: name.clone(),
            folders: folders.to_vec(),
        },
        millis(now),
    )
}

/// Remove of the entry of `document` (hex).
pub fn remove(group: &mut DeviceGroupGlue, document: &str, now: f64) -> bool {
    unhex(document).is_some_and(|d| group.remove_recent(d, millis(now)))
}

/// Clear list.
pub fn clear(group: &mut DeviceGroupGlue, now: f64) -> bool {
    group.clear_recent(millis(now))
}

/// "Keep a recent list".
pub fn set_keep(group: &mut DeviceGroupGlue, on: bool, now: f64) -> bool {
    group.set_keep_recent(on, millis(now))
}

/// The held list of the session as the page passes it on, `{"workspace", "documents"}`; empty
/// without one.
#[must_use]
pub fn held_paths_json(held: Option<HeldPaths>) -> String {
    let Some((workspace, documents)) = held else {
        return String::new();
    };
    let documents: serde_json::Map<String, serde_json::Value> = documents
        .into_iter()
        .map(|(id, path)| (hex(&id), serde_json::json!(path)))
        .collect();
    serde_json::json!({"workspace": hex(&workspace), "documents": documents}).to_string()
}

/// A fixed word of a cloud's Recent by key; empty for another key.
#[must_use]
pub fn text(key: &str) -> &'static str {
    match key {
        "heading" => texts::RECENT_HEADING,
        "clear" => texts::CLEAR_LIST,
        "clear-tooltip" => texts::CLEAR_TOOLTIP,
        "keep" => texts::KEEP_RECENT,
        "keep-tooltip" => texts::KEEP_RECENT_TOOLTIP,
        "workspaces-caption" => curvyo_ui_core::cloud_list_text::WORKSPACES_CAPTION,
        "cancel" => curvyo_ui_core::cloud_open_text::CANCEL,
        _ => "",
    }
}

/// A row's accessible name with its state: `normal`, `receiving`, `not-available-offline`,
/// `not-on-this-computer` (another word reads as normal).
#[must_use]
pub fn row_name(name: &str, line: &str, state: &str) -> String {
    let state = match state {
        "receiving" => RecentRowState::Receiving,
        "not-available-offline" => RecentRowState::NotAvailableOffline,
        "not-on-this-computer" => RecentRowState::NotOnThisComputer,
        _ => RecentRowState::Normal,
    };
    texts::recent_row_name(name, line, state)
}
