//! The one list of font licences Curvyo accepts, for shipped fonts as for added ones, with
//! upstream metadata's spellings of them (ADR 0099 decision 1, `specs/0160-embroidery` EM61).

/// One accepted font licence and what it asks of Curvyo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontLicence {
    /// The SPDX id (or a `LicenseRef-` id for a notice SPDX does not list).
    pub spdx: &'static str,
    /// The licence asks for the author's credit (the CC BY variants).
    pub credit: bool,
    /// Copies pass the licence on (CC BY-SA, GPL).
    pub share_alike: bool,
    /// One of the template fonts' licences of `specs/0138-template-library`.
    pub template: bool,
}

const fn entry(spdx: &'static str, credit: bool, share_alike: bool, template: bool) -> FontLicence {
    FontLicence {
        spdx,
        credit,
        share_alike,
        template,
    }
}

/// ADR 0099's accept list. Anything not on it (NC, ND, freeware notes, permissions granted to
/// another project only, an unknown text) is refused.
const LIST: [FontLicence; 22] = [
    entry("OFL-1.1", false, false, true),
    entry("OFL-1.1-RFN", false, false, true),
    entry("OFL-1.1-no-RFN", false, false, false),
    entry("Apache-2.0", false, false, true),
    entry("MIT", false, false, true),
    entry("BSD-2-Clause", false, false, false),
    entry("BSD-3-Clause", false, false, false),
    entry("Zlib", false, false, false),
    entry("Ubuntu-font-1.0", false, false, true),
    entry("Bitstream-Vera", false, false, false),
    entry("CC0-1.0", false, false, true),
    entry("Unlicense", false, false, true),
    entry("LicenseRef-public-domain", false, false, false),
    entry("LicenseRef-Hershey", false, false, false),
    entry("CC-BY-3.0", true, false, false),
    entry("CC-BY-4.0", true, false, false),
    entry("CC-BY-SA-2.5", true, true, false),
    entry("CC-BY-SA-3.0", true, true, false),
    entry("CC-BY-SA-4.0", true, true, false),
    entry("GPL-2.0-or-later", false, true, false),
    entry("GPL-3.0-only", false, true, false),
    entry("GPL-3.0-or-later", false, true, false),
];

/// Upstream spellings (folded by [`fold`]) and the SPDX id they mean: `font.json`'s
/// `font_license` is free text with typos, and `font.toml` records name the Hershey notice
/// `Hershey`.
const ALIASES: [(&str, &str); 11] = [
    ("silofl11", "OFL-1.1"),
    ("silopenfontlicense11", "OFL-1.1"),
    ("silopenfontlicensev11", "OFL-1.1"),
    ("openfontlicense11", "OFL-1.1"),
    ("sccbysa40", "CC-BY-SA-4.0"),
    ("publicdomain", "LicenseRef-public-domain"),
    ("mublicdomain", "LicenseRef-public-domain"),
    ("hershey", "LicenseRef-Hershey"),
    ("cc0", "CC0-1.0"),
    ("apache20", "Apache-2.0"),
    ("apachelicense20", "Apache-2.0"),
];

/// The GPL font exception an SPDX expression may carry; the licence is the same without it.
const FONT_EXCEPTION: &str = " WITH Font-exception-2.0";

