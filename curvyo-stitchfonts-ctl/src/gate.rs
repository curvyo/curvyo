//! ADR 0099 rule 2 on both licence layers (`specs/0160-embroidery` criterion 173, `adrs.md`
//! EM63): which upstream folders enter the catalogue, and the reason of each one that does not.

use std::fmt;

use curvyo_library_core::FontLicence;
use curvyo_text_core::StitchFontTables;

use crate::review::ReviewRow;

/// The two licences of a font that passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Licences {
    /// The font's own licence.
    pub own: &'static FontLicence,
    /// The underlying font's, `None` when the review records none.
    pub underlying: Option<&'static FontLicence>,
}

/// Why a folder stays out of the catalogue; its text is the reason in `licences.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// The folder name breaks the catalogue's path rule.
    BadName,
    /// No readable `font.json` and glyph SVG.
    NotAFont,
    /// The folder has no licence file.
    NoLicenceFile,
    /// `font.json` states no licence.
    NoLicence,
    /// The font's own licence is not on ADR 0099's list.
    OwnOffList(String),
    /// The review table has no row for the folder.
    NotReviewed,
    /// The underlying font's licence is not on the list (freeware included).
    UnderlyingOffList(String),
    /// A permission granted to Ink/Stitch alone.
    InkStitchOnly,
    /// An OFL font that upstream relabels CC-BY-SA.
    Relabelled,
    /// An OFL font whose name uses a Reserved Font Name: the conversion modifies it.
    ReservedFontName(String),
    /// A licence that asks for credit, and the review states none.
    NoCredit,
    /// The `.ttf` or the stitch zip is over 16 MiB.
    OverLimit,
    /// A glyph over the point limit after simplification, or outside the `i16` range.
    TooComplex,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName => f.write_str("folder name breaks the path rule"),
            Self::NotAFont => f.write_str("not an Ink/Stitch font"),
            Self::NoLicenceFile => f.write_str("no licence file"),
            Self::NoLicence => f.write_str("no licence stated"),
            Self::OwnOffList(text) => write!(f, "licence not on the list ({text})"),
            Self::NotReviewed => f.write_str("not reviewed yet"),
            Self::UnderlyingOffList(id) => write!(f, "underlying licence not on the list ({id})"),
            Self::InkStitchOnly => f.write_str("permission granted to Ink/Stitch only"),
            Self::Relabelled => f.write_str("OFL font relabelled CC-BY-SA"),
            Self::ReservedFontName(name) => write!(f, "Reserved Font Name ({name})"),
            Self::NoCredit => f.write_str("credit missing in the review table"),
            Self::OverLimit => f.write_str("over 16 MiB"),
            Self::TooComplex => f.write_str("glyph too complex"),
        }
    }
}

/// The underlying licence the review records: `Ok(None)` for `none`.
fn underlying(row: &ReviewRow) -> Result<Option<&'static FontLicence>, Reason> {
    match row.underlying.trim() {
        "none" => Ok(None),
        id => FontLicence::by_spdx(id)
            .map(Some)
            .ok_or_else(|| Reason::UnderlyingOffList(id.to_owned())),
    }
}

/// ADR 0099 rule 2 for the font `tables` with its review `row`: its licences, or the first
/// reason it stays out.
///
/// # Errors
/// The [`Reason`] the folder stays out.
pub fn gate(tables: &StitchFontTables, row: Option<&ReviewRow>) -> Result<Licences, Reason> {
    if !tables.has_licence_file {
        return Err(Reason::NoLicenceFile);
    }
    let text = tables.licence.as_deref().ok_or(Reason::NoLicence)?;
    let own =
        FontLicence::from_upstream(text).ok_or_else(|| Reason::OwnOffList(text.to_owned()))?;
    let row = row.ok_or(Reason::NotReviewed)?;
    let underlying = underlying(row)?;
    if row.ink_stitch_only {
        return Err(Reason::InkStitchOnly);
    }
    if row.relabelled {
        return Err(Reason::Relabelled);
    }
    if !row.reserved_font_name.trim().is_empty() {
        return Err(Reason::ReservedFontName(
            row.reserved_font_name.trim().to_owned(),
        ));
    }
    let credit = own.credit || underlying.is_some_and(|l| l.credit);
    if credit && row.credit.trim().is_empty() {
        return Err(Reason::NoCredit);
    }
    Ok(Licences { own, underlying })
}

