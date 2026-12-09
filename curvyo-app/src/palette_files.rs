//! The `.gpl` file dialogs of the colour block (`specs/0022-color-management` criteria 24, 25, 34,
//! 37, ADR 54aq decision 16): the open dialog with a bounded read, the save dialog with an atomic
//! write. They parse nothing; `curvyo-ui-core` does, inside the frontend's `WasmSession`.

use std::io::ErrorKind;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use curvyo_storage_io::FsError;
use curvyo_ui_core::palette_gpl::MAX_GPL_BYTES;

const FILTER_NAME: &str = "GIMP palettes (*.gpl)";

/// A chosen file: its name and at most 256 KiB + 1 of its bytes (the codec refuses a longer one).
#[derive(Serialize)]
pub(crate) struct PickedPalette {
    name: String,
    bytes: Vec<u8>,
}

/// The system's reason of a failed read or write, in lower case, for the panel's sentence
/// ("Not read: permission denied.", "Not saved: the disk is full.").
fn reason_of(error: &FsError) -> String {
    let (FsError::Read { source, .. } | FsError::Write { source, .. }) = error;
    match source.kind() {
        ErrorKind::StorageFull => "the disk is full".to_owned(),
        ErrorKind::PermissionDenied if matches!(error, FsError::Write { .. }) => {
            "no permission to write to this folder".to_owned()
        }
        _ => {
            let text = source.to_string().to_lowercase();
            // The system's code in brackets adds nothing for the maker.
            text.split(" (os error").next().unwrap_or(&text).to_owned()
        }
    }
}

/// The native Open dialog for Import palette. `None` when the maker cancelled. Runs off the main
/// thread, which a blocking dialog needs.
#[tauri::command]
pub(crate) async fn pick_palette_file(app: AppHandle) -> Result<Option<PickedPalette>, String> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Import palette")
        .add_filter(FILTER_NAME, &["gpl"])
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
    let bytes = curvyo_storage_io::read_at_most(&path, MAX_GPL_BYTES).map_err(|e| reason_of(&e))?;
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    Ok(Some(PickedPalette { name, bytes }))
}

/// The native Save dialog for Export palette, then the write (whole or nothing). `false` when the
/// maker cancelled.
#[tauri::command]
pub(crate) async fn export_palette_file(
    app: AppHandle,
    suggested_name: String,
    text: String,
) -> Result<bool, String> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Export palette")
        .add_filter(FILTER_NAME, &["gpl"])
        .add_filter("All files", &["*"])
        .set_file_name(&suggested_name);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(path) = dialog
        .blocking_save_file()
        .and_then(|file| file.into_path().ok())
    else {
        return Ok(false);
    };
    curvyo_storage_io::write_atomic(&path, text.as_bytes()).map_err(|e| reason_of(&e))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_error(kind: ErrorKind) -> FsError {
        FsError::Read {
            path: "x".to_owned(),
            source: std::io::Error::from(kind),
        }
    }

    #[test]
    fn the_reason_is_the_systems_in_lower_case() {
        assert_eq!(
            reason_of(&read_error(ErrorKind::PermissionDenied)),
            "permission denied"
        );
        let full = FsError::Write {
            path: "x".to_owned(),
            source: std::io::Error::from(ErrorKind::StorageFull),
        };
        assert_eq!(reason_of(&full), "the disk is full");
        let denied = FsError::Write {
            path: "x".to_owned(),
            source: std::io::Error::from(ErrorKind::PermissionDenied),
        };
        assert_eq!(reason_of(&denied), "no permission to write to this folder");
    }

    #[test]
    fn a_failed_write_leaves_no_half_file() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("no_such_folder").join("p.gpl");
        assert!(curvyo_storage_io::write_atomic(&missing, b"x").is_err());
        assert!(!missing.exists());
        let ok = dir.path().join("p.gpl");
        curvyo_storage_io::write_atomic(&ok, b"GIMP Palette\n").unwrap();
        assert_eq!(std::fs::read(&ok).unwrap(), b"GIMP Palette\n");
    }
}
