//! The commands that move the text of the CNC tool records, `tools/<id>.json` in the app data
//! directory (`specs/0161-cnc-output` criterion 67, `adrs.md` CN23, Frage 433 A). They parse
//! nothing; `curvyo-cnc-core` does, inside the frontend's `WasmSession`. A name that is not a
//! record id or its conflict copy is refused, so no command can reach outside the folder.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

/// The records' folder in the data directory (`curvyo-cnc-core`'s `TOOLS_DIR`).
const TOOLS_DIR: &str = "tools";
/// The largest tool record text (`curvyo-cnc-core`'s `MAX_TOOL_BYTES`).
const MAX_TOOL_BYTES: usize = 64 * 1024;
/// The most records listed.
const MAX_TOOLS: usize = 10_000;

/// One listed record: its file name and text.
#[derive(Serialize)]
pub(crate) struct RecordText {
    name: String,
    text: String,
}

fn tools_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join(TOOLS_DIR))
        .map_err(|error| format!("the data folder is not available ({error})"))
}

/// The path of the record `id` (or its conflict copy `<uuid>.conflict`) in the folder `dir`;
/// refused for any other name.
fn record_path_in(dir: &Path, id: &str) -> Result<PathBuf, String> {
    let record = id
        .strip_suffix(curvyo_laser_core::CONFLICT_SUFFIX)
        .unwrap_or(id);
    if !curvyo_laser_core::is_record_id(record) {
        return Err("not a tool id".to_owned());
    }
    Ok(dir.join(curvyo_laser_core::record_file_name(id)))
}

/// Every record file's name and text (`<uuid>.json` names only), in name order; none when the
/// folder does not exist yet.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn list_tools(app: AppHandle) -> Result<Vec<RecordText>, String> {
    let texts = curvyo_storage_io::read_dir_texts(
        &tools_dir(&app)?,
        |name| curvyo_laser_core::record_id(name).is_some(),
        MAX_TOOLS,
        MAX_TOOL_BYTES,
    )
    .map_err(|e| e.to_string())?;
    Ok(texts
        .into_iter()
        .map(|(name, text)| RecordText { name, text })
        .collect())
}

/// Replaces the record `id` with `text`, atomically; the folder is made at the first write. A
/// text over the record limit is refused before anything is written.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn write_tool(app: AppHandle, id: String, text: String) -> Result<(), String> {
    if text.len() > MAX_TOOL_BYTES {
        return Err("The tool is too large to keep.".to_owned());
    }
    let path = record_path_in(&tools_dir(&app)?, &id)?;
    curvyo_storage_io::ensure_parent_dir(&path).map_err(|e| e.to_string())?;
    curvyo_storage_io::write_atomic(&path, text.as_bytes()).map_err(|e| e.to_string())
}

/// Removes the record `id`.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn remove_tool(app: AppHandle, id: String) -> Result<(), String> {
    let path = record_path_in(&tools_dir(&app)?, &id)?;
    curvyo_storage_io::remove_file(&path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

    #[test]
    fn only_record_ids_and_their_conflict_copies_have_a_path() {
        let dir = Path::new("tools");
        assert_eq!(
            record_path_in(dir, ID).unwrap(),
            dir.join(format!("{ID}.json"))
        );
        assert_eq!(
            record_path_in(dir, &format!("{ID}.conflict")).unwrap(),
            dir.join(format!("{ID}.conflict.json"))
        );
        for bad in ["", "../x", "builtin-flat-3-175", &format!("{ID}/../x")] {
            assert!(record_path_in(dir, bad).is_err(), "{bad}");
        }
    }
}
