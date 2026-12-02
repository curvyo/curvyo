//! The desktop side of the font sync (`specs/0116-library-sync` criteria 11, 16 and 18): the
//! page hands the bytes of fonts that arrived from the maker's other devices, and they are
//! written into the Curvyo font folder under the rules of Add font; a font deleted on another
//! device goes to the operating system's trash. The commands decide nothing about the sync.

use tauri::{AppHandle, State};

use crate::fonts::{
    FaceToRemove, FontFiles, RemovedFonts, fonts_dir, remove_listed, stitch_fonts_dir,
};

/// One font that arrived: its name, folder, bytes and licence files.
#[derive(serde::Deserialize)]
pub(crate) struct ArrivedFont {
    file_name: String,
    folder: Option<String>,
    bytes: Vec<u8>,
    documents: Vec<ArrivedDocument>,
}

/// A licence or readme file that arrived with a font.
#[derive(serde::Deserialize)]
pub(crate) struct ArrivedDocument {
    name: String,
    bytes: Vec<u8>,
}

/// What was done with one arrived font: `"written"`, `"present"` or `"refused"`.
fn outcome(write: &curvyo_storage_io::SyncedWrite) -> &'static str {
    match write {
        curvyo_storage_io::SyncedWrite::Written(_) => "written",
        curvyo_storage_io::SyncedWrite::Present => "present",
        curvyo_storage_io::SyncedWrite::NotAFont => "refused",
    }
}

fn write_all(dir: &std::path::Path, fonts: &[ArrivedFont]) -> Vec<&'static str> {
    fonts
        .iter()
        .map(|font| {
            let documents: Vec<(String, Vec<u8>)> = font
                .documents
                .iter()
                .map(|d| (d.name.clone(), d.bytes.clone()))
                .collect();
            outcome(&curvyo_storage_io::write_synced_font(
                dir,
                &curvyo_storage_io::SyncedFont {
                    file_name: &font.file_name,
                    folder: font.folder.as_deref(),
                    bytes: &font.bytes,
                    documents: &documents,
                },
            ))
        })
        .collect()
}

/// Writes fonts that arrived from other devices into the Curvyo folder; one outcome per font, in
/// order. Runs off the main thread.
#[tauri::command]
pub(crate) async fn add_synced_fonts(
    app: AppHandle,
    fonts: Vec<ArrivedFont>,
) -> Result<Vec<&'static str>, String> {
    let dir = fonts_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || write_all(&dir, &fonts))
        .await
        .map_err(|error| error.to_string())
}

/// One Ink/Stitch zip that arrived (`specs/0160-embroidery` EM59).
#[derive(serde::Deserialize)]
pub(crate) struct ArrivedStitchFont {
    file_name: String,
    bytes: Vec<u8>,
}

/// Keeps Ink/Stitch zips that arrived in `stitch-fonts/` beside the Curvyo font folder, where a
/// build before E14 never lists them; one outcome per zip, in order. Runs off the main thread.
#[tauri::command]
pub(crate) async fn add_synced_stitch_fonts(
    app: AppHandle,
    fonts: Vec<ArrivedStitchFont>,
) -> Result<Vec<&'static str>, String> {
    let dir = stitch_fonts_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || write_all_stitch(&dir, &fonts))
        .await
        .map_err(|error| error.to_string())
}

/// Keeps each arrived zip that Add font's check accepts (ADR 0099), as the browser does.
fn write_all_stitch(dir: &std::path::Path, fonts: &[ArrivedStitchFont]) -> Vec<&'static str> {
    fonts
        .iter()
        .map(|font| {
            let accepted = curvyo_ui_core::check_stitch_font(&font.bytes, &font.file_name)
                .is_some_and(|checked| checked.refused.is_none());
            if !accepted {
                return "refused";
            }
            outcome(&curvyo_storage_io::write_synced_stitch_font(
                dir,
                &font.file_name,
                &font.bytes,
            ))
        })
        .collect()
}

/// Moves the files of the listed faces to the operating system's trash (a font deleted on
/// another device, criterion 11), under the rules of Remove: only files in the Curvyo folder
/// whose faces are all given, and kept Ink/Stitch zips.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn trash_font_files(
    app: AppHandle,
    faces: Vec<FaceToRemove>,
    files: State<'_, FontFiles>,
) -> Result<RemovedFonts, String> {
    Ok(remove_listed(
        &files,
        &fonts_dir(&app)?,
        &stitch_fonts_dir(&app)?,
        faces,
        true,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes that are no font are refused and write nothing; the outcome words are the page's.
    #[test]
    fn a_non_font_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let fonts = [ArrivedFont {
            file_name: "junk.ttf".to_owned(),
            folder: None,
            bytes: b"nope".to_vec(),
            documents: Vec::new(),
        }];
        assert_eq!(write_all(dir.path(), &fonts), ["refused"]);
    }

    /// EM59: an arrived zip whose licence Add font refuses is not kept, as in the browser.
    #[test]
    fn em59_an_arrived_zip_is_kept_only_when_its_licence_passes() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test.zip"),
        )
        .unwrap();
        let fonts = [
            ArrivedStitchFont {
                file_name: "a.zip".to_owned(),
                bytes: bytes.clone(),
            },
            ArrivedStitchFont {
                file_name: "junk.zip".to_owned(),
                bytes: b"nope".to_vec(),
            },
        ];
        assert_eq!(write_all_stitch(dir.path(), &fonts), ["written", "refused"]);
    }
}
