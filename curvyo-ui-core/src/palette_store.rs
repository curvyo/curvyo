//! The palette store text and the migration of the format 1 records
//! (`specs/0022-color-management` criteria 43 to 46, ADR 1v1w decisions 1, 3, 8).
//!
//! The store text is the export text of `palette_gpl` plus one `# curvyo: palette` identity line.
//! The reader is strict: it accepts exactly what the writer writes (it reads the structure, then
//! compares the rewritten text with the text), so read, write, read is the identity. A text that
//! GIMP resaved lost its `# curvyo:` lines and is damage here; as an import it is a plain palette.

use std::collections::HashSet;

use curvyo_library_core::{
    LibraryWrite, MergeReason, RecordMerge, is_record_id, merge_record, record_id,
};

use crate::colour_swatch::Swatch;
use crate::palette_gpl::{
    MAX_CODE_CHARS, MAX_ENTRY_NAME_CHARS, MAX_MAKER_CHARS, colour_line, entry_line, flatten, hex6,
    write_text,
};
use crate::palette_record::{
    MAX_PALETTE_NAME_CHARS, MAX_PALETTE_TEXT_BYTES, PaletteEntry, PaletteReadError, PaletteRecord,
    read_palette,
};

/// The store format this build writes and the newest it reads (format 1 is the JSON record).
pub const STORE_FORMAT_VERSION: u64 = 2;
/// The most entries of a user palette (ADR 1v1w decision 2).
pub const MAX_STORE_ENTRIES: usize = crate::palette_record::MAX_PALETTE_ENTRIES;

fn identity_line(record: &PaletteRecord) -> String {
    format!(
        "# curvyo: palette format_version={STORE_FORMAT_VERSION} id={} created={} modified={}",
        record.id, record.created, record.modified
    )
}

/// The canonical store text of `record` (read, write, read is the identity).
#[must_use]
pub fn write_store(record: &PaletteRecord) -> String {
    write_text(&record.name, Some(&identity_line(record)), &record.entries).text
}

/// The `format_version` a text names in its identity line, read from its first bytes so a newer
/// text over the size limit is still newer (ADR 54aq decision 8).
fn sniff_version(text: &str) -> Option<u64> {
    let head = text.get(..text.len().min(2048)).unwrap_or(text);
    let line = head
        .lines()
        .find(|line| line.starts_with("# curvyo: palette "))?;
    let value = line
        .split(' ')
        .find_map(|part| part.strip_prefix("format_version="))?;
    value.parse().ok()
}

fn is_text(value: &str, max: usize) -> bool {
    let count = value.chars().count();
    (1..=max).contains(&count) && value.trim() == value && !value.chars().any(char::is_control)
}

/// Reads the store text of the file `file_name` (`<uuid>.gpl`) with at most `max_entries` entries.
///
/// # Errors
/// [`PaletteReadError::Newer`] for a newer `format_version`, else [`PaletteReadError::Damaged`]:
/// a text over the cap, anything the writer would not write, an id that differs from the file
/// name, a value out of range or more entries than the limit.
pub fn read_store(
    file_name: &str,
    text: &str,
    max_entries: usize,
) -> Result<PaletteRecord, PaletteReadError> {
    if sniff_version(text).is_some_and(|version| version > STORE_FORMAT_VERSION) {
        return Err(PaletteReadError::Newer);
    }
    if text.len() > MAX_PALETTE_TEXT_BYTES {
        return Err(PaletteReadError::Damaged);
    }
    let record = parse(store_id(file_name), text, max_entries).ok_or(PaletteReadError::Damaged)?;
    // Exactly what the writer writes: nothing else is accepted.
    if write_store(&record) == text {
        Ok(record)
    } else {
        Err(PaletteReadError::Damaged)
    }
}

/// The most bytes of a palette copy in a project file (ADR pbzb decision 2).
pub const MAX_COPY_BYTES: usize = curvyo_document_core::MAX_PALETTE_COPY_BYTES;
/// The most entries of a palette copy and of a provided palette (ADR r5pn).
pub const MAX_COPY_ENTRIES: usize = 1024;

/// Reads the project copy `text` of the palette `id` (a UUID or `<extension id>/<palette id>`),
/// as [`read_store`] reads a file but at the copy limits.
///
/// # Errors
/// As [`read_store`].
pub fn read_copy(id: &str, text: &str) -> Result<PaletteRecord, PaletteReadError> {
    if sniff_version(text).is_some_and(|version| version > STORE_FORMAT_VERSION) {
        return Err(PaletteReadError::Newer);
    }
    if text.len() > MAX_COPY_BYTES {
        return Err(PaletteReadError::Damaged);
    }
    let record = parse(Some(id), text, MAX_COPY_ENTRIES).ok_or(PaletteReadError::Damaged)?;
    if write_store(&record) == text {
        Ok(record)
    } else {
        Err(PaletteReadError::Damaged)
    }
}