/// The licence's name and address as the catalogue states them.
#[must_use]
pub fn licence_name(spdx: &str) -> (&'static str, &'static str) {
    match spdx {
        "OFL-1.1" | "OFL-1.1-RFN" | "OFL-1.1-no-RFN" => {
            ("SIL Open Font License 1.1", "https://openfontlicense.org")
        }
        "Apache-2.0" => (
            "Apache License 2.0",
            "https://www.apache.org/licenses/LICENSE-2.0",
        ),
        "MIT" => ("MIT License", "https://opensource.org/license/mit"),
        "BSD-2-Clause" => (
            "BSD 2-Clause License",
            "https://opensource.org/license/bsd-2-clause",
        ),
        "BSD-3-Clause" => (
            "BSD 3-Clause License",
            "https://opensource.org/license/bsd-3-clause",
        ),
        "Zlib" => ("zlib License", "https://opensource.org/license/zlib"),
        "Ubuntu-font-1.0" => (
            "Ubuntu Font Licence 1.0",
            "https://ubuntu.com/legal/font-licence",
        ),
        "Bitstream-Vera" => (
            "Bitstream Vera Font License",
            "https://spdx.org/licenses/Bitstream-Vera.html",
        ),
        "CC0-1.0" => (
            "CC0 1.0 Universal",
            "https://creativecommons.org/publicdomain/zero/1.0/",
        ),
        "Unlicense" => ("The Unlicense", "https://unlicense.org"),
        "LicenseRef-public-domain" => ("Public domain", ""),
        "LicenseRef-Hershey" => ("Hershey font notice", ""),
        "CC-BY-3.0" => ("CC BY 3.0", "https://creativecommons.org/licenses/by/3.0/"),
        "CC-BY-4.0" => ("CC BY 4.0", "https://creativecommons.org/licenses/by/4.0/"),
        "CC-BY-SA-2.5" => (
            "CC BY-SA 2.5",
            "https://creativecommons.org/licenses/by-sa/2.5/",
        ),
        "CC-BY-SA-3.0" => (
            "CC BY-SA 3.0",
            "https://creativecommons.org/licenses/by-sa/3.0/",
        ),
        "CC-BY-SA-4.0" => (
            "CC BY-SA 4.0",
            "https://creativecommons.org/licenses/by-sa/4.0/",
        ),
        "GPL-2.0-or-later" => (
            "GNU GPL 2.0 or later",
            "https://www.gnu.org/licenses/old-licenses/gpl-2.0.html",
        ),
        "GPL-3.0-only" => ("GNU GPL 3.0", "https://www.gnu.org/licenses/gpl-3.0.html"),
        "GPL-3.0-or-later" => (
            "GNU GPL 3.0 or later",
            "https://www.gnu.org/licenses/gpl-3.0.html",
        ),
        _ => ("", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables(licence: Option<&str>, file: bool) -> StitchFontTables {
        StitchFontTables {
            name: "X".to_owned(),
            licence: licence.map(str::to_owned),
            has_licence_file: file,
            keywords: Vec::new(),
            scale_range: (1.0, 1.0),
            units_per_em: 100.0,
            mm_per_em: 26.0,
            letter_case: String::new(),
            glyphs: Vec::new(),
            space_advance: 0.2,
            kerning: Vec::new(),
        }
    }

    fn row(underlying: &str) -> ReviewRow {
        ReviewRow {
            underlying: underlying.to_owned(),
            ..ReviewRow::default()
        }
    }

    /// Criterion 173: both layers on the list pass; every exclusion of rule 2 has its reason.
    #[test]
    fn c173_both_layers_and_every_exclusion() {
        let ofl = tables(Some("SIL OFL 1.1"), true);
        let passed = gate(&ofl, Some(&row("none"))).unwrap();
        assert_eq!(passed.own.spdx, "OFL-1.1");
        assert_eq!(passed.underlying, None);
        let cases = [
            (
                tables(Some("CC-BY-NC-SA 4.0"), true),
                Some(row("none")),
                "licence not on the list (CC-BY-NC-SA 4.0)",
            ),
            (
                tables(Some("SIL OFL 1.1"), false),
                Some(row("none")),
                "no licence file",
            ),
            (tables(None, true), Some(row("none")), "no licence stated"),
            (ofl.clone(), None, "not reviewed yet"),
            (
                ofl.clone(),
                Some(row("freeware")),
                "underlying licence not on the list (freeware)",
            ),
            (
                ofl.clone(),
                Some(ReviewRow {
                    ink_stitch_only: true,
                    ..row("none")
                }),
                "permission granted to Ink/Stitch only",
            ),
            (
                ofl.clone(),
                Some(ReviewRow {
                    relabelled: true,
                    ..row("none")
                }),
                "OFL font relabelled CC-BY-SA",
            ),
            (
                ofl.clone(),
                Some(ReviewRow {
                    reserved_font_name: "Abc".to_owned(),
                    ..row("none")
                }),
                "Reserved Font Name (Abc)",
            ),
            (
                tables(Some("CC-BY-SA 4.0"), true),
                Some(row("none")),
                "credit missing in the review table",
            ),
        ];
        for (t, r, reason) in cases {
            assert_eq!(gate(&t, r.as_ref()).unwrap_err().to_string(), reason);
        }
        let credited = ReviewRow {
            credit: "By A".to_owned(),
            ..row("CC-BY-4.0")
        };
        let both = gate(&tables(Some("SCC-BY-SA 4.0"), true), Some(&credited)).unwrap();
        assert_eq!(
            (both.own.spdx, both.underlying.map(|l| l.spdx)),
            ("CC-BY-SA-4.0", Some("CC-BY-4.0"))
        );
    }

    /// Every licence on the list has a name for the catalogue.
    #[test]
    fn every_listed_licence_has_a_name() {
        for licence in FontLicence::all() {
            assert!(!licence_name(licence.spdx).0.is_empty(), "{}", licence.spdx);
        }
    }
}
