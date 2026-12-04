//! A font entry of a Git catalogue index (`specs/0160-embroidery` criterion 174, `adrs.md` EM65):
//! the stitch font converter writes it and the catalogue reader checks it, with one type.

use serde::{Deserialize, Serialize};

use crate::catalogue::{Licence, hex64, needs_credit, path_ok};
use crate::request::Request;

/// The number of fonts an index may list.
pub const MAX_FONTS: usize = 10_000;
/// The largest `.ttf` or stitch zip a catalogue font may have: the font library's per-file limit
/// (`MAX_SYNCED_FONT_BYTES`, 16 MiB).
pub const MAX_CATALOGUE_FONT_BYTES: u64 = 16 * 1024 * 1024;

/// One converted stitch font of a catalogue: its outline font, stitch data and previews under
/// `path`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct FontCatalogueEntry {
    /// The folder, `fonts/<id>`.
    pub path: String,
    /// The family's name.
    pub name: String,
    /// The author.
    #[serde(default)]
    pub author: String,
    /// The tags (`font.json`'s `keywords`).
    #[serde(default)]
    pub tags: Vec<String>,
    /// The font's own licence.
    #[serde(default)]
    pub licence: Option<Licence>,
    /// The licence of the font it was made from, `None` when its licence file names none.
    #[serde(default)]
    pub underlying_licence: Option<Licence>,
    /// The credit text, required for licences that need attribution.
    #[serde(default)]
    pub credit: Option<String>,
    /// How many glyphs the font has.
    pub glyphs: u32,
    /// `font.json`'s size range in whole percent.
    pub scale_percent: [u32; 2],
    /// The `.ttf`'s size in bytes.
    pub ttf_size: u64,
    /// The `.ttf`'s SHA-256, lower-case hex.
    pub ttf_sha256: String,
    /// The stitch zip's size in bytes.
    pub stitch_size: u64,
    /// The stitch zip's SHA-256.
    pub stitch_sha256: String,
    /// The specimen SVG's SHA-256.
    pub specimen_sha256: String,
    /// The stitch preview PNG's SHA-256.
    pub stitch_preview_sha256: String,
}

impl FontCatalogueEntry {
    /// The font's id: the last segment of its path.
    #[must_use]
    pub fn id(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// The request of its file `name` (`<id>.ttf`, `<id>.stitch.zip`, `specimen.svg`,
    /// `stitches.png`) below the catalogue's `base`.
    #[must_use]
    pub fn file_request(&self, base: &str, name: &str) -> Request {
        Request::below(base, &format!("{}/{name}", self.path))
    }

    /// Whether the entry keeps EM65's rules: the path rule, a name, four hashes, the size
    /// limits, a stated licence and a credit where a licence needs one. The previews' limit
    /// ([`crate::MAX_PICTURE_BYTES`]) is checked when they are fetched.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let stated = |l: &Licence| !l.spdx.trim().is_empty() || !l.name.trim().is_empty();
        let credit_needed = [&self.licence, &self.underlying_licence]
            .into_iter()
            .flatten()
            .any(|l| needs_credit(&l.spdx));
        let credit_ok =
            !credit_needed || self.credit.as_ref().is_some_and(|c| !c.trim().is_empty());
        path_ok(&self.path)
            && !self.name.trim().is_empty()
            && [
                &self.ttf_sha256,
                &self.stitch_sha256,
                &self.specimen_sha256,
                &self.stitch_preview_sha256,
            ]
            .into_iter()
            .all(|h| hex64(h))
            && self.ttf_size <= MAX_CATALOGUE_FONT_BYTES
            && self.stitch_size <= MAX_CATALOGUE_FONT_BYTES
            && self.licence.as_ref().is_some_and(stated)
            && credit_ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Catalogue;

    fn entry() -> FontCatalogueEntry {
        FontCatalogueEntry {
            path: "fonts/curvyo_stitch_test".to_owned(),
            name: "Curvyo Stitch Test".to_owned(),
            author: String::new(),
            tags: vec!["test".to_owned()],
            licence: Some(Licence {
                spdx: "LicenseRef-public-domain".to_owned(),
                name: "Public domain".to_owned(),
                url: String::new(),
            }),
            underlying_licence: None,
            credit: None,
            glyphs: 4,
            scale_percent: [75, 150],
            ttf_size: 1000,
            ttf_sha256: "a".repeat(64),
            stitch_size: 2000,
            stitch_sha256: "b".repeat(64),
            specimen_sha256: "c".repeat(64),
            stitch_preview_sha256: "d".repeat(64),
        }
    }

    fn index(fonts: &[FontCatalogueEntry]) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "catalogue_format": 1,
            "name": "Curvyo stitch fonts",
            "templates": [],
            "fonts": fonts,
        }))
        .unwrap()
    }

    /// EM65: a written index reads back with its font entry; an index with templates only reads
    /// as before.
    #[test]
    fn c174_a_font_entry_round_trips_and_templates_only_still_parse() {
        let read = Catalogue::parse(&index(&[entry()])).unwrap();
        assert_eq!(read.fonts, [entry()]);
        assert_eq!(read.skipped, 0);
        assert_eq!(read.fonts[0].id(), "curvyo_stitch_test");
        let old = br#"{"catalogue_format": 1, "name": "x", "templates": []}"#;
        assert_eq!(Catalogue::parse(old).unwrap().fonts, []);
    }

    /// EM65: an entry with a bad hash, an over-limit size or a CC BY licence without credit is
    /// skipped and counted.
    #[test]
    fn c174_entries_that_break_a_rule_are_skipped() {
        let mut bad_hash = entry();
        bad_hash.ttf_sha256 = "x".to_owned();
        bad_hash.path = "fonts/a".to_owned();
        let mut too_large = entry();
        too_large.stitch_size = MAX_CATALOGUE_FONT_BYTES + 1;
        too_large.path = "fonts/b".to_owned();
        let mut no_credit = entry();
        no_credit.underlying_licence = Some(Licence {
            spdx: "CC-BY-4.0".to_owned(),
            name: String::new(),
            url: String::new(),
        });
        no_credit.path = "fonts/c".to_owned();
        let mut credited = no_credit.clone();
        credited.credit = Some("By someone".to_owned());
        credited.path = "fonts/d".to_owned();
        let read = Catalogue::parse(&index(&[bad_hash, too_large, no_credit, credited])).unwrap();
        assert_eq!(read.skipped, 3);
        assert_eq!(read.fonts.len(), 1);
        assert_eq!(read.fonts[0].path, "fonts/d");
    }
}
