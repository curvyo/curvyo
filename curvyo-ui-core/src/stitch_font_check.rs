//! Add font's check of an Ink/Stitch font zip against ADR 0099's list, with its refusal notices
//! (`specs/0160-embroidery` criterion 161, Frage 506 A, UX notes 27.3), one rule for every host.

use curvyo_library_core::FontLicence;
use curvyo_text_core::stitch_font_info;

/// The longest file name a notice shows before it is cut (UX notes 27.3).
const MAX_SHOWN_NAME: usize = 24;

/// What Add font does with a zip that holds an Ink/Stitch font.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchFontCheck {
    /// `font.json`'s `name`: the family.
    pub family: String,
    /// The accepted licence, `None` when refused.
    pub licence: Option<&'static FontLicence>,
    /// The smallest scale the font is digitised for (1.0 = its own size).
    pub min_scale: f64,
    /// The largest scale.
    pub max_scale: f64,
    /// The refusal notice, `None` when the font is accepted.
    pub refused: Option<String>,
}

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

/// Checks the zip `bytes` named `file_name`: `None` when it holds no Ink/Stitch font; else the
/// family, the accepted licence or the refusal notice (no licence file, or a licence not on
/// ADR 0099's list).
#[must_use]
pub fn check_stitch_font(bytes: &[u8], file_name: &str) -> Option<StitchFontCheck> {
    let info = stitch_font_info(bytes).ok()?;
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
    Some(StitchFontCheck {
        family: info.name,
        licence: licence.filter(|_| refused.is_none()),
        min_scale: info.min_scale,
        max_scale: info.max_scale,
        refused,
    })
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

    /// Criterion 161: the test font passes ADR 0099's list through the alias of "Public Domain".
    #[test]
    fn c161_the_test_font_is_accepted_with_its_licence_record() {
        let checked = check_stitch_font(FIXTURE, "curvyo_stitch_test.zip").unwrap();
        assert_eq!(checked.family, "Curvyo Stitch Test");
        assert_eq!(
            checked.licence.map(|l| l.spdx),
            Some("LicenseRef-public-domain")
        );
        assert_eq!(checked.refused, None);
        assert_eq!(check_stitch_font(b"not a zip", "a.zip"), None);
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
        let zip = curvyo_text_core::stitch_folder_zip("Abril", &files).unwrap();
        let checked = check_stitch_font(&zip, "Abril.zip").unwrap();
        assert_eq!(
            checked.refused.as_deref(),
            Some("Abril.zip: its licence (CC BY-NC 4.0) does not allow it in Curvyo.")
        );
        assert_eq!(checked.licence, None);
        files.retain(|(name, _)| name != "LICENSE");
        let zip = curvyo_text_core::stitch_folder_zip("Abril", &files).unwrap();
        assert_eq!(
            check_stitch_font(&zip, "Abril.zip")
                .unwrap()
                .refused
                .as_deref(),
            Some("Abril: no licence file. Nothing was added.")
        );
    }
}
