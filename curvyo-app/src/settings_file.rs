//! The two native dialogs of the Machine pane's Load and Save (`specs/3q0n` slice 1): pick a
//! settings text file and write one. They move text only; `curvyo-connector-core` reads and
//! writes the `$n=v` lines inside the frontend's session.

use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// The filter's name in the dialogs.
const FILTER_NAME: &str = "Controller settings";

/// A file the maker picked for Load.
#[derive(Clone, serde::Serialize)]
pub(crate) struct PickedSettings {
    /// The file's name, for the failure line.
    name: String,
    /// Its text; not looked at here.
    text: String,
}

/// The native picker for Load. `None` when the maker cancelled.
#[tauri::command]
pub(crate) async fn pick_settings_file(app: AppHandle) -> Result<Option<PickedSettings>, String> {
    let picked = app
        .dialog()
        .file()
        .add_filter(FILTER_NAME, &["txt", "gcode", "nc"])
        .blocking_pick_file();
    let Some(path) = picked.and_then(|file| file.into_path().ok()) else {
        return Ok(None);
    };
    let bytes = curvyo_storage_io::read_to_vec(&path).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let text =
        String::from_utf8(bytes).map_err(|_| "the file is not valid UTF-8 text".to_owned())?;
    Ok(Some(PickedSettings { name, text }))
}

/// The native Save dialog, then the write. `false` when the maker cancelled.
#[tauri::command]
pub(crate) async fn save_settings_file(
    app: AppHandle,
    text: String,
    suggested_name: String,
) -> Result<bool, String> {
    let picked = app
        .dialog()
        .file()
        .add_filter(FILTER_NAME, &["txt"])
        .set_file_name(suggested_name)
        .blocking_save_file();
    let Some(path) = picked.and_then(|file| file.into_path().ok()) else {
        return Ok(false);
    };
    curvyo_storage_io::write_atomic(&path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(true)
}
