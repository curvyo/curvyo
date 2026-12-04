//! The reviewed table `review/underlying.toml` (`specs/0160-embroidery` criterion 173, `adrs.md`
//! EM63): per upstream folder, the underlying font's licence and the exclusions a person found in
//! its licence file's prose, plus the author and credit `font.json` does not state.

use std::collections::BTreeMap;

use serde::Deserialize;

/// One folder's reviewed row.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewRow {
    /// The underlying font's licence: an SPDX id, `none` (the font is drawn from scratch) or
    /// `freeware` (no explicit right to modify and redistribute).
    pub underlying: String,
    /// The Reserved Font Name of an OFL font whose name uses one; empty when none.
    #[serde(default)]
    pub reserved_font_name: String,
    /// An OFL font that upstream relabels CC-BY-SA.
    #[serde(default)]
    pub relabelled: bool,
    /// A permission granted to Ink/Stitch alone.
    #[serde(default)]
    pub ink_stitch_only: bool,
    /// The author (Proposal: `font.json` states none).
    #[serde(default)]
    pub author: String,
    /// The credit text a CC BY licence asks for (Proposal).
    #[serde(default)]
    pub credit: String,
    /// The reviewer's note.
    #[serde(default)]
    pub note: String,
}

/// The rows by folder name.
pub type Review = BTreeMap<String, ReviewRow>;

/// Why the table cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("review/underlying.toml cannot be read: {0}")]
pub struct ReviewError(String);

/// Reads the table: one TOML table per folder name.
///
/// # Errors
/// [`ReviewError`] for text that is not such a table.
pub fn read_review(text: &str) -> Result<Review, ReviewError> {
    toml::from_str(text).map_err(|e| ReviewError(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_read_by_folder_with_defaults() {
        let review = read_review(
            "[abc]\nunderlying = \"OFL-1.1\"\nreserved_font_name = \"Abc\"\n\n[xyz]\nunderlying = \"none\"\n",
        )
        .unwrap();
        assert_eq!(review["abc"].reserved_font_name, "Abc");
        assert!(!review["xyz"].relabelled);
        assert!(read_review("[abc]\nunknown = 1\nunderlying = \"none\"").is_err());
    }
}
