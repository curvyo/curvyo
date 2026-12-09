//! The app's CMYK profile and its file dialog (`specs/0022-color-management` R10, criterion 87, ADR
//! p9z7 decision 5): the open dialog with a bounded read, the loaded bytes kept as
//! `cmyk-profile.icc` (and the file name as `cmyk-profile.name`) in the app's config folder, machine
//! local, never synced, never in a project. Bytes cross the IPC as bytes (ADR 0001 §5): a read
//! answers with a raw response, a write is a raw body with the name in the arguments header. They
//! parse nothing; `curvyo-ui-core` does, inside the frontend's `WasmSession`.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Deserialize;
use tauri::ipc::{Request, Response};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use curvyo_ui_core::MAX_CMYK_PROFILE_BYTES;

use crate::raw_ipc::call_args;

/// The profile's file in the config folder.
const PROFILE_FILE: &str = "cmyk-profile.icc";
/// The file name the profile was loaded from, beside it.
const NAME_FILE: &str = "cmyk-profile.name";

/// The file the maker picked last, until the page has read it.
#[derive(Default)]
pub(crate) struct PickedProfile(Mutex<Option<PathBuf>>);

fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|error| format!("the config folder is not available ({error})"))
}

/// The native Open dialog for Load CMYK profile…: the picked file's name, `None` when the maker
/// cancelled. The page then reads the bytes with [`read_picked_cmyk_profile`].
#[tauri::command]
pub(crate) async fn pick_cmyk_profile_file(
    app: AppHandle,
    picked: State<'_, PickedProfile>,
) -> Result<Option<String>, String> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Load CMYK profile")
        .add_filter("ICC profiles (*.icc, *.icm)", &["icc", "icm"])
        .add_filter("All files", &["*"]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(path) = dialog
        .blocking_pick_file()
        .and_then(|file| file.into_path().ok())
    else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    *picked
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path);
    Ok(Some(name))
}

/// At most `limit` + 1 bytes of the file picked last (the codec refuses a longer one).
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn read_picked_cmyk_profile(
    picked: State<'_, PickedProfile>,
    limit: usize,
) -> Result<Response, String> {
    let path = picked
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(|| "no file was picked".to_owned())?;
    let bytes = curvyo_storage_io::read_at_most(&path, limit).map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}

/// The file name of the stored profile; `None` when none is kept.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn read_cmyk_profile_name(app: AppHandle) -> Result<Option<String>, String> {
    let dir = dir(&app)?;
    if curvyo_storage_io::read_optional(&dir.join(PROFILE_FILE))
        .map_err(|e| e.to_string())?
        .is_none()
    {
        return Ok(None);
    }
    Ok(Some(
        curvyo_storage_io::read_optional(&dir.join(NAME_FILE))
            .map_err(|e| e.to_string())?
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default(),
    ))
}

/// The stored profile's bytes, at most 8 MiB + 1 of them.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn read_cmyk_profile_bytes(app: AppHandle) -> Result<Response, String> {
    let path = dir(&app)?.join(PROFILE_FILE);
    let bytes = curvyo_storage_io::read_at_most(&path, MAX_CMYK_PROFILE_BYTES)
        .map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}

#[derive(Deserialize)]
struct WriteArgs {
    name: String,
}

/// Keeps the raw body as the profile and `name` beside it, each file whole or not at all.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn write_cmyk_profile(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let (args, bytes): (WriteArgs, Vec<u8>) = call_args(&request)?;
    let dir = dir(&app)?;
    let path = dir.join(PROFILE_FILE);
    curvyo_storage_io::ensure_parent_dir(&path).map_err(|e| e.to_string())?;
    curvyo_storage_io::write_atomic(&path, &bytes).map_err(|e| e.to_string())?;
    curvyo_storage_io::write_atomic(&dir.join(NAME_FILE), args.name.as_bytes())
        .map_err(|e| e.to_string())
}

/// Forget profile: removes the kept copy; no copy is no error.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn forget_cmyk_profile(app: AppHandle) -> Result<(), String> {
    let dir = dir(&app)?;
    for file in [PROFILE_FILE, NAME_FILE] {
        match std::fs::remove_file(dir.join(file)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}
