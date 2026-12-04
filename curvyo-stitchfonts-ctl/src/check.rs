//! The checks of a written catalogue (`specs/0160-embroidery` criterion 173, `adrs.md` EM63):
//! every entry's files as indexed, every licence on ADR 0099's list, the size limits, the
//! review's underlying licence, and `licences.md` naming every upstream folder once.

use std::collections::{BTreeMap, BTreeSet};

use curvyo_library_core::{
    Catalogue, FontCatalogueEntry, FontLicence, MAX_PICTURE_BYTES, sha256_hex,
};

use crate::convert::{INDEX, TABLE};
use crate::review::Review;
use crate::table::listed_folders;

/// The problems of one entry's files.
fn file_problems(entry: &FontCatalogueEntry, files: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let id = entry.id();
    let expected = [
        (
            format!("{id}.ttf"),
            Some(entry.ttf_size),
            &entry.ttf_sha256,
            None,
        ),
        (
            format!("{id}.stitch.zip"),
            Some(entry.stitch_size),
            &entry.stitch_sha256,
            None,
        ),
        (
            "specimen.svg".to_owned(),
            None,
            &entry.specimen_sha256,
            Some(MAX_PICTURE_BYTES),
        ),
        (
            "stitches.png".to_owned(),
            None,
            &entry.stitch_preview_sha256,
            Some(MAX_PICTURE_BYTES),
        ),
    ];
    let mut problems = Vec::new();
    for (name, size, hash, limit) in expected {
        let path = format!("{}/{name}", entry.path);
        let Some(bytes) = files.get(&path) else {
            problems.push(format!("{path}: missing"));
            continue;
        };
        let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if size.is_some_and(|s| s != len) || &sha256_hex(bytes) != hash {
            problems.push(format!("{path}: size or SHA-256 differs from the index"));
        }
        if limit.is_some_and(|l| len > l) {
            problems.push(format!("{path}: over its limit"));
        }
    }
    problems
}

/// The problems of one entry's licences against the list and the review.
fn licence_problems(entry: &FontCatalogueEntry, review: &Review) -> Vec<String> {
    let mut problems = Vec::new();
    let own = entry.licence.as_ref().map_or("", |l| l.spdx.as_str());
    if FontLicence::by_spdx(own).is_none() {
        problems.push(format!(
            "{}: licence {own:?} is not on the list",
            entry.path
        ));
    }
    let underlying = entry.underlying_licence.as_ref().map(|l| l.spdx.as_str());
    if let Some(id) = underlying
        && FontLicence::by_spdx(id).is_none()
    {
        problems.push(format!(
            "{}: underlying licence {id:?} is not on the list",
            entry.path
        ));
    }
    match review.get(entry.id()) {
        None => problems.push(format!("{}: not in the review table", entry.path)),
        Some(row) if row.underlying.trim() != underlying.unwrap_or("none") => {
            problems.push(format!(
                "{}: underlying licence differs from the review",
                entry.path
            ));
        }
        Some(_) => {}
    }
    problems
}

/// The problems of the catalogue `files` (paths below its root) with the review `review` and
/// the upstream folder names `upstream` (`None`: not checked); empty when it passes.
#[must_use]
pub fn check(
    files: &BTreeMap<String, Vec<u8>>,
    review: &Review,
    upstream: Option<&[String]>,
) -> Vec<String> {
    let Some(index) = files.get(INDEX) else {
        return vec![format!("{INDEX}: missing")];
    };
    let catalogue = match Catalogue::parse(index) {
        Ok(c) => c,
        Err(e) => return vec![format!("{INDEX}: {e}")],
    };
    let mut problems = Vec::new();
    if catalogue.skipped > 0 {
        problems.push(format!(
            "{INDEX}: {} entries break a rule",
            catalogue.skipped
        ));
    }
    for entry in &catalogue.fonts {
        problems.extend(file_problems(entry, files));
        problems.extend(licence_problems(entry, review));
    }
    let table = files
        .get(TABLE)
        .map(|t| String::from_utf8_lossy(t).into_owned());
    let listed = table.as_deref().map(listed_folders).unwrap_or_default();
    let unique: BTreeSet<&String> = listed.iter().collect();
    if unique.len() != listed.len() {
        problems.push(format!("{TABLE}: a folder is listed twice"));
    }
    if let Some(upstream) = upstream {
        let wanted: BTreeSet<&String> = upstream.iter().collect();
        if wanted != unique {
            problems.push(format!("{TABLE}: does not list every upstream folder once"));
        }
    }
    for entry in &catalogue.fonts {
        if !listed.iter().any(|f| f == entry.id()) {
            problems.push(format!("{TABLE}: {} has no row", entry.id()));
        }
    }
    problems
}
