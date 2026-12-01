//! Reads and writes one embroidery profile record of kind `embroidery` in `machines/`
//! (`specs/0160-embroidery` criterion 2, `adrs.md` EM2) on the shared record envelope (ADR 0097
//! §4), and merges a synced record by this reader's outcome.

use curvyo_library_core::{
    EnvelopeError, Family, MergeReason, NamedArea, RecordMerge, merge_record, open_family, pretty,
    record_file_name, record_id,
};
use serde::{Deserialize, Serialize};

use crate::profile::{EmbroideryProfile, EmbroideryValues, OutputFormat, StitchesPerMin};
use crate::stitch::TenthMm;

/// The record format this build writes: 12, the output formats VP3, XXX and U01 (criterion 132),
/// so a build that knows only DST, JEF, EXP and PES skips it as newer. Format 11 added JEF, EXP
/// and PES (criterion 126). Format 10 (the named work areas, lead
/// decision 2026-11-28) and 9 (the EU7 hoops) still read.
pub const RECORD_FORMAT_VERSION: u64 = 12;
/// The first record format that may name `format`: 9 for DST, 11 for JEF, EXP and PES, 12 for
/// VP3, XXX and U01.
const fn first_version_of(format: OutputFormat) -> u64 {
    match format {
        OutputFormat::Dst => OLDEST_FORMAT_VERSION,
        OutputFormat::Jef | OutputFormat::Exp | OutputFormat::Pes => 11,
        OutputFormat::Vp3 | OutputFormat::Xxx | OutputFormat::U01 => RECORD_FORMAT_VERSION,
    }
}
/// The oldest record format this build reads: 9, the first embroidery record.
const OLDEST_FORMAT_VERSION: u64 = 9;
/// The largest record text that is read.
pub const MAX_RECORD_BYTES: usize = 64 * 1024;

/// Why a record was skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    /// Not a valid embroidery record: skipped, counted, left untouched.
    #[error("the record is damaged")]
    Damaged,
    /// Written by a newer build: skipped and never overwritten.
    #[error("the record is from a newer version")]
    Newer,
    /// A record of another machine family: that family's reader reads it.
    #[error("the record is of another machine family")]
    OtherFamily,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordJson {
    format_version: u64,
    id: String,
    kind: String,
    modified: i64,
    name: String,
    output_format: String,
    /// Format 9 only: the EU7 hoops ("150x250", "100x100"), each now a work area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hoops: Option<Vec<String>>,
    /// Format 10: the named work areas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    work_areas: Vec<NamedAreaJson>,
    max_stitch_mm: f64,
    speed_spm: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NamedAreaJson {
    name: String,
    width_mm: f64,
    height_mm: f64,
}

/// The work areas of a format-9 record: one per hoop; `None` for an unknown hoop.
fn legacy_areas(hoops: &[String]) -> Option<Vec<NamedArea>> {
    hoops
        .iter()
        .map(|key| match key.as_str() {
            "150x250" => NamedArea::new("150 x 250 mm", 150.0, 250.0),
            "100x100" => NamedArea::new("100 x 100 mm", 100.0, 100.0),
            _ => None,
        })
        .collect()
}

/// The profile the record file `file_name` holds.
///
/// # Errors
/// [`RecordError::OtherFamily`] for a record of another known family; [`RecordError::Newer`] for
/// a `format_version` above 12 or an unknown `kind`; [`RecordError::Damaged`] for a text over
/// 64 KiB, a JSON or type error, a missing or unknown key, an unknown spelling, a value out of
/// its range, an id that differs from the file name, or invalid values. Nothing is written.
pub fn read_record(file_name: &str, text: &str) -> Result<EmbroideryProfile, RecordError> {
    let (value, version) = open_family(
        text,
        MAX_RECORD_BYTES,
        Family::Embroidery,
        OLDEST_FORMAT_VERSION,
        RECORD_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => RecordError::Newer,
        EnvelopeError::OtherFamily(_) => RecordError::OtherFamily,
        _ => RecordError::Damaged,
    })?;
    let json: RecordJson = serde_json::from_value(value).map_err(|_| RecordError::Damaged)?;
    if json.kind != Family::Embroidery.key() || record_id(file_name) != Some(json.id.as_str()) {
        return Err(RecordError::Damaged);
    }
    let work_areas = match (version == OLDEST_FORMAT_VERSION, json.hoops.as_deref()) {
        (true, Some(hoops)) => legacy_areas(hoops),
        (false, None) => json
            .work_areas
            .iter()
            .map(|a| NamedArea::new(&a.name, a.width_mm, a.height_mm))
            .collect(),
        _ => None,
    }
    .ok_or(RecordError::Damaged)?;
    let output_format = OutputFormat::parse(&json.output_format)
        .filter(|f| version >= first_version_of(*f))
        .ok_or(RecordError::Damaged)?;
    let values = EmbroideryValues {
        name: json.name,
        output_format,
        work_areas,
        max_stitch: TenthMm::of_mm(json.max_stitch_mm),
        speed: StitchesPerMin::new(json.speed_spm).ok_or(RecordError::Damaged)?,
    };
    if !values.is_valid() {
        return Err(RecordError::Damaged);
    }
    Ok(EmbroideryProfile {
        id: json.id,
        modified: json.modified,
        values,
    })
}