fn parse(expected_id: Option<&str>, text: &str, max_entries: usize) -> Option<PaletteRecord> {
    let mut lines = text.strip_suffix('\n')?.split('\n');
    if lines.next()? != "GIMP Palette" {
        return None;
    }
    let name = lines.next()?.strip_prefix("Name: ")?;
    if !is_text(name, MAX_PALETTE_NAME_CHARS) || lines.next()? != "Columns: 10" {
        return None;
    }
    let mut parts = lines.next()?.strip_prefix("# curvyo: palette ")?.split(' ');
    let version = parts.next()?.strip_prefix("format_version=")?;
    let id = parts.next()?.strip_prefix("id=")?;
    let created = parts.next()?.strip_prefix("created=")?;
    let modified = parts.next()?.strip_prefix("modified=")?;
    if parts.next().is_some()
        || version != STORE_FORMAT_VERSION.to_string()
        || expected_id != Some(id)
        || lines.next()? != "#"
    {
        return None;
    }
    let mut entries: Vec<PaletteEntry> = Vec::new();
    let mut held = None;
    for line in lines {
        if let Some(entry) = entry_line(line) {
            if held.replace(entry).is_some() {
                return None;
            }
            continue;
        }
        let (color, column) = colour_line(line)?;
        entries.push(entry_of(color, column, held.take())?);
        if entries.len() > max_entries {
            return None;
        }
    }
    if held.is_some() {
        return None;
    }
    Some(PaletteRecord {
        id: id.to_owned(),
        created: created.parse().ok()?,
        modified: modified.parse().ok()?,
        name: name.to_owned(),
        entries,
    })
}

/// The entry of a colour line and the entry line before it; `None` when they disagree.
fn entry_of(
    color: curvyo_document_core::Color,
    column: &str,
    held: Option<crate::palette_gpl::EntryLine>,
) -> Option<PaletteEntry> {
    let line = held.unwrap_or_default();
    let swatch = match line.rgba {
        Some(rgba) if rgba.alpha < 255 && flatten(rgba) == color => rgba,
        Some(_) => return None,
        None => Swatch { color, alpha: 255 },
    };
    for (value, max) in [(&line.maker, MAX_MAKER_CHARS), (&line.code, MAX_CODE_CHARS)] {
        if value.as_deref().is_some_and(|v| !is_text(v, max)) {
            return None;
        }
    }
    let name = if column.eq_ignore_ascii_case(&hex6(swatch.color)) {
        None
    } else {
        Some(column.to_owned())
    };
    if name
        .as_deref()
        .is_some_and(|n| !is_text(n, MAX_ENTRY_NAME_CHARS))
    {
        return None;
    }
    Some(PaletteEntry {
        swatch,
        name,
        maker: line.maker,
        code: line.code,
    })
}

/// The store files the format 1 records of a data directory become (criterion 46).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Migration {
    /// One write per record that had no `.gpl` yet.
    pub writes: Vec<LibraryWrite>,
    /// Format 1 records that could not be read (damaged or newer): they are not migrated.
    pub unreadable: usize,
}

/// Makes a store file of every readable format 1 record `(file name, text)` that has no store file
/// among `existing_ids` yet, same id, `created`, `modified`, name, entries, order and alpha. The
/// JSON files are never written.
#[must_use]
pub fn migrate<S: std::hash::BuildHasher>(
    legacy: &[(String, String)],
    existing_ids: &HashSet<String, S>,
) -> Migration {
    let mut migration = Migration::default();
    let mut named: Vec<&(String, String)> = legacy
        .iter()
        .filter(|(name, _)| record_id(name).is_some())
        .collect();
    named.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, text) in named {
        match read_palette(name, text) {
            Ok(record) if existing_ids.contains(&record.id) => {}
            Ok(record) => migration.writes.push(LibraryWrite::Write {
                id: record.id.clone(),
                text: write_store(&record),
            }),
            Err(PaletteReadError::Damaged | PaletteReadError::Newer) => migration.unreadable += 1,
        }
    }
    migration
}

/// The id a store file name `<uuid>.gpl` carries; `None` for any other name, which is ignored.
#[must_use]
pub fn store_id(file_name: &str) -> Option<&str> {
    file_name.strip_suffix(".gpl").filter(|id| is_record_id(id))
}

/// The file name of the store file `id`.
#[must_use]
pub fn store_file_name(id: &str) -> String {
    format!("{id}.gpl")
}

/// The merge of an incoming palette store text against the local text of the same id (ADR 09q8
/// decision 3): both read with the store reader (the identity `id` must be the key), the newest
/// `modified` wins, equal `modified` by the bytewise-greater text, so every device picks the same
/// winner; a newer or damaged text is skipped and kept untouched.
#[must_use]
pub fn merge_palette_record(id: &str, incoming: &str, local: Option<&str>) -> RecordMerge {
    let name = store_file_name(id);
    let read = |text: &str| match read_store(&name, text, MAX_STORE_ENTRIES) {
        Ok(record) => Ok(record.modified),
        Err(PaletteReadError::Newer) => Err(MergeReason::Newer),
        Err(PaletteReadError::Damaged) => Err(MergeReason::Damaged),
    };
    merge_record(
        incoming,
        read(incoming),
        local.map(|local| (local, read(local))),
    )
}
