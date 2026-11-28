//! The text of one generator preset record (ADR 0105 decisions 1, 3 and 6,
//! `specs/0151-generator-ui-polish` criteria 19, 24 and 27): read, write and merge.
//!
//! `generator-presets/<uuid>.json` (browser `curvyo.generator-presets/<id>`) holds
//! `{"format_version": 1, "id", "generator": "<extension>/<kind>", "name", "modified", "params"}`
//! behind the shared envelope of `curvyo-laser-core` (ADR 0055 §7). The record is per user and
//! never part of a document.

use curvyo_extension_core::StoredParams;
use curvyo_laser_core::{
    EnvelopeError, RecordMerge, decide_record_merge, is_record_id, open_record, pretty_record,
    record_id,
};
use serde::{Deserialize, Serialize};

/// The record format this build writes and the newest it reads.
pub const PRESET_FORMAT_VERSION: u64 = 1;
/// The largest record text read or written (ADR 0105 decision 1, Proposal): a QR's 8 KiB text
/// escapes to about 48 KiB of JSON.
pub const MAX_PRESET_TEXT_BYTES: usize = 64 * 1024;
/// The most preset records listed and kept (ADR 0105 decision 1, Proposal).
pub const MAX_PRESETS: usize = 1000;
/// The longest preset name, in characters (criterion 19).
pub const MAX_PRESET_NAME_CHARS: usize = 60;
/// The records' folder in the app data directory.
pub const PRESETS_DIR: &str = "generator-presets";

/// One readable preset.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    /// The record id, a lowercase UUID v4 (the file name's stem).
    pub id: String,
    /// The generator kind, `<extension>/<kind>`.
    pub generator: String,
    /// The maker's name, 1 to 60 characters.
    pub name: String,
    /// Unix milliseconds of the last save, rename or update (passed in; the merge orders by it).
    pub modified: u64,
    /// The stored values (ADR 0105 decision 2): no outline, content only when kept.
    pub params: StoredParams,
}

/// Why a preset record text was not read (it is then kept and listed disabled, never rewritten).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PresetReadError {
    /// Not a preset record of a format this build reads.
    #[error("Cannot be read")]
    Damaged,
    /// Written by a newer build.
    #[error("Needs a newer Curvyo")]
    Newer,
}

#[derive(Serialize, Deserialize)]
struct PresetJson {
    format_version: u64,
    id: String,
    generator: String,
    name: String,
    modified: u64,
    params: StoredParams,
}

/// Whether `generator` has the shape `<extension>/<kind>`.
fn is_kind_id(generator: &str) -> bool {
    generator
        .split_once('/')
        .is_some_and(|(extension, kind)| !extension.is_empty() && !kind.is_empty())
}

/// Whether `name` is a stored name: 1 to 60 characters, no leading or trailing space.
fn is_stored_name(name: &str) -> bool {
    let count = name.chars().count();
    (1..=MAX_PRESET_NAME_CHARS).contains(&count) && name.trim() == name
}

/// Reads the record text of the file `file_name` (`<uuid>.json`).
///
/// # Errors
/// [`PresetReadError::Newer`] for a newer `format_version`, else [`PresetReadError::Damaged`]
/// for a text over the limit, not JSON, without the record's fields or of another id.
pub fn read_preset(file_name: &str, text: &str) -> Result<Preset, PresetReadError> {
    let (value, _) = open_record(
        text,
        MAX_PRESET_TEXT_BYTES,
        PRESET_FORMAT_VERSION,
        PRESET_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => PresetReadError::Newer,
        EnvelopeError::TooLarge | EnvelopeError::NotJson | EnvelopeError::BadVersion => {
            PresetReadError::Damaged
        }
    })?;
    let json: PresetJson = serde_json::from_value(value).map_err(|_| PresetReadError::Damaged)?;
    if record_id(file_name) != Some(json.id.as_str())
        || !is_kind_id(&json.generator)
        || !is_stored_name(&json.name)
    {
        return Err(PresetReadError::Damaged);
    }
    Ok(Preset {
        id: json.id,
        generator: json.generator,
        name: json.name,
        modified: json.modified,
        params: json.params,
    })
}

/// The canonical record text of `preset` (read, write, read is the identity).
#[must_use]
pub fn write_preset(preset: &Preset) -> String {
    pretty_record(&PresetJson {
        format_version: PRESET_FORMAT_VERSION,
        id: preset.id.clone(),
        generator: preset.generator.clone(),
        name: preset.name.clone(),
        modified: preset.modified,
        params: preset.params.clone(),
    })
}

/// Whether `id` names a preset record.
#[must_use]
pub fn is_preset_id(id: &str) -> bool {
    is_record_id(id)
}

/// The `generator` a record text names, also of a text this build cannot read otherwise (a
/// newer format keeps the field), for the disabled row's place in the Library.
#[must_use]
pub fn generator_of(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let generator = value.get("generator")?.as_str()?;
    is_kind_id(generator).then(|| generator.to_owned())
}

/// The `name` a record text names, also of an unreadable one, for its row and notices.
#[must_use]
pub fn name_of(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    value
        .get("name")?
        .as_str()
        .filter(|name| is_stored_name(name))
        .map(str::to_owned)
}

