//! The palette types, the format 1 JSON record (read for the migration only) and the
//! active-palette choice file (`specs/0022-color-management` criteria 20, 21 and 46, ADR 54aq
//! decisions 1 to 3 and 7, ADR 1v1w decision 8).
//!
//! The format 1 record `palettes/<uuid>.json` (browser `curvyo.palettes/<id>`) holds
//! `{"format_version": 1, "id", "created", "modified", "name", "entries": [{"rgba"}]}` behind the
//! envelope of `curvyo-library-core`. The record is per user, never part of a document and carries
//! no `kind`. An unknown key is damage.

use curvyo_library_core::{EnvelopeError, is_record_id, open, pretty, record_id};
use serde::{Deserialize, Serialize};

use crate::colour_swatch::Swatch;

/// The record format this build writes and the newest it reads.
pub const PALETTE_FORMAT_VERSION: u64 = 1;
/// The largest store text read or written, bytes: a store file, a library entry, an imported file
/// (ADR 1v1w decision 2).
pub const MAX_PALETTE_TEXT_BYTES: usize = 256 * 1024;
/// The largest format 1 record text the migration reads, bytes (ADR 54aq decision 3).
pub const V1_MAX_TEXT_BYTES: usize = 4 * 1024;
/// The most entries of a format 1 record.
pub const V1_MAX_ENTRIES: usize = 20;
/// The most records read, in file-name order (ADR 54aq decision 3, Proposal).
pub const MAX_PALETTE_RECORDS: usize = 100;
/// The most entries a user palette holds (criteria 14, 49, ADR 1v1w decision 2).
pub const MAX_PALETTE_ENTRIES: usize = 512;
/// The most store files read per start, in file-name order (ADR 1v1w decision 6).
pub const MAX_STORE_FILES: usize = 200;
/// The longest palette name, in characters (criterion 15).
pub const MAX_PALETTE_NAME_CHARS: usize = 32;
/// The records' folder in the app data directory.
pub const PALETTES_DIR: &str = "palettes";
/// The choice file's name in the config directory.
pub const CHOICE_FILE: &str = "palette-choice.json";
/// The id the old choice file gave the built-in palette, which no longer exists: it reads as no
/// active palette (ADR 1v1w decision 7).
pub const BASIC_ID: &str = "basic";
/// What the choice file holds for "no palette is active".
pub const NONE_ACTIVE: &str = "none";

/// One entry of a palette: a colour, and what `.gpl` or a thread chart adds to it (ADR 1v1w).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry {
    /// The colour with its alpha.
    pub swatch: Swatch,
    /// The entry's name, 1 to 40 characters, none by default.
    pub name: Option<String>,
    /// The thread maker, 1 to 40 characters.
    pub maker: Option<String>,
    /// The thread code, 1 to 24 characters.
    pub code: Option<String>,
}

impl PaletteEntry {
    /// An entry that is a colour only.
    #[must_use]
    pub const fn plain(swatch: Swatch) -> Self {
        Self {
            swatch,
            name: None,
            maker: None,
            code: None,
        }
    }

    /// Whether two entries are one (ADR 1v1w decision 3): RGBA, maker and code agree; names do not
    /// count.
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        self.swatch == other.swatch && self.maker == other.maker && self.code == other.code
    }
}

impl From<Swatch> for PaletteEntry {
    fn from(swatch: Swatch) -> Self {
        Self::plain(swatch)
    }
}

/// One readable palette record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteRecord {
    /// The record id, a lowercase UUID v4 (the file name's stem).
    pub id: String,
    /// Unix milliseconds of creation (orders the chooser).
    pub created: u64,
    /// Unix milliseconds of the last edit (kept for the later merge).
    pub modified: u64,
    /// The name, 1 to 32 characters, trimmed.
    pub name: String,
    /// The entries in order.
    pub entries: Vec<PaletteEntry>,
}

/// Why a palette record text was not read (it is then skipped, counted and left on disk as it is).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PaletteReadError {
    /// Not a palette record of a format this build reads.
    #[error("Cannot be read")]
    Damaged,
    /// Written by a newer build.
    #[error("Needs a newer Curvyo")]
    Newer,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryJson {
    rgba: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteJson {
    format_version: u64,
    id: String,
    created: u64,
    modified: u64,
    name: String,
    entries: Vec<EntryJson>,
}

/// Whether `name` is a stored name: 1 to 32 characters, no leading or trailing space.
fn is_stored_name(name: &str) -> bool {
    let count = name.chars().count();
    (1..=MAX_PALETTE_NAME_CHARS).contains(&count) && name.trim() == name
}

/// Reads the record text of the file `file_name` (`<uuid>.json`).
///
/// # Errors
/// [`PaletteReadError::Newer`] for a newer `format_version`, else [`PaletteReadError::Damaged`]
/// for a text over the limit, not JSON, with an unknown key, a bad hex, a name out of range,
/// more than 20 entries or an id that differs from the file name.
pub fn read_palette(file_name: &str, text: &str) -> Result<PaletteRecord, PaletteReadError> {
    let (value, _) = open(
        text,
        V1_MAX_TEXT_BYTES,
        PALETTE_FORMAT_VERSION,
        PALETTE_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => PaletteReadError::Newer,
        EnvelopeError::TooLarge
        | EnvelopeError::NotJson
        | EnvelopeError::BadVersion
        | EnvelopeError::OtherFamily(_) => PaletteReadError::Damaged,
    })?;
    let json: PaletteJson = serde_json::from_value(value).map_err(|_| PaletteReadError::Damaged)?;
    if record_id(file_name) != Some(json.id.as_str())
        || !is_stored_name(&json.name)
        || json.entries.len() > V1_MAX_ENTRIES
    {
        return Err(PaletteReadError::Damaged);
    }
    let entries = json
        .entries
        .iter()
        .map(|entry| Swatch::from_hex(&entry.rgba).map(PaletteEntry::plain))
        .collect::<Option<Vec<_>>>()
        .ok_or(PaletteReadError::Damaged)?;
    Ok(PaletteRecord {
        id: json.id,
        created: json.created,
        modified: json.modified,
        name: json.name,
        entries,
    })
}

