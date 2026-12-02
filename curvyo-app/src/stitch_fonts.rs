//! Add font for a zip that holds an Ink/Stitch font on the desktop (`specs/0160-embroidery`
//! criterion 161, EM59): the browser's check, then the zip kept whole in `stitch-fonts/`.

use std::path::Path;

/// What Add font did with one Ink/Stitch font zip: `outcome` is `"added"`, `"present"`,
/// `"refused"` (with the check's `notice`) or `"failed"` (it could not be kept).
#[derive(Clone, serde::Serialize)]
pub(crate) struct AddedStitch {
    name: String,
    outcome: &'static str,
    notice: Option<String>,
}

/// Add font for a zip `path` that holds an Ink/Stitch font: the check of the browser's Add font
/// (ADR 0099), then the zip is kept whole in `stitch_dir`; `None` when it is no such zip.
pub(crate) fn add_stitch_zip(stitch_dir: &Path, path: &Path) -> Option<AddedStitch> {
    let len = std::fs::metadata(path).ok()?.len();
    if len > curvyo_storage_io::MAX_FONT_FILE_BYTES {
        return None;
    }
    let bytes = curvyo_storage_io::read_to_vec(path).ok()?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let checked = curvyo_ui_core::check_stitch_font(&bytes, &name)?;
    if let Some(notice) = checked.refused {
        return Some(AddedStitch {
            name,
            outcome: "refused",
            notice: Some(notice),
        });
    }
    let outcome = match curvyo_storage_io::add_stitch_font(stitch_dir, &name, &bytes) {
        curvyo_storage_io::SyncedWrite::Written(_) => "added",
        curvyo_storage_io::SyncedWrite::Present => "present",
        curvyo_storage_io::SyncedWrite::NotAFont => "failed",
    };
    Some(AddedStitch {
        name,
        outcome,
        notice: None,
    })
}