/// Merges the incoming preset record `incoming` against `local`, the record `id` holds here
/// (ADR 0105 decision 6): the envelope gate, then the newest `modified` wins, equal `modified`
/// by the bytewise-greater text, so every device picks the same winner (ADR 0062 decision 5).
#[must_use]
pub fn merge_preset_record(id: &str, incoming: &str, local: Option<&str>) -> RecordMerge {
    use curvyo_laser_core::MergeReason;
    let name = curvyo_laser_core::record_file_name(id);
    let incoming_modified = match read_preset(&name, incoming) {
        Ok(preset) => preset.modified,
        Err(PresetReadError::Newer) => {
            return RecordMerge::SkipIncoming {
                reason: MergeReason::Newer,
            };
        }
        Err(PresetReadError::Damaged) => {
            return RecordMerge::SkipIncoming {
                reason: MergeReason::Damaged,
            };
        }
    };
    let Some(local) = local else {
        return RecordMerge::IncomingWins { loser: None };
    };
    if local == incoming {
        return RecordMerge::Same;
    }
    match read_preset(&name, local) {
        Ok(preset) => decide_record_merge(incoming_modified, incoming, preset.modified, local),
        Err(PresetReadError::Newer) => RecordMerge::LocalNewer {
            conflict: incoming.to_owned(),
        },
        Err(PresetReadError::Damaged) => RecordMerge::IncomingWins {
            loser: Some(local.to_owned()),
        },
    }
}

/// Why a typed preset name was refused (criterion 19, UX notes P2.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NameRefusal {
    /// Nothing but spaces.
    #[error("A preset needs a name.")]
    Empty,
    /// Over 60 characters after trimming.
    #[error("A preset name has at most 60 characters.")]
    TooLong,
    /// Another preset of the kind has it.
    #[error("A preset of that name exists.")]
    Taken,
}

/// The name `typed` as it is stored: trimmed, 1 to 60 characters, not used by any of `others`
/// (the names of the other presets of the same kind; arrivals may repeat a name, the check is on
/// Save and Rename only).
///
/// # Errors
/// The [`NameRefusal`].
pub fn checked_name<'a>(
    typed: &str,
    others: impl IntoIterator<Item = &'a str>,
) -> Result<String, NameRefusal> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(NameRefusal::Empty);
    }
    if name.chars().count() > MAX_PRESET_NAME_CHARS {
        return Err(NameRefusal::TooLong);
    }
    if others.into_iter().any(|other| other == name) {
        return Err(NameRefusal::Taken);
    }
    Ok(name.to_owned())
}

/// The automatic name of a new preset of the kind labelled `label` ("Gear preset", then
/// "Gear preset 2", ..., the `0026` rule), free among `others`.
#[must_use]
pub fn automatic_name(label: &str, others: &[&str]) -> String {
    let base = format!("{label} preset");
    let taken = |name: &str| others.contains(&name);
    if !taken(&base) {
        return base;
    }
    // At most every other name is taken, so one of the next `others.len() + 1` is free.
    (2..=others.len() + 2)
        .map(|n| format!("{base} {n}"))
        .find(|name| !taken(name))
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

    fn preset(name: &str, modified: u64) -> Preset {
        Preset {
            id: ID.to_owned(),
            generator: "generators/gear".to_owned(),
            name: name.to_owned(),
            modified,
            params: serde_json::from_str("{\"teeth\": {\"count\": 12}}").unwrap(),
        }
    }

    #[test]
    fn a_record_reads_back_as_written() {
        let text = write_preset(&preset("Gear 12", 5));
        assert_eq!(
            read_preset(&format!("{ID}.json"), &text),
            Ok(preset("Gear 12", 5))
        );
        assert_eq!(
            write_preset(&read_preset(&format!("{ID}.json"), &text).unwrap()),
            text
        );
    }

    #[test]
    fn another_id_a_bad_name_or_kind_is_damaged() {
        let text = write_preset(&preset("Gear 12", 5));
        let other = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c.json";
        assert_eq!(read_preset(other, &text), Err(PresetReadError::Damaged));
        for bad in [preset("", 5), preset(" x", 5), preset(&"x".repeat(61), 5)] {
            let text = write_preset(&bad);
            assert_eq!(
                read_preset(&format!("{ID}.json"), &text),
                Err(PresetReadError::Damaged)
            );
        }
        let mut no_kind = preset("Gear", 5);
        no_kind.generator = "gear".to_owned();
        assert_eq!(
            read_preset(&format!("{ID}.json"), &write_preset(&no_kind)),
            Err(PresetReadError::Damaged)
        );
    }

    #[test]
    fn the_newest_modified_wins_and_ties_break_bytewise() {
        let older = write_preset(&preset("Old", 5));
        let newer = write_preset(&preset("New", 9));
        assert_eq!(
            merge_preset_record(ID, &newer, Some(&older)),
            RecordMerge::IncomingWins {
                loser: Some(older.clone())
            }
        );
        assert_eq!(
            merge_preset_record(ID, &older, Some(&newer)),
            RecordMerge::LocalWins { conflict: older }
        );
        assert_eq!(
            merge_preset_record(ID, &newer, Some(&newer)),
            RecordMerge::Same
        );
    }

    #[test]
    fn names_are_trimmed_bounded_and_unique_per_kind() {
        assert_eq!(
            checked_name("  Box 3 mm ", ["Other"]),
            Ok("Box 3 mm".to_owned())
        );
        assert_eq!(checked_name("   ", []), Err(NameRefusal::Empty));
        assert_eq!(checked_name(&"x".repeat(61), []), Err(NameRefusal::TooLong));
        assert_eq!(checked_name("Box", ["Box"]), Err(NameRefusal::Taken));
        assert_eq!(automatic_name("Gear", &["Other"]), "Gear preset");
        assert_eq!(
            automatic_name("Gear", &["Gear preset", "Gear preset 2"]),
            "Gear preset 3"
        );
    }
}
