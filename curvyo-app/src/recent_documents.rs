//! The commands of the recent documents list (`specs/39n4-recent-documents`): record a document
//! that was opened or saved, list, remove, clear and reopen one. The list lives in
//! `recent-documents.toml` in the app data directory and is never sent anywhere.

use std::path::{Path, PathBuf};

use curvyo_storage_io::{RecentDocuments, RecentDocumentsError};
use serde::Serialize;
use tauri::{AppHandle, Manager};

/// One row of the list as the page receives it.
#[derive(Debug, Serialize)]
pub(crate) struct RecentDocumentPayload {
    name: String,
    folder: String,
    path: String,
    found: bool,
}

fn recent_documents_file(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join(curvyo_storage_io::RECENT_DOCUMENTS_FILE))
}

/// The list in `file`: empty when there is none or it is damaged (the next write replaces it),
/// `None` when a newer build wrote it (never written over).
fn read(file: &Path) -> Option<RecentDocuments> {
    let Ok(Some(bytes)) = curvyo_storage_io::read_optional(file) else {
        return Some(RecentDocuments::default());
    };
    match RecentDocuments::parse(&String::from_utf8_lossy(&bytes)) {
        Ok(list) => Some(list),
        Err(RecentDocumentsError::Damaged) => Some(RecentDocuments::default()),
        Err(RecentDocumentsError::Newer) => None,
    }
}

/// Changes the list in `file` with `change` and writes it back, unless a newer build wrote it.
/// A failed write only loses a shortcut.
pub(crate) fn update(file: &Path, change: impl FnOnce(&mut RecentDocuments)) {
    let Some(mut list) = read(file) else {
        return;
    };
    change(&mut list);
    let _ = curvyo_storage_io::ensure_parent_dir(file);
    let _ = curvyo_storage_io::write_atomic(file, list.to_text().as_bytes());
}

fn rows(file: &Path) -> Vec<RecentDocumentPayload> {
    read(file)
        .unwrap_or_default()
        .rows()
        .into_iter()
        .map(|row| RecentDocumentPayload {
            name: row.name,
            folder: row.folder.display().to_string(),
            path: row.path.display().to_string(),
            found: row.found,
        })
        .collect()
}

/// A document at `path` was opened or saved: it goes first in the list.
pub(crate) fn record(app: &AppHandle, path: &Path) {
    if let Some(file) = recent_documents_file(app) {
        update(&file, |list| list.opened(path));
    }
}

/// The recent documents, most recent first.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn recent_documents(app: AppHandle) -> Vec<RecentDocumentPayload> {
    recent_documents_file(&app).map_or_else(Vec::new, |file| rows(&file))
}

/// Removes the recent document at `index`; no file is touched. The rows afterwards.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn remove_recent_document(app: AppHandle, index: usize) -> Vec<RecentDocumentPayload> {
    let Some(file) = recent_documents_file(&app) else {
        return Vec::new();
    };
    update(&file, |list| list.remove(index));
    rows(&file)
}

/// Empties the list; no file is touched.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn clear_recent_documents(app: AppHandle) {
    if let Some(file) = recent_documents_file(&app) {
        update(&file, RecentDocuments::clear);
    }
}

/// Opens the recent document at `index` the way a file the system hands over opens, so the page
/// runs the unsaved-changes check first (`specs/0051` criteria 25 to 28). A missing file is
/// `not-found` and changes nothing.
///
/// # Errors
/// `not-found` when the row or the file is gone.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn open_recent_document(app: AppHandle, index: usize) -> Result<(), String> {
    let path = recent_documents_file(&app)
        .as_deref()
        .and_then(read)
        .and_then(|list| list.path(index).map(Path::to_path_buf))
        .filter(|path| path.is_file())
        .ok_or_else(|| "not-found".to_owned())?;
    crate::project::open_handed_path(&app, &path);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Criterion 12: a newer file is never written over; a damaged one is replaced.
    #[test]
    fn a_newer_file_is_kept_and_a_damaged_one_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("recent-documents.toml");
        std::fs::write(&file, "format = 9\npaths = []\n").unwrap();
        update(&file, |list| list.opened(Path::new("/d/a.curvyo")));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "format = 9\npaths = []\n"
        );
        std::fs::write(&file, "junk =").unwrap();
        update(&file, |list| list.opened(Path::new("/d/a.curvyo")));
        assert_eq!(rows(&file).len(), 1);
    }
}
