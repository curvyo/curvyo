//! Reads and writes one CNC material record of kind `cnc` in `materials/`
//! (`specs/hhhm-cnc-materials` criterion 2, `adrs.md` MR10) on the shared record envelope, and
//! merges a synced record by this reader's outcome.

use curvyo_library_core::{
    EnvelopeError, Family, KindRead, MergeReason, RecordMerge, merge_record, open_family, pretty,
    record_file_name, record_id, record_kind,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::material::CncMaterial;
use crate::tool_feeds::tool_name;

/// The CNC material record format: 8, one above the fabric's 7, the highest of `materials/`
/// (ADR 0097 §4, `adrs.md` MR10). Nothing of the first model (per tool kind rows) is merged, so
/// format 8 is the range model; a record of the old shape reads as Damaged.
pub const MATERIAL_FORMAT_VERSION: u64 = 8;
/// The largest CNC material record text that is read: 64 KiB, as a tool.
pub const MAX_MATERIAL_BYTES: usize = 64 * 1024;

/// Why a CNC material record was skipped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MaterialError {
    /// Not a valid material: listed once as "Damaged material" with this reason, never
    /// rewritten.
    #[error("{0}")]
    Damaged(String),
    /// Written by a newer build: listed as "Needs a newer Curvyo", never written.
    #[error("Needs a newer Curvyo")]
    Newer,
    /// A record of another family in `materials/`: skipped silently.
    #[error("A material of another machine family.")]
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
    cutting_m_min: Value,
    fz_mm: Value,
    note: String,
}

fn damaged(reason: &str) -> MaterialError {
    MaterialError::Damaged(reason.to_owned())
}

/// The CNC material the record file `file_name` holds.
///
/// # Errors
/// [`MaterialError::OtherFamily`] for any record whose `kind` is not `cnc` (checked first, so
/// another family's large record is never "damaged" here); [`MaterialError::Newer`] above format
/// 8; [`MaterialError::Damaged`] with one reason for a text over 64 KiB, an unknown key, a value
/// of the wrong type or out of its range, a bad name or an id that differs from the file name.
/// Nothing is written on read.
pub fn read_cnc_material_record(file_name: &str, text: &str) -> Result<CncMaterial, MaterialError> {
    let value: Value = serde_json::from_str(text).map_err(|_| MaterialError::OtherFamily)?;
    if record_kind(&value) != KindRead::Family(Family::Cnc) {
        return Err(MaterialError::OtherFamily);
    }
    let (value, _) = open_family(
        text,
        MAX_MATERIAL_BYTES,
        Family::Cnc,
        MATERIAL_FORMAT_VERSION,
        MATERIAL_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => MaterialError::Newer,
        EnvelopeError::OtherFamily(_) => MaterialError::OtherFamily,
        EnvelopeError::TooLarge => damaged("The file is over 64 KiB."),
        EnvelopeError::NotJson | EnvelopeError::BadVersion => {
            damaged("The file is not a CNC material record.")
        }
    })?;
    let json: RecordJson = serde_json::from_value(value)
        .map_err(|_| damaged("A value is missing, unknown or of the wrong type."))?;
    if record_id(file_name) != Some(json.id.as_str()) {
        return Err(damaged("The id differs from the file name."));
    }
    let name = tool_name(&json.name).map_err(|_| damaged("Name is 1 to 40 characters."))?;
    let (cutting, fz, note) =
        CncMaterial::read_body(&json.cutting_m_min, &json.fz_mm, &json.note).map_err(damaged)?;
    Ok(CncMaterial {
        id: json.id,
        modified: json.modified,
        name,
        cutting,
        fz,
        note,
    })
}

/// The record text of `material`: canonical, so read, write, read is the identity.
#[must_use]
pub fn write_cnc_material_record(material: &CncMaterial) -> String {
    let (cutting_m_min, fz_mm) = material.body_json();
    pretty(&RecordJson {
        format_version: MATERIAL_FORMAT_VERSION,
        id: material.id.clone(),
        kind: Family::Cnc.key().to_owned(),
        modified: material.modified,
        name: material.name.clone(),
        cutting_m_min,
        fz_mm,
        note: material.note.clone(),
    })
}

/// Whether `text` is a record this reader takes: its `kind` is `cnc`.
#[must_use]
pub fn is_cnc_material_record(text: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .is_ok_and(|value| record_kind(&value) == KindRead::Family(Family::Cnc))
}

/// Merges the incoming material record `incoming` against `local`, the record file `id` holds,
/// by this reader's outcome (criterion 11, `0116`).
#[must_use]
pub fn merge_cnc_material_record(id: &str, incoming: &str, local: Option<&str>) -> RecordMerge {
    let name = record_file_name(id);
    let read = |text: &str| {
        read_cnc_material_record(&name, text)
            .map(|material| material.modified)
            .map_err(|error| match error {
                MaterialError::Newer => MergeReason::Newer,
                MaterialError::OtherFamily => MergeReason::OtherFamily,
                MaterialError::Damaged(_) => MergeReason::Damaged,
            })
    };
    merge_record(
        incoming,
        read(incoming),
        local.map(|local| (local, read(local))),
    )
}
