//! Add font's reading of an Ink/Stitch font zip: its family, size range and the licence it
//! states (`specs/0160-embroidery` criterion 161, Frage 512 B: any folder is accepted, whatever
//! its licence), one rule for every host.

use curvyo_text_core::stitch_font_info;

use crate::library_online_text::LICENCE_UNKNOWN;

/// What Add font keeps of a zip that holds an Ink/Stitch font.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchFontCheck {
    /// `font.json`'s `name`: the family.
    pub family: String,
    /// The licence as the font states it: its licence file's text, else `font.json`'s
    /// `font_license`, else "Licence unknown".
    pub licence: String,
    /// The smallest scale the font is digitised for (1.0 = its own size).
    pub min_scale: f64,
    /// The largest scale.
    pub max_scale: f64,
}

/// Reads the zip `bytes`: `None` when it holds no Ink/Stitch font (the only refusal, criterion
/// 161); else its family, the licence it states and its size range.
#[must_use]
pub fn check_stitch_font(bytes: &[u8]) -> Option<StitchFontCheck> {
    let info = stitch_font_info(bytes).ok()?;
    let licence = info
        .licence_file
        .filter(|text| !text.trim().is_empty())
        .or(info.licence)
        .unwrap_or_else(|| LICENCE_UNKNOWN.to_owned());
    Some(StitchFontCheck {
        family: info.name,
        licence,
        min_scale: info.min_scale,
        max_scale: info.max_scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &[u8] =
        include_bytes!("../../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test.zip");

    /// The fixture's folder with `font_license` replaced by `licence` (`None`: left out) and its
    /// licence file kept or left out.
    fn variant(licence: Option<&str>, licence_file: bool) -> Vec<u8> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test");
        let mut files: Vec<(String, Vec<u8>)> = ["font.json", "ltr.svg", "LICENSE"]
            .iter()
            .map(|name| ((*name).to_owned(), std::fs::read(dir.join(name)).unwrap()))
            .collect();
        let json = String::from_utf8(files[0].1.clone()).unwrap();
        let json = match licence {
            Some(text) => json.replace("\"Public Domain\"", &format!("\"{text}\"")),
            None => json.replace("\"font_license\": \"Public Domain\",", ""),
        };
        files[0].1 = json.into_bytes();
        if !licence_file {
            files.retain(|(name, _)| name != "LICENSE");
        }
        curvyo_document_core::zip_entry::folder_zip("Abril", &files).unwrap()
    }

    /// Criterion 161: the test font is read with its family, size range and licence file text.
    #[test]
    fn c161_the_test_font_is_read_with_its_licence_text() {
        let checked = check_stitch_font(FIXTURE).unwrap();
        assert_eq!(checked.family, "Curvyo Stitch Test");
        assert!(checked.licence.contains("CC0 1.0 Universal"));
        assert_eq!((checked.min_scale, checked.max_scale), (0.75, 1.5));
        assert_eq!(check_stitch_font(b"not a zip"), None);
    }

    /// Criterion 161 (Frage 512 B): a non-commercial font without a licence file is accepted
    /// and shows its `font_license` as written; one with neither shows "Licence unknown".
    #[test]
    fn c161_a_non_commercial_font_and_one_without_licence_are_accepted() {
        let checked = check_stitch_font(&variant(Some("CC BY-NC 4.0"), false)).unwrap();
        assert_eq!(checked.licence, "CC BY-NC 4.0");
        let with_file = check_stitch_font(&variant(Some("CC BY-NC 4.0"), true)).unwrap();
        assert!(with_file.licence.contains("CC0 1.0 Universal"));
        let unknown = check_stitch_font(&variant(None, false)).unwrap();
        assert_eq!(unknown.licence, "Licence unknown");
        assert_eq!(unknown.family, "Curvyo Stitch Test");
    }
}
