//! The desktop's "Save as text file" of a recovery code: the system save dialog in the
//! Documents folder with the page's file name, then a write only the person's user can read.
//! The command keeps no copy of the text and never logs it.

use std::io::Write;
use std::path::Path;

use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

/// The name the dialog suggests when the page's name has no file name in it.
const FALLBACK_NAME: &str = "Curvyo recovery code.txt";

/// Saves `text` through the native Save dialog, suggesting the base name of `name`; `false` when
/// the person cancelled. On Unix the file has mode `0600` (architect review b4a S7).
///
/// # Errors
/// The write's failure as text (never the text itself).
#[tauri::command]
pub(crate) async fn save_recovery_code_file(
    app: AppHandle,
    name: String,
    text: String,
) -> Result<bool, String> {
    let mut dialog = app.dialog().file().set_file_name(base_name(&name));
    if let Ok(documents) = app.path().document_dir() {
        dialog = dialog.set_directory(documents);
    }
    let Some(path) = dialog
        .blocking_save_file()
        .and_then(|file| file.into_path().ok())
    else {
        return Ok(false);
    };
    write_private(&path, text.as_bytes()).map_err(|e| e.kind().to_string())?;
    Ok(true)
}

/// The last component of `name`: the page's name may not choose a folder.
fn base_name(name: &str) -> String {
    Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or(FALLBACK_NAME)
        .to_owned()
}

/// Writes `bytes` to a new temporary sibling of `path` (mode `0600` on Unix), then renames it
/// over `path`, so the text is never readable by another user, also not while it is written.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(FALLBACK_NAME);
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options.open(&tmp).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()
    });
    let renamed = written.and_then(|()| std::fs::rename(&tmp, path));
    if renamed.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    renamed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_base_name_is_suggested() {
        assert_eq!(
            base_name("cloud.lan recovery code.txt"),
            "cloud.lan recovery code.txt"
        );
        assert_eq!(base_name("../../.bashrc"), ".bashrc");
        assert_eq!(base_name("/etc/passwd"), "passwd");
        assert_eq!(base_name(""), FALLBACK_NAME);
        assert_eq!(base_name(".."), FALLBACK_NAME);
    }

    #[test]
    fn the_file_is_written_whole_and_private() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.txt");
        std::fs::write(&path, b"older").unwrap();
        write_private(&path, b"7ZZZZ-ZZZZZ").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"7ZZZZ-ZZZZZ");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            1,
            "no temporary left"
        );
    }
}
