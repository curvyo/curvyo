//! One conversion run (`specs/0160-embroidery` criterion 171, `adrs.md` EM63): every upstream
//! folder through the gate, each passing one into its catalogue folder, then the index and
//! `licences.md`. No clock and no map order: the same input gives the same bytes.

use std::collections::BTreeMap;

use curvyo_library_core::{FontCatalogueEntry, MAX_CATALOGUE_FONT_BYTES, is_catalogue_path};
use curvyo_text_core::{FaceStore, STITCH_OUTLINE_MARKER, StitchFontTables, stitch_font_tables};
use serde::Serialize;

use crate::entry::{FontFacts, FontFiles, catalogue_entry, font_toml};
use crate::gate::{Licences, Reason, gate, licence_name};
use crate::mapping::{Mapped, font_spec};
use crate::review::{Review, ReviewRow};
use crate::specimen::{sample_lines, specimen_svg};
use crate::stitch_preview::{picture, png_bytes, sewn_runs};
use crate::table::{Row, licences_md};
use crate::ttf::{Names, write_ttf};

/// The index file's name.
pub const INDEX: &str = "curvyo-catalogue.json";
/// The per-font table's name.
pub const TABLE: &str = "licences.md";
/// The catalogue's name.
pub const CATALOGUE_NAME: &str = "Curvyo stitch fonts";

/// One upstream folder with the commit that last changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamFolder {
    /// The folder's name: the font's id.
    pub id: String,
    /// Its files, names relative to the folder.
    pub files: Vec<(String, Vec<u8>)>,
    /// The commit that last changed it.
    pub commit: String,
    /// That commit's time, Unix seconds.
    pub time: i64,
}

#[derive(Serialize)]
struct Index<'a> {
    catalogue_format: u32,
    name: &'a str,
    templates: [(); 0],
    fonts: &'a [FontCatalogueEntry],
}

/// A converted font: its files by path and its entry.
struct Converted {
    files: Vec<(String, Vec<u8>)>,
    entry: FontCatalogueEntry,
    mapped: Mapped,
}

/// The folder's licence file, the first by name.
fn licence_file(folder: &UpstreamFolder) -> Option<&[u8]> {
    folder
        .files
        .iter()
        .filter(|(name, _)| {
            let upper = name.to_ascii_uppercase();
            !name.contains('/')
                && ["LICENSE", "LICENCE", "COPYING"]
                    .iter()
                    .any(|s| upper == *s || upper.starts_with(&format!("{s}.")))
        })
        .min_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, bytes)| bytes.as_slice())
}

/// The outline font, specimen and stitch preview of the stitch font in `zip`.
fn pictures(
    zip: &[u8],
    tables: &StitchFontTables,
    names: Names,
    time: i64,
) -> Result<(Mapped, FontFiles), Reason> {
    let mut store = FaceStore::new();
    let stitch_key = store.add(zip.to_vec(), 0).map_err(|_| Reason::NotAFont)?;
    let stitch_face = store.get(&stitch_key).ok_or(Reason::NotAFont)?.clone();
    let mapped = font_spec(&stitch_face, tables, names, time).map_err(|_| Reason::TooComplex)?;
    let ttf = write_ttf(&mapped.spec).map_err(|_| Reason::TooComplex)?;
    let ttf_key = store.add(ttf.clone(), 0).map_err(|_| Reason::TooComplex)?;
    let ttf_face = store.get(&ttf_key).ok_or(Reason::TooComplex)?;
    // The characters of the glyphs' own names, one per glyph.
    let chars: Vec<char> = tables
        .glyphs
        .iter()
        .filter_map(|g| {
            let mut c = g.name.chars();
            c.next().filter(|_| c.next().is_none())
        })
        .collect();
    let lines = sample_lines(ttf_face, &tables.name, &chars);
    let specimen = specimen_svg(ttf_face, mapped.spec.units_per_em, &lines).into_bytes();
    let cap_mm = stitch_face.metrics().cap_height * tables.mm_per_em;
    let runs = sewn_runs(&stitch_face, &lines.1, cap_mm);
    let files = FontFiles {
        ttf,
        stitch: zip.to_vec(),
        specimen,
        stitch_preview: png_bytes(&picture(&runs)),
    };
    Ok((mapped, files))
}

