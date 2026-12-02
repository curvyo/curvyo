//! Add font's check of an Ink/Stitch font against ADR 0099's list, with its refusal notices
//! (`specs/0160-embroidery` criterion 161, Frage 506 A, UX notes 27.3).

use curvyo_library_core::FontLicence;
use curvyo_text_core::stitch_font_info;
use serde_json::json;

/// The longest file name a notice shows before it is cut (UX notes 27.3).
const MAX_SHOWN_NAME: usize = 24;

/// `name` cut to [`MAX_SHOWN_NAME`] characters with an ellipsis.
fn shown(name: &str) -> String {
    if name.chars().count() <= MAX_SHOWN_NAME {
        name.to_owned()
    } else {
        let cut: String = name.chars().take(MAX_SHOWN_NAME - 1).collect();
        format!("{cut}\u{2026}")
    }
}

/// `file_name` without its last extension.
fn stem(file_name: &str) -> &str {
    file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem)
        .trim()
}

/// What Add font does with the zip `bytes` named `file_name`, as JSON: `{"stitch": false}` when
/// it holds no Ink/Stitch font; else `{"stitch": true, "family", "licence", "credit",
/// "share_alike", "min_scale", "max_scale", "refused"}`, `licence` the SPDX id of an accepted
/// font, `refused` the notice of a refused one (else `null`).
#[must_use]
pub fn stitch_font_check(bytes: &[u8], file_name: &str) -> String {
    let Ok(info) = stitch_font_info(bytes) else {
        return json!({ "stitch": false }).to_string();
    };
    let licence = FontLicence::from_upstream(&info.licence);
    let refused = if !info.has_licence_file {
        Some(format!(
            "{}: no licence file. Nothing was added.",
            shown(stem(file_name))
        ))
    } else if licence.is_none() {
        Some(format!(
            "{}: its licence ({}) does not allow it in Curvyo.",
            shown(file_name),
            info.licence
                .chars()
                .take(MAX_SHOWN_NAME)
                .collect::<String>()
        ))
    } else {
        None
    };
    json!({
        "stitch": true,
        "family": info.name,
        "licence": licence.map(|l| l.spdx),
        "credit": licence.is_some_and(|l| l.credit),
        "share_alike": licence.is_some_and(|l| l.share_alike),
        "min_scale": info.min_scale,
        "max_scale": info.max_scale,
        "refused": refused,
    })
    .to_string()
}

/// The zip of a dropped folder `folder` holding `files`: the text engine's one way of zipping
/// an Ink/Stitch font folder (UX notes 27.3); `None` for a name that is not a plain relative
/// path.
#[must_use]
pub fn stitch_folder_zip(folder: &str, files: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
    curvyo_text_core::stitch_folder_zip(folder, files)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &[u8] =
        include_bytes!("../../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test.zip");

    fn folder_files() -> Vec<(String, Vec<u8>)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test");
        ["font.json", "ltr.svg", "LICENSE"]
            .iter()
            .map(|name| ((*name).to_owned(), std::fs::read(dir.join(name)).unwrap()))
            .collect()
    }

    fn checked(bytes: &[u8], name: &str) -> serde_json::Value {
        serde_json::from_str(&stitch_font_check(bytes, name)).unwrap()
    }

    /// Criterion 161: the test font passes ADR 0099's list through the alias of "Public Domain".
    #[test]
    fn c161_the_test_font_is_accepted_with_its_licence_record() {
        let v = checked(FIXTURE, "curvyo_stitch_test.zip");
        assert_eq!(v["stitch"], true);
        assert_eq!(v["family"], "Curvyo Stitch Test");
        assert_eq!(v["licence"], "LicenseRef-public-domain");
        assert_eq!(v["refused"], serde_json::Value::Null);
        assert_eq!(checked(b"not a zip", "a.zip")["stitch"], false);
    }

    /// Criterion 161: a non-commercial licence and a folder without a licence file are refused
    /// with their notices.
    #[test]
    fn c161_a_non_commercial_font_and_one_without_licence_are_refused() {
        let mut files = folder_files();
        let json = String::from_utf8(files[0].1.clone())
            .unwrap()
            .replace("\"Public Domain\"", "\"CC BY-NC 4.0\"");
        files[0].1 = json.into_bytes();
        let zip = stitch_folder_zip("Abril", &files).unwrap();
        assert_eq!(
            checked(&zip, "Abril.zip")["refused"],
            "Abril.zip: its licence (CC BY-NC 4.0) does not allow it in Curvyo."
        );
        files.retain(|(name, _)| name != "LICENSE");
        let zip = stitch_folder_zip("Abril", &files).unwrap();
        assert_eq!(
            checked(&zip, "Abril.zip")["refused"],
            "Abril: no licence file. Nothing was added."
        );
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
        assert_eq!(checked(&a, "curvyo_stitch_test")["stitch"], true);
        assert_eq!(stitch_folder_zip("../x", &files), None);
        assert_eq!(
            stitch_folder_zip("x", &[("../a".to_owned(), Vec::new())]),
            None
        );
    }
}
