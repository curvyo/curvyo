//! A converted font's catalogue entry and its `font.toml` (`specs/0160-embroidery` criteria 171
//! (d) and 174, `adrs.md` EM63 and EM65).

use curvyo_library_core::{FontCatalogueEntry, Licence, sha256_hex};
use serde::Serialize;

use crate::gate::{Licences, licence_name};

/// Where the upstream folders come from.
pub const UPSTREAM_REPOSITORY: &str = "https://github.com/inkstitch/embroidery-fonts";

/// The files of one converted font, by their names in its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFiles {
    /// `<id>.ttf`.
    pub ttf: Vec<u8>,
    /// `<id>.stitch.zip`.
    pub stitch: Vec<u8>,
    /// `specimen.svg`.
    pub specimen: Vec<u8>,
    /// `stitches.png`.
    pub stitch_preview: Vec<u8>,
}

/// What the entry says about the font besides its files.
#[derive(Debug, Clone, PartialEq)]
pub struct FontFacts<'a> {
    /// The upstream folder's name.
    pub id: &'a str,
    /// The family.
    pub name: &'a str,
    /// The author.
    pub author: &'a str,
    /// The credit text.
    pub credit: &'a str,
    /// `font.json`'s `keywords`.
    pub tags: &'a [String],
    /// The glyph count.
    pub glyphs: usize,
    /// `font.json`'s size range.
    pub scale_range: (f64, f64),
    /// The licences that passed the gate.
    pub licences: Licences,
}

fn licence(spdx: &str) -> Licence {
    let (name, url) = licence_name(spdx);
    Licence {
        spdx: spdx.to_owned(),
        name: name.to_owned(),
        url: url.to_owned(),
    }
}

fn len(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

/// The catalogue entry of the font `facts` with `files`.
#[must_use]
pub fn catalogue_entry(facts: &FontFacts<'_>, files: &FontFiles) -> FontCatalogueEntry {
    // invariant: scales are positive and far below u32::MAX percent.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let percent = |s: f64| (s * 100.0).round().max(0.0) as u32;
    FontCatalogueEntry {
        path: format!("fonts/{}", facts.id),
        name: facts.name.to_owned(),
        author: facts.author.to_owned(),
        tags: facts.tags.to_vec(),
        licence: Some(licence(facts.licences.own.spdx)),
        underlying_licence: facts.licences.underlying.map(|l| licence(l.spdx)),
        credit: Some(facts.credit.to_owned()).filter(|c| !c.trim().is_empty()),
        glyphs: u32::try_from(facts.glyphs).unwrap_or(u32::MAX),
        scale_percent: [percent(facts.scale_range.0), percent(facts.scale_range.1)],
        ttf_size: len(&files.ttf),
        ttf_sha256: sha256_hex(&files.ttf),
        stitch_size: len(&files.stitch),
        stitch_sha256: sha256_hex(&files.stitch),
        specimen_sha256: sha256_hex(&files.specimen),
        stitch_preview_sha256: sha256_hex(&files.stitch_preview),
    }
}

/// `font.toml`: the font's licence record beside its files.
#[derive(Debug, Serialize)]
struct FontToml<'a> {
    family: &'a str,
    spdx: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    underlying_spdx: Option<&'a str>,
    author: &'a str,
    credit: &'a str,
    upstream_repository: &'a str,
    upstream_folder: &'a str,
    upstream_commit: &'a str,
    converter: &'a str,
}

/// The `font.toml` of `facts`, converted from upstream `commit` by the converter `converter`.
///
/// # Panics
/// Never: a struct of strings always serialises to TOML.
#[must_use]
pub fn font_toml(facts: &FontFacts<'_>, commit: &str, converter: &str) -> String {
    let record = FontToml {
        family: facts.name,
        spdx: facts.licences.own.spdx,
        underlying_spdx: facts.licences.underlying.map(|l| l.spdx),
        author: facts.author,
        credit: facts.credit,
        upstream_repository: UPSTREAM_REPOSITORY,
        upstream_folder: facts.id,
        upstream_commit: commit,
        converter,
    };
    // invariant: a struct of strings always serialises to TOML.
    #[allow(clippy::expect_used)]
    toml::to_string(&record).expect("font.toml")
}