/// The record text of `profile`: canonical, so read, write, read is the identity.
#[must_use]
pub fn write_record(profile: &EmbroideryProfile) -> String {
    let v = &profile.values;
    pretty(&RecordJson {
        format_version: RECORD_FORMAT_VERSION,
        id: profile.id.clone(),
        kind: Family::Embroidery.key().to_owned(),
        modified: profile.modified,
        name: v.name.clone(),
        output_format: v.output_format.key().to_owned(),
        hoops: None,
        work_areas: v
            .work_areas
            .iter()
            .map(|a| NamedAreaJson {
                name: a.name.clone(),
                width_mm: a.area.width_mm(),
                height_mm: a.area.height_mm(),
            })
            .collect(),
        max_stitch_mm: v.max_stitch.mm(),
        speed_spm: u64::from(v.speed.get()),
    })
}

/// Merges the incoming embroidery record `incoming` against `local`, the record file `id` holds,
/// by this reader's outcome (criterion 2, ADR 0097 §4).
#[must_use]
pub fn merge_embroidery_record(id: &str, incoming: &str, local: Option<&str>) -> RecordMerge {
    let name = record_file_name(id);
    let read = |text: &str| {
        read_record(&name, text)
            .map(|profile| profile.modified)
            .map_err(|error| match error {
                RecordError::Newer => MergeReason::Newer,
                RecordError::OtherFamily => MergeReason::OtherFamily,
                RecordError::Damaged => MergeReason::Damaged,
            })
    };
    merge_record(
        incoming,
        read(incoming),
        local.map(|local| (local, read(local))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtins::W6_EU7;

    const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

    fn user() -> EmbroideryProfile {
        let mut profile = W6_EU7.profile();
        profile.id = ID.to_owned();
        profile.modified = 1_700_000_000_000;
        profile.values.name = "My EU7".to_owned();
        profile
    }

    #[test]
    fn a_record_writes_format_12_of_kind_embroidery_and_reads_back() {
        let profile = user();
        let text = write_record(&profile);
        assert!(text.contains("\"format_version\": 12"), "{text}");
        assert!(text.contains("\"kind\": \"embroidery\""));
        let read = read_record(&record_file_name(ID), &text).unwrap();
        assert_eq!(read, profile);
        assert_eq!(write_record(&read), text);
    }

    #[test]
    fn another_family_a_damaged_and_a_newer_record_are_skipped() {
        let name = record_file_name(ID);
        let cutter = format!(r#"{{"format_version": 9, "id": "{ID}", "kind": "cutter"}}"#);
        assert_eq!(read_record(&name, &cutter), Err(RecordError::OtherFamily));
        let damaged = write_record(&user()).replace("250.0", "5.0");
        assert_eq!(read_record(&name, &damaged), Err(RecordError::Damaged));
        let newer =
            write_record(&user()).replace("\"format_version\": 12", "\"format_version\": 13");
        assert_eq!(read_record(&name, &newer), Err(RecordError::Newer));
    }

    /// Criterion 126: a PES machine writes record format 11 and reads back; a format-10 record
    /// cannot name PES (a build of format 10 knows only DST) and is damaged.
    #[test]
    fn c126_a_pes_record_is_format_11_and_a_format_10_one_with_pes_is_damaged() {
        let mut profile = user();
        profile.values.output_format = OutputFormat::Pes;
        let text = write_record(&profile);
        assert!(text.contains("\"output_format\": \"pes\""), "{text}");
        assert_eq!(read_record(&record_file_name(ID), &text), Ok(profile));
        let old = text.replace("\"format_version\": 12", "\"format_version\": 10");
        assert_eq!(
            read_record(&record_file_name(ID), &old),
            Err(RecordError::Damaged)
        );
        let eleven = text.replace("\"format_version\": 12", "\"format_version\": 11");
        assert!(read_record(&record_file_name(ID), &eleven).is_ok());
    }

    /// Criterion 132: a VP3 machine writes record format 12 and reads back; a format-11 record
    /// cannot name VP3 and is damaged.
    #[test]
    fn c132_a_vp3_record_is_format_12_and_a_format_11_one_with_vp3_is_damaged() {
        for format in [OutputFormat::Vp3, OutputFormat::Xxx, OutputFormat::U01] {
            let mut profile = user();
            profile.values.output_format = format;
            let text = write_record(&profile);
            assert!(text.contains(&format!("\"output_format\": \"{}\"", format.key())));
            assert_eq!(read_record(&record_file_name(ID), &text), Ok(profile));
            let old = text.replace("\"format_version\": 12", "\"format_version\": 11");
            assert_eq!(
                read_record(&record_file_name(ID), &old),
                Err(RecordError::Damaged)
            );
        }
    }

    /// A format-9 record of the customer's branch build: its hoops become its work areas.
    #[test]
    fn a_format_9_record_reads_its_hoops_as_work_areas() {
        let text = format!(
            r#"{{"format_version": 9, "id": "{ID}", "kind": "embroidery", "modified": 5,
            "name": "Old EU7", "output_format": "dst", "hoops": ["150x250", "100x100"],
            "max_stitch_mm": 12.1, "speed_spm": 600}}"#
        );
        let read = read_record(&record_file_name(ID), &text).unwrap();
        assert_eq!(read.values.work_areas, W6_EU7.profile().values.work_areas);
    }

    #[test]
    fn the_newer_record_wins_a_merge() {
        let local = user();
        let mut incoming = user();
        incoming.modified += 1;
        let (local, incoming) = (write_record(&local), write_record(&incoming));
        assert_eq!(
            merge_embroidery_record(ID, &incoming, Some(&local)),
            RecordMerge::IncomingWins {
                loser: Some(local.clone())
            }
        );
    }
}
