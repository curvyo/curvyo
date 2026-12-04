//! The zips of Ink/Stitch fonts kept in the `stitch-fonts` folder beside the Curvyo font folder
//! (`specs/0160-embroidery` criterion 161, EM59), where a build before E14 never lists them.

use std::path::{Path, PathBuf};

use curvyo_text_core::{sanitised_name, stitch_font_info};

use crate::filesystem::write_atomic;
use crate::font_sync_files::SyncedWrite;

/// The folder's name beside the Curvyo font folder.
pub const STITCH_FONTS_FOLDER: &str = "stitch-fonts";

/// Writes the zip `bytes` named `file_name` into `dir` (created when missing): refused unless it
/// is a plain `.zip` name holding an Ink/Stitch font; the same bytes already there are present.
#[must_use]
pub fn write_synced_stitch_font(dir: &Path, file_name: &str, bytes: &[u8]) -> SyncedWrite {
    let plain = !file_name.contains(['/', '\\', '\0'])
        && sanitised_name(file_name) == file_name
        && file_name.to_ascii_lowercase().ends_with(".zip");
    if !plain || stitch_font_info(bytes).is_err() {
        return SyncedWrite::NotAFont;
    }
    if std::fs::create_dir_all(dir).is_err() {
        return SyncedWrite::NotAFont;
    }
    let path = dir.join(file_name);
    match std::fs::read(&path) {
        Ok(held) if held == bytes => return SyncedWrite::Present,
        Ok(_) => return SyncedWrite::NotAFont,
        Err(_) => {}
    }
    if write_atomic(&path, bytes).is_err() {
        return SyncedWrite::NotAFont;
    }
    SyncedWrite::Written(file_name.to_owned())
}

/// One kept Ink/Stitch font: its zip and the family its `font.json` names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StitchFontFile {
    /// The zip (host side only).
    pub path: PathBuf,
    /// `font.json`'s `name`.
    pub family: String,
    /// The zip's size in bytes.
    pub size: u64,
    /// `<length>-<modified seconds>` of the zip.
    pub stamp: String,
}

/// The Ink/Stitch fonts kept in `dir`, by file name: every `.zip` directly in it that holds one;
/// none when the folder is missing.
#[must_use]
pub fn list_stitch_fonts(dir: &Path) -> Vec<StitchFontFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_zip_name(path))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| {
            let bytes = std::fs::read(&path).ok()?;
            let info = stitch_font_info(&bytes).ok()?;
            Some(StitchFontFile {
                stamp: crate::fonts::stamp_of(&path),
                size: bytes.len() as u64,
                family: info.name,
                path,
            })
        })
        .collect()
}

fn is_zip_name(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
}

/// Keeps the zip `bytes` that Add font accepted, named `file_name` made safe, in `dir` (created
/// when missing): present when a kept zip has the same bytes; a kept zip of that name is
/// replaced, as the browser's store does; refused when it holds no Ink/Stitch font.
#[must_use]
pub fn add_stitch_font(dir: &Path, file_name: &str, bytes: &[u8]) -> SyncedWrite {
    let base = file_name.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = sanitised_name(base);
    if !name.to_ascii_lowercase().ends_with(".zip") || stitch_font_info(bytes).is_err() {
        return SyncedWrite::NotAFont;
    }
    if list_stitch_fonts(dir)
        .iter()
        .any(|kept| std::fs::read(&kept.path).is_ok_and(|held| held == bytes))
    {
        return SyncedWrite::Present;
    }
    if std::fs::create_dir_all(dir).is_err() || write_atomic(&dir.join(&name), bytes).is_err() {
        return SyncedWrite::NotAFont;
    }
    SyncedWrite::Written(name)
}

/// What removing kept Ink/Stitch fonts did, by file name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemovedStitchFonts {
    /// Taken away.
    pub removed: Vec<String>,
    /// Kept: not a zip directly in the folder, or it could not be taken away.
    pub kept: Vec<String>,
}

/// Takes the zips at `paths` out of `dir`, each only when it lies directly in `dir`; `trash`
/// moves them to the operating system's trash (a font deleted on another device), else they are
/// deleted (Remove).
#[must_use]
pub fn remove_stitch_fonts(dir: &Path, paths: &[PathBuf], trash: bool) -> RemovedStitchFonts {
    let mut report = RemovedStitchFonts::default();
    let folder = dir.canonicalize().ok();
    for path in paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let inside = folder.as_ref().is_some_and(|folder| {
            path.canonicalize()
                .is_ok_and(|p| p.parent() == Some(folder.as_path()) && is_zip_name(&p))
        });
        let gone = inside
            && if trash {
                ::trash::delete(path).is_ok()
            } else {
                std::fs::remove_file(path).is_ok()
            };
        if gone {
            report.removed.push(name);
        } else {
            report.kept.push(name);
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test.zip"),
        )
        .unwrap()
    }

    /// Criterion 161 on the desktop: an added zip is listed with its family, a second add of the
    /// same bytes is present, a listing after a restart finds it again, Remove takes it away.
    #[test]
    fn c161_an_added_zip_is_listed_until_removed() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(STITCH_FONTS_FOLDER);
        assert_eq!(list_stitch_fonts(&folder), Vec::new());
        let bytes = fixture();
        assert_eq!(
            add_stitch_font(&folder, "C:\\in\\Stitch: Test.zip", &bytes),
            SyncedWrite::Written("Stitch_ Test.zip".to_owned())
        );
        assert_eq!(
            add_stitch_font(&folder, "other.zip", &bytes),
            SyncedWrite::Present
        );
        assert_eq!(
            add_stitch_font(&folder, "x.zip", b"PK\x03\x04"),
            SyncedWrite::NotAFont
        );
        std::fs::write(folder.join("notes.zip"), b"no font").unwrap();
        let listed = list_stitch_fonts(&folder);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].family, "Curvyo Stitch Test");
        assert_eq!(listed[0].size, bytes.len() as u64);
        let outside = dir.path().join("outside.zip");
        std::fs::write(&outside, &bytes).unwrap();
        let report = remove_stitch_fonts(&folder, &[listed[0].path.clone(), outside], false);
        assert_eq!(report.removed, ["Stitch_ Test.zip"]);
        assert_eq!(report.kept, ["outside.zip"]);
        assert_eq!(list_stitch_fonts(&folder), Vec::new());
    }

    /// EM59: an arrived Ink/Stitch zip is kept once in `stitch-fonts/`; anything else is refused.
    #[test]
    fn em59_an_arrived_inkstitch_zip_is_kept_in_its_own_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(STITCH_FONTS_FOLDER);
        let bytes = fixture();
        assert_eq!(
            write_synced_stitch_font(&folder, "test.zip", &bytes),
            SyncedWrite::Written("test.zip".to_owned())
        );
        assert_eq!(
            write_synced_stitch_font(&folder, "test.zip", &bytes),
            SyncedWrite::Present
        );
        assert_eq!(
            write_synced_stitch_font(&folder, "../x.zip", &bytes),
            SyncedWrite::NotAFont
        );
        assert_eq!(
            write_synced_stitch_font(&folder, "x.zip", b"PK\x03\x04"),
            SyncedWrite::NotAFont
        );
    }
}
