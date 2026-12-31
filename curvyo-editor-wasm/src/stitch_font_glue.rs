//! The page's side of Add font for an Ink/Stitch font (`specs/0160-embroidery` criterion 161,
//! UX notes 27.3): the check's result as JSON and a dropped folder's zip.

use serde_json::json;

/// What Add font does with the zip `bytes`, as JSON: `{"stitch": false}` when it holds no
/// Ink/Stitch font; else `{"stitch": true, "family", "licence", "min_scale", "max_scale"}`,
/// `licence` the licence the font states (Frage 512 B: accepted whatever it is). The rule is
/// [`curvyo_ui_core::check_stitch_font`], the desktop's too.
#[must_use]
pub fn stitch_font_check(bytes: &[u8]) -> String {
    let Some(checked) = curvyo_ui_core::check_stitch_font(bytes) else {
        return json!({ "stitch": false }).to_string();
    };
    json!({
        "stitch": true,
        "family": checked.family,
        "licence": checked.licence,
        "min_scale": checked.min_scale,
        "max_scale": checked.max_scale,
    })
    .to_string()
}

/// The zip of a dropped folder `folder` holding `files`: document-core's one way of zipping
/// an Ink/Stitch font folder (UX notes 27.3); `None` for a name that is not a plain relative
/// path.
#[must_use]
pub fn stitch_folder_zip(folder: &str, files: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
    curvyo_document_core::zip_entry::folder_zip(folder, files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_files() -> Vec<(String, Vec<u8>)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test");
        ["font.json", "ltr.svg", "LICENSE"]
            .iter()
            .map(|name| ((*name).to_owned(), std::fs::read(dir.join(name)).unwrap()))
            .collect()
    }

    fn checked(bytes: &[u8]) -> serde_json::Value {
        serde_json::from_str(&stitch_font_check(bytes)).unwrap()
    }

    /// UX notes 27.3: a dropped folder becomes the same zip, whatever the order of its files.
    #[test]
    fn a_dropped_folder_zips_the_same_way_every_time() {
        let files = folder_files();
        let mut reversed = files.clone();
        reversed.reverse();
        let a = stitch_folder_zip("curvyo_stitch_test", &files).unwrap();
        assert_eq!(
            a,
            stitch_folder_zip("curvyo_stitch_test", &reversed).unwrap()
        );
        assert_eq!(checked(&a)["stitch"], true);
        assert_eq!(stitch_folder_zip("../x", &files), None);
        assert_eq!(
            stitch_folder_zip("x", &[("../a".to_owned(), Vec::new())]),
            None
        );
    }
}
