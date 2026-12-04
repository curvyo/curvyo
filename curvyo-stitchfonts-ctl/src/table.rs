//! The per-font table `licences.md` (`specs/0160-embroidery` criterion 173, `adrs.md` EM63):
//! every upstream folder with both licences, in or out, and the reason when out.

use std::fmt::Write as _;

/// One folder's row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The upstream folder.
    pub folder: String,
    /// `font.json`'s `font_license` as written, empty when none.
    pub licence: String,
    /// The reviewed underlying licence, empty when not reviewed.
    pub underlying: String,
    /// The reason it is out; `None` when it is in.
    pub out: Option<String>,
    /// Glyphs without a character or ligature, when converted.
    pub unmapped: Option<usize>,
    /// The largest rounding of an advance or kerning value in font units, when converted.
    pub rounding: Option<f64>,
}

/// `text` safe in a table cell, a dash for nothing.
fn cell(text: &str) -> String {
    let text = text.trim().replace('|', "\\|").replace(['\n', '\r'], " ");
    if text.is_empty() {
        "-".to_owned()
    } else {
        text
    }
}

/// The table of `rows`, sorted by folder.
#[must_use]
pub fn licences_md(rows: &[Row]) -> String {
    let mut sorted: Vec<&Row> = rows.iter().collect();
    sorted.sort_by(|a, b| a.folder.cmp(&b.folder));
    let inside = sorted.iter().filter(|r| r.out.is_none()).count();
    let mut out = String::from("# Licences\n\n");
    let _ = writeln!(
        out,
        "Every folder of the upstream repository, with its own and its underlying font's \
         licence (ADR 0099 rule 2). {inside} of {} folders are in the catalogue.\n",
        sorted.len()
    );
    out.push_str("| Folder | Licence | Underlying | In | Reason | Unmapped glyphs | Largest rounding (units) |\n");
    out.push_str("|---|---|---|---|---|---|---|\n");
    for row in sorted {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} |",
            cell(&row.folder),
            cell(&row.licence),
            cell(&row.underlying),
            if row.out.is_none() { "yes" } else { "no" },
            cell(row.out.as_deref().unwrap_or("")),
            row.unmapped
                .map_or_else(|| "-".to_owned(), |n| n.to_string()),
            row.rounding
                .map_or_else(|| "-".to_owned(), |r| format!("{r:.3}")),
        );
    }
    out
}

/// The folder names `licences_md` lists, in order (for the check).
#[must_use]
pub fn listed_folders(table: &str) -> Vec<String> {
    table
        .lines()
        .skip_while(|l| !l.starts_with("|---"))
        .skip(1)
        .filter_map(|l| l.strip_prefix("| "))
        .filter_map(|l| l.split(" | ").next())
        .map(str::to_owned)
        .collect()
}