/// The canonical record text of `record` (read, write, read is the identity).
#[must_use]
pub fn write_palette(record: &PaletteRecord) -> String {
    pretty(&PaletteJson {
        format_version: PALETTE_FORMAT_VERSION,
        id: record.id.clone(),
        created: record.created,
        modified: record.modified,
        name: record.name.clone(),
        entries: record
            .entries
            .iter()
            .map(|entry| EntryJson {
                rgba: entry.swatch.hex(),
            })
            .collect(),
    })
}

/// Whether `id` names a palette record (a lowercase UUID v4).
#[must_use]
pub fn is_palette_id(id: &str) -> bool {
    is_record_id(id)
}

/// How a stored choice file read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceLoad {
    /// Read: the active palette's id.
    Read(String),
    /// Damaged: "Basic" is active, the next pick replaces the file.
    Damaged,
    /// Written by a newer build: "Basic" for this run, the file is never written this run.
    Newer,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChoiceJson {
    format_version: u64,
    active: String,
}

/// Reads the choice file text.
#[must_use]
pub fn read_choice(text: &str) -> ChoiceLoad {
    let value = match open(text, 1024, PALETTE_FORMAT_VERSION, PALETTE_FORMAT_VERSION) {
        Ok((value, _)) => value,
        Err(EnvelopeError::Newer) => return ChoiceLoad::Newer,
        Err(_) => return ChoiceLoad::Damaged,
    };
    match serde_json::from_value::<ChoiceJson>(value) {
        Ok(json)
            if json.active == BASIC_ID
                || json.active == NONE_ACTIVE
                || is_palette_id(&json.active) =>
        {
            ChoiceLoad::Read(json.active)
        }
        _ => ChoiceLoad::Damaged,
    }
}

/// The canonical text of the choice file for the palette `active` (`None`: no palette is active).
#[must_use]
pub fn write_choice(active: Option<&str>) -> String {
    pretty(&ChoiceJson {
        format_version: PALETTE_FORMAT_VERSION,
        active: active.unwrap_or(NONE_ACTIVE).to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::Color;

    const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

    fn record(name: &str, entries: usize) -> PaletteRecord {
        PaletteRecord {
            id: ID.to_owned(),
            created: 1,
            modified: 2,
            name: name.to_owned(),
            entries: (0..entries)
                .map(|n| {
                    PaletteEntry::plain(Swatch {
                        color: Color {
                            r: u8::try_from(n).unwrap(),
                            g: 0,
                            b: 0,
                        },
                        alpha: 255,
                    })
                })
                .collect(),
        }
    }

    fn file() -> String {
        format!("{ID}.json")
    }

    #[test]
    fn a_record_reads_back_as_written() {
        let text = write_palette(&record("Workshop", 3));
        assert_eq!(read_palette(&file(), &text), Ok(record("Workshop", 3)));
        assert_eq!(write_palette(&read_palette(&file(), &text).unwrap()), text);
    }

    #[test]
    fn damage_and_newer_are_told_apart() {
        let good = write_palette(&record("Workshop", 1));
        for bad in [
            good.replace("\"name\": \"Workshop\"", "\"name\": \" Workshop\""),
            good.replace("\"name\": \"Workshop\"", "\"name\": \"\""),
            good.replace("#000000FF", "#00000"),
            good.replace("\"entries\"", "\"kind\": \"x\",\n  \"entries\""),
            "{".to_owned(),
            write_palette(&record(&"x".repeat(33), 0)),
            write_palette(&record("Big", 21)),
            format!("{good}{}", " ".repeat(5000)),
        ] {
            assert_eq!(
                read_palette(&file(), &bad),
                Err(PaletteReadError::Damaged),
                "{bad}"
            );
        }
        let other = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c.json";
        assert_eq!(read_palette(other, &good), Err(PaletteReadError::Damaged));
        assert_eq!(
            read_palette(
                &file(),
                &good.replace("\"format_version\": 1", "\"format_version\": 2")
            ),
            Err(PaletteReadError::Newer)
        );
    }

    #[test]
    fn duplicates_and_twenty_entries_are_kept() {
        let mut twenty = record("Full", 20);
        twenty.entries[3] = twenty.entries[2].clone();
        let text = write_palette(&twenty);
        assert_eq!(read_palette(&file(), &text), Ok(twenty));
    }

    #[test]
    fn the_choice_file_reads_damaged_and_newer() {
        assert_eq!(
            read_choice(&write_choice(Some(BASIC_ID))),
            ChoiceLoad::Read("basic".into())
        );
        assert_eq!(
            read_choice(&write_choice(Some(ID))),
            ChoiceLoad::Read(ID.into())
        );
        assert_eq!(read_choice("nope"), ChoiceLoad::Damaged);
        assert_eq!(
            read_choice("{\"format_version\":1,\"active\":\"../x\"}"),
            ChoiceLoad::Damaged
        );
        assert_eq!(
            read_choice("{\"format_version\":2,\"active\":\"basic\"}"),
            ChoiceLoad::Newer
        );
    }
}
