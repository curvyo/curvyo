//! The commands that move the text of the colour block's palettes and colour history
//! (`specs/0022-color-management`, ADR 54aq decisions 7, 8, 10, ADR 1v1w decisions 6 and 8): the
//! palette store files `palettes/<id>.gpl` in the app data directory (the format 1 `<id>.json`
//! records beside them are only listed, for the migration, and never written), `palette-choice.json` and `colour-history.json`
//! in the config directory. They parse nothing and decide nothing; `curvyo-ui-core` does, inside
//! the frontend's `WasmSession`. An id that is not a record id is refused, so no command can
//! reach outside the folder.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use curvyo_ui_core::colour_history::{HISTORY_FILE, MAX_HISTORY_TEXT_BYTES};
use curvyo_ui_core::palette_record::{
    CHOICE_FILE, MAX_PALETTE_RECORDS, MAX_PALETTE_TEXT_BYTES, PALETTES_DIR, V1_MAX_TEXT_BYTES,
    is_palette_id,
};
use curvyo_ui_core::palette_store::{store_file_name, store_id};

/// The marker that says the format 1 records were migrated (ADR 1v1w decision 8).
const MARKER_FILE: &str = "store.json";
/// At most this many store files are listed (ADR 1v1w decision 6).
const MAX_STORE_FILES: usize = 200;

/// One listed record: its file name and text.
#[derive(Serialize)]
pub(crate) struct RecordText {
    name: String,
    text: String,
}

fn palettes_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join(PALETTES_DIR))
        .map_err(|error| format!("the data folder is not available ({error})"))
}

fn config_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join(name))
        .map_err(|error| format!("the config folder is not available ({error})"))
}

/// The path of the store file `id` in the folder `dir`; any id that is not a record id is refused.
fn record_path_in(dir: &Path, id: &str) -> Result<PathBuf, String> {
    if !is_palette_id(id) {
        return Err("not a palette id".to_owned());
    }
    Ok(dir.join(store_file_name(id)))
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    match curvyo_storage_io::read_optional(path).map_err(|e| e.to_string())? {
        Some(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| "the file is not valid UTF-8 text".to_string()),
        None => Ok(None),
    }
}

fn write_text(path: &Path, text: &str, limit: usize) -> Result<(), String> {
    if text.len() > limit {
        return Err("The file is too large to keep.".to_owned());
    }
    curvyo_storage_io::ensure_parent_dir(path).map_err(|e| e.to_string())?;
    curvyo_storage_io::write_atomic(path, text.as_bytes()).map_err(|e| e.to_string())
}

fn list_in(dir: &Path, legacy: bool) -> Result<Vec<RecordText>, String> {
    let texts = curvyo_storage_io::read_dir_texts(
        dir,
        |name| {
            if legacy {
                curvyo_laser_core::record_id(name).is_some()
            } else {
                store_id(name).is_some()
            }
        },
        if legacy {
            MAX_PALETTE_RECORDS
        } else {
            MAX_STORE_FILES
        },
        if legacy {
            V1_MAX_TEXT_BYTES
        } else {
            MAX_PALETTE_TEXT_BYTES
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(texts
        .into_iter()
        .map(|(name, text)| RecordText { name, text })
        .collect())
}

/// Every palette store file's name and text (`<uuid>.gpl` names only), in name order; none when
/// the folder does not exist yet.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn list_palettes(app: AppHandle) -> Result<Vec<RecordText>, String> {
    list_in(&palettes_dir(&app)?, false)
}

/// Every format 1 record file's name and text (`<uuid>.json` names only), for the migration.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn list_legacy_palettes(app: AppHandle) -> Result<Vec<RecordText>, String> {
    list_in(&palettes_dir(&app)?, true)
}

/// The text of the migration marker `palettes/store.json`; `None` before the first migration.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn read_palette_store_marker(app: AppHandle) -> Result<Option<String>, String> {
    read_text(&palettes_dir(&app)?.join(MARKER_FILE))
}

/// Writes the migration marker, after the store files.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn write_palette_store_marker(app: AppHandle) -> Result<(), String> {
    write_text(
        &palettes_dir(&app)?.join(MARKER_FILE),
        "{ \"format_version\": 2 }\n",
        1024,
    )
}

/// Replaces the palette store file `id` with `text`, atomically; the folder is made at the first
/// write.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn write_palette(app: AppHandle, id: String, text: String) -> Result<(), String> {
    let path = record_path_in(&palettes_dir(&app)?, &id)?;
    write_text(&path, &text, MAX_PALETTE_TEXT_BYTES)
}

/// Removes the palette store file `id`.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn remove_palette(app: AppHandle, id: String) -> Result<(), String> {
    let path = record_path_in(&palettes_dir(&app)?, &id)?;
    curvyo_storage_io::remove_file(&path).map_err(|e| e.to_string())
}

/// The text of `palette-choice.json`; `None` when there is none yet.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn read_palette_choice(app: AppHandle) -> Result<Option<String>, String> {
    read_text(&config_file(&app, CHOICE_FILE)?)
}

/// Replaces `palette-choice.json` with `text`, atomically.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn write_palette_choice(app: AppHandle, text: String) -> Result<(), String> {
    write_text(&config_file(&app, CHOICE_FILE)?, &text, 1024)
}

/// The text of `colour-history.json`; `None` when there is none yet.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn read_colour_history(app: AppHandle) -> Result<Option<String>, String> {
    read_text(&config_file(&app, HISTORY_FILE)?)
}

/// Replaces `colour-history.json` with `text`, atomically.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn write_colour_history(app: AppHandle, text: String) -> Result<(), String> {
    write_text(
        &config_file(&app, HISTORY_FILE)?,
        &text,
        MAX_HISTORY_TEXT_BYTES,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

    #[test]
    fn only_record_ids_have_a_path() {
        let dir = Path::new("palettes");
        assert_eq!(
            record_path_in(dir, ID).unwrap(),
            dir.join(format!("{ID}.gpl"))
        );
        for bad in [
            "",
            "basic",
            "../x",
            &format!("{ID}.conflict"),
            &format!("{ID}/../x"),
        ] {
            assert!(record_path_in(dir, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_written_record_is_listed_untouched_when_damaged_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = record_path_in(dir.path(), ID).unwrap();
        write_text(&path, "{ not a record", MAX_PALETTE_TEXT_BYTES).unwrap();
        // A format 1 record beside it is listed only for the migration.
        std::fs::write(dir.path().join(format!("{ID}.json")), "{}").unwrap();
        let listed = list_in(dir.path(), false).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, format!("{ID}.gpl"));
        assert_eq!(listed[0].text, "{ not a record");
        let legacy = list_in(dir.path(), true).unwrap();
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0].name, format!("{ID}.json"));
        // Listing never writes: the damaged record is byte for byte as it was.
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not a record");
        curvyo_storage_io::remove_file(&path).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn a_text_over_the_limit_is_refused_before_anything_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("colour-history.json");
        assert!(
            write_text(
                &path,
                &"x".repeat(MAX_HISTORY_TEXT_BYTES + 1),
                MAX_HISTORY_TEXT_BYTES
            )
            .is_err()
        );
        assert!(!path.exists());
        write_text(&path, "{}", MAX_HISTORY_TEXT_BYTES).unwrap();
        assert_eq!(read_text(&path).unwrap().as_deref(), Some("{}"));
        assert_eq!(read_text(&dir.path().join("none.json")).unwrap(), None);
    }
}
