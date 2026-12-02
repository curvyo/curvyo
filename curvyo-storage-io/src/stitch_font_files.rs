//! Keeps the zips of Ink/Stitch fonts that arrived from the maker's other devices in the
//! `stitch-fonts` folder beside the Curvyo font folder (`specs/0160-embroidery` EM59), where a
//! build before E14 never lists them.

use std::path::Path;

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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// EM59: an arrived Ink/Stitch zip is kept once in `stitch-fonts/`; anything else is refused.
    #[test]
    fn em59_an_arrived_inkstitch_zip_is_kept_in_its_own_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(STITCH_FONTS_FOLDER);
        let bytes = std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test.zip"),
        )
        .unwrap();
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
