//! The commands that move the text of the generator preset records, `generator-presets/<id>.json`
//! in the app data directory (ADR 0105 decisions 1 and 9, `specs/0151-generator-ui-polish`
//! criterion 24). They parse nothing; `curvyo-ui-core` does, inside the frontend's `WasmSession`.
//! An id that is not a record id is refused, so no command can reach outside the folder.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use curvyo_ui_core::preset_record::{
    MAX_PRESET_TEXT_BYTES, MAX_PRESETS, PRESETS_DIR, is_preset_id,
};

/// One listed record: its file name and text.
#[derive(Serialize)]
pub(crate) struct RecordText {
    name: String,
    text: String,
}

fn presets_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join(PRESETS_DIR))
        .map_err(|error| format!("the data folder is not available ({error})"))
}

/// The path of the record `id` in the folder `dir`; any id that is not a record id is refused.
fn record_path_in(dir: &Path, id: &str) -> Result<PathBuf, String> {
    if !is_preset_id(id) {
        return Err("not a generator preset id".to_owned());
    }
    Ok(dir.join(curvyo_laser_core::record_file_name(id)))
}

/// Every record file's name and text (`<uuid>.json` names only), in name order; none when the
/// folder does not exist yet.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn list_generator_presets(app: AppHandle) -> Result<Vec<RecordText>, String> {
    let texts = curvyo_storage_io::read_dir_texts(
        &presets_dir(&app)?,
        |name| curvyo_laser_core::record_id(name).is_some(),
        MAX_PRESETS,
        MAX_PRESET_TEXT_BYTES,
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
pub(crate) fn write_generator_preset(
    app: AppHandle,
    id: String,
    text: String,
) -> Result<(), String> {
    if text.len() > MAX_PRESET_TEXT_BYTES {
        return Err("The preset is too large to keep.".to_owned());
    }
    let path = record_path_in(&presets_dir(&app)?, &id)?;
    curvyo_storage_io::ensure_parent_dir(&path).map_err(|e| e.to_string())?;
    curvyo_storage_io::write_atomic(&path, text.as_bytes()).map_err(|e| e.to_string())
}

/// Removes the record `id`.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn remove_generator_preset(app: AppHandle, id: String) -> Result<(), String> {
    let path = record_path_in(&presets_dir(&app)?, &id)?;
    curvyo_storage_io::remove_file(&path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

    #[test]
    fn only_record_ids_have_a_path() {
        let dir = Path::new("generator-presets");
        assert_eq!(
            record_path_in(dir, ID).unwrap(),
            dir.join(format!("{ID}.json"))
        );
        for bad in ["", "../x", &format!("{ID}.conflict"), &format!("{ID}/../x")] {
            assert!(record_path_in(dir, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_written_record_is_listed_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = record_path_in(dir.path(), ID).unwrap();
        curvyo_storage_io::write_atomic(&path, b"{}").unwrap();
        let listed = curvyo_storage_io::read_dir_texts(
            dir.path(),
            |name| curvyo_laser_core::record_id(name).is_some(),
            MAX_PRESETS,
            MAX_PRESET_TEXT_BYTES,
        )
        .unwrap();
        assert_eq!(listed, vec![(format!("{ID}.json"), "{}".to_owned())]);
        curvyo_storage_io::remove_file(&path).unwrap();
        assert!(!path.exists());
    }
}