/// Lower-case letters and digits only: "SIL OFL 1.1" and "sil-ofl-1.1" fold alike.
fn fold(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

impl FontLicence {
    /// Every accepted licence.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &LIST
    }

    /// The accepted licence of the SPDX id `id` (a record's id, with or without the GPL font
    /// exception; the record id `Hershey` is the Hershey notice); `None` when it is not on the
    /// list.
    #[must_use]
    pub fn by_spdx(id: &str) -> Option<&'static Self> {
        let id = id.trim();
        let id = id.strip_suffix(FONT_EXCEPTION).unwrap_or(id);
        let id = if id == "Hershey" {
            "LicenseRef-Hershey"
        } else {
            id
        };
        LIST.iter().find(|licence| licence.spdx == id)
    }

    /// The accepted licence an upstream free-text licence name means (`font.json`'s
    /// `font_license`): an SPDX id in any case and spacing, or one of the known spellings;
    /// `None` for anything else.
    #[must_use]
    pub fn from_upstream(text: &str) -> Option<&'static Self> {
        let text = text.trim();
        let text = text.strip_suffix(FONT_EXCEPTION).unwrap_or(text);
        let folded = fold(text);
        if folded.is_empty() {
            return None;
        }
        LIST.iter()
            .find(|licence| fold(licence.spdx) == folded)
            .or_else(|| {
                ALIASES
                    .iter()
                    .find(|(alias, _)| *alias == folded)
                    .and_then(|(_, spdx)| Self::by_spdx(spdx))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::FontLicence;

    #[test]
    fn the_template_flag_marks_exactly_the_seven_template_ids() {
        let template: Vec<&str> = FontLicence::all()
            .iter()
            .filter(|l| l.template)
            .map(|l| l.spdx)
            .collect();
        assert_eq!(
            template,
            [
                "OFL-1.1",
                "OFL-1.1-RFN",
                "Apache-2.0",
                "MIT",
                "Ubuntu-font-1.0",
                "CC0-1.0",
                "Unlicense"
            ]
        );
    }

    #[test]
    fn every_listed_id_passes_with_its_flags() {
        for id in [
            "OFL-1.1",
            "Apache-2.0",
            "BSD-3-Clause",
            "Zlib",
            "Bitstream-Vera",
            "LicenseRef-public-domain",
            "LicenseRef-Hershey",
        ] {
            let licence = FontLicence::by_spdx(id).unwrap();
            assert!(!licence.credit && !licence.share_alike, "{id}");
        }
        for id in ["CC-BY-3.0", "CC-BY-4.0"] {
            let licence = FontLicence::by_spdx(id).unwrap();
            assert!(licence.credit && !licence.share_alike, "{id}");
        }
        for id in ["CC-BY-SA-2.5", "CC-BY-SA-3.0", "CC-BY-SA-4.0"] {
            let licence = FontLicence::by_spdx(id).unwrap();
            assert!(licence.credit && licence.share_alike, "{id}");
        }
        for id in [
            "GPL-2.0-or-later",
            "GPL-3.0-only",
            "GPL-3.0-or-later WITH Font-exception-2.0",
        ] {
            assert!(FontLicence::by_spdx(id).unwrap().share_alike, "{id}");
        }
    }

    #[test]
    fn non_commercial_no_derivatives_freeware_and_unknown_are_refused() {
        for text in [
            "CC-BY-NC-SA-4.0",
            "CC-BY-ND-4.0",
            "CC BY-NC 4.0",
            "Freeware, free for personal and commercial use",
            "Mystery-Licence",
            "",
        ] {
            assert_eq!(FontLicence::by_spdx(text), None, "{text}");
            assert_eq!(FontLicence::from_upstream(text), None, "{text}");
        }
    }

    #[test]
    fn upstream_spellings_map_to_spdx_ids() {
        let id = |text: &str| FontLicence::from_upstream(text).map(|l| l.spdx);
        assert_eq!(id("SIL OFL 1.1"), Some("OFL-1.1"));
        assert_eq!(id("SIL Open Font License v1.1"), Some("OFL-1.1"));
        assert_eq!(id("SCC-BY-SA 4.0"), Some("CC-BY-SA-4.0"));
        assert_eq!(id("CC-BY-SA 4.0"), Some("CC-BY-SA-4.0"));
        assert_eq!(id("CC-BY-SA 2.5"), Some("CC-BY-SA-2.5"));
        assert_eq!(id("Mublic Domain"), Some("LicenseRef-public-domain"));
        assert_eq!(id("public domain"), Some("LicenseRef-public-domain"));
        assert_eq!(id("Hershey"), Some("LicenseRef-Hershey"));
        assert_eq!(
            FontLicence::by_spdx("Hershey").map(|l| l.spdx),
            Some("LicenseRef-Hershey")
        );
    }
}