/// Converts one folder that has its `tables` and passed the gate with `licences`.
fn convert_font(
    folder: &UpstreamFolder,
    zip: &[u8],
    tables: &StitchFontTables,
    (licences, row): (Licences, &ReviewRow),
    tool: &str,
) -> Result<Converted, Reason> {
    let (licence, licence_url) = licence_name(licences.own.spdx);
    let names = Names {
        family: tables.name.clone(),
        credit: row.credit.clone(),
        author: row.author.clone(),
        description: format!("{STITCH_OUTLINE_MARKER} {}", tables.name),
        licence: licence.to_owned(),
        licence_url: licence_url.to_owned(),
    };
    let (mapped, files) = pictures(zip, tables, names, folder.time)?;
    let limit = |b: &[u8]| u64::try_from(b.len()).unwrap_or(u64::MAX) > MAX_CATALOGUE_FONT_BYTES;
    if limit(&files.ttf) || limit(&files.stitch) {
        return Err(Reason::OverLimit);
    }
    let facts = FontFacts {
        id: &folder.id,
        name: &tables.name,
        author: &row.author,
        credit: &row.credit,
        tags: &tables.keywords,
        glyphs: tables.glyphs.len(),
        scale_range: tables.scale_range,
        licences,
    };
    let entry = catalogue_entry(&facts, &files);
    let dir = format!("fonts/{}", folder.id);
    let mut out = vec![
        (
            format!("{dir}/font.toml"),
            font_toml(&facts, &folder.commit, tool).into_bytes(),
        ),
        (format!("{dir}/specimen.svg"), files.specimen),
        (format!("{dir}/stitches.png"), files.stitch_preview),
        (format!("{dir}/{}.stitch.zip", folder.id), files.stitch),
        (format!("{dir}/{}.ttf", folder.id), files.ttf),
    ];
    if let Some(text) = licence_file(folder) {
        out.push((format!("{dir}/LICENSE"), text.to_vec()));
    }
    Ok(Converted {
        files: out,
        entry,
        mapped,
    })
}

/// One folder: its table row and, when it passes, its converted font.
fn folder_outcome(
    folder: &UpstreamFolder,
    review: &Review,
    tool: &str,
) -> (Row, Option<Converted>) {
    let row = review.get(&folder.id);
    let mut table_row = Row {
        folder: folder.id.clone(),
        licence: String::new(),
        underlying: row.map(|r| r.underlying.clone()).unwrap_or_default(),
        out: None,
        unmapped: None,
        rounding: None,
    };
    let result = (|| {
        if !is_catalogue_path(&format!("fonts/{}", folder.id)) {
            return Err(Reason::BadName);
        }
        let zip = curvyo_document_core::zip_entry::folder_zip(&folder.id, &folder.files)
            .ok_or(Reason::BadName)?;
        let tables = stitch_font_tables(&zip).map_err(|_| Reason::NotAFont)?;
        table_row.licence = tables.licence.clone().unwrap_or_default();
        let licences = gate(&tables, row)?;
        // invariant: the gate passes only a folder with a review row.
        let row = row.ok_or(Reason::NotReviewed)?;
        convert_font(folder, &zip, &tables, (licences, row), tool)
    })();
    match result {
        Ok(converted) => {
            table_row.unmapped = Some(converted.mapped.unmapped);
            table_row.rounding = Some(converted.mapped.max_rounding);
            (table_row, Some(converted))
        }
        Err(reason) => {
            table_row.out = Some(reason.to_string());
            (table_row, None)
        }
    }
}

/// The catalogue made from `folders` with the reviewed table `review`, by the converter at
/// ref `tool`: every output file by its path below the catalogue's root.
///
/// # Panics
/// Never: the index is plain data and always serialises.
#[must_use]
pub fn convert(
    folders: &[UpstreamFolder],
    review: &Review,
    tool: &str,
) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut rows = Vec::new();
    let mut entries = Vec::new();
    for folder in folders {
        let (row, converted) = folder_outcome(folder, review, tool);
        rows.push(row);
        if let Some(converted) = converted {
            files.extend(converted.files);
            entries.push(converted.entry);
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let index = Index {
        catalogue_format: 1,
        name: CATALOGUE_NAME,
        templates: [],
        fonts: &entries,
    };
    // invariant: the index is plain data and always serialises.
    #[allow(clippy::expect_used)]
    let mut json = serde_json::to_vec_pretty(&index).expect("index");
    json.push(b'\n');
    files.insert(INDEX.to_owned(), json);
    files.insert(TABLE.to_owned(), licences_md(&rows).into_bytes());
    files
}
