//! Reads and writes one fabric record of kind `embroidery` in `materials/` (`specs/0160-embroidery`
//! criteria 100, 101, `adrs.md` EM24, rules L1 and L4 of `0159`) on the shared record envelope,
//! and merges a synced record by this reader's outcome.

use curvyo_library_core::{
    EnvelopeError, Family, KindRead, MergeReason, RecordMerge, merge_record, open_family, pretty,
    record_file_name, record_id, record_kind,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fabric::{Fabric, FabricValues, Stabiliser, fabric_name};
use crate::fabric_builtins::WOVEN_COTTON;

/// The fabric record format: 7, one above the cutter material's 6 in `materials/` (ADR 0097 §4,
/// `adrs.md` EM24).
pub const FABRIC_FORMAT_VERSION: u64 = 7;
/// The largest fabric record text that is read.
pub const MAX_FABRIC_BYTES: usize = 64 * 1024;

/// Why a fabric record was skipped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FabricError {
    /// Not a valid fabric: listed once as "Damaged fabric" with this reason, never rewritten.
    #[error("{0}")]
    Damaged(String),
    /// Written by a newer build: listed as "Needs a newer Curvyo", never written.
    #[error("Needs a newer Curvyo")]
    Newer,
    /// A record of another family in `materials/` (a laser or cutter material): skipped silently.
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
    fill_density_mm: f64,
    satin_density_mm: f64,
    pull_comp_mm: f64,
    fill_underlay: bool,
    satin_underlay: SatinJson,
    stabiliser: String,
    topping: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SatinJson {
    centre_walk: bool,
    contour: bool,
    zigzag: bool,
}

/// The top-level keys of a fabric record.
const RECORD_KEYS: [&str; 12] = [
    "format_version",
    "id",
    "kind",
    "modified",
    "name",
    "fill_density_mm",
    "satin_density_mm",
    "pull_comp_mm",
    "fill_underlay",
    "satin_underlay",
    "stabiliser",
    "topping",
];

fn damaged(reason: &str) -> FabricError {
    FabricError::Damaged(reason.to_owned())
}

/// Whether every value of `values` lies in its range (criterion 95).
#[must_use]
pub fn values_valid(values: &FabricValues) -> bool {
    [
        ("fill_density_mm", values.fill_density),
        ("satin_density_mm", values.satin_density),
        ("pull_comp_mm", values.pull_comp),
    ]
    .iter()
    .all(|(key, v)| values.with_length(key, v.mm()).is_ok())
}

/// The fabric values of the stored lengths, switches and stabiliser of `json`.
fn values_of(json: &RecordJson) -> Result<FabricValues, FabricError> {
    let mut values = WOVEN_COTTON.values;
    for (key, mm) in [
        ("fill_density_mm", json.fill_density_mm),
        ("satin_density_mm", json.satin_density_mm),
        ("pull_comp_mm", json.pull_comp_mm),
    ] {
        values = values.with_length(key, mm).map_err(FabricError::Damaged)?;
    }
    values.fill_underlay = json.fill_underlay;
    values.satin_underlay.centre_walk = json.satin_underlay.centre_walk;
    values.satin_underlay.contour = json.satin_underlay.contour;
    values.satin_underlay.zigzag = json.satin_underlay.zigzag;
    values.topping = json.topping;
    values.stabiliser =
        Stabiliser::parse(&json.stabiliser).ok_or_else(|| damaged("The stabiliser is unknown."))?;
    Ok(values)
}

/// The fabric the record file `file_name` holds.
///
/// # Errors
/// [`FabricError::OtherFamily`] for any record whose `kind` is not `embroidery` (a laser or
/// cutter material, an unknown family, or no `kind`), checked before anything else so a laser
/// material over 64 KiB is never "damaged" here; [`FabricError::Newer`] above format 7;
/// [`FabricError::Damaged`] with one reason for a text over 64 KiB, an unknown key, a value of
/// the wrong type or out of its range, a name over 60 characters or an id that differs from the
/// file name. Nothing is written on read.
pub fn read_fabric_record(file_name: &str, text: &str) -> Result<Fabric, FabricError> {
    let value: Value = serde_json::from_str(text).map_err(|_| FabricError::OtherFamily)?;
    if record_kind(&value) != KindRead::Family(Family::Embroidery) {
        return Err(FabricError::OtherFamily);
    }
    let (value, _) = open_family(
        text,
        MAX_FABRIC_BYTES,
        Family::Embroidery,
        FABRIC_FORMAT_VERSION,
        FABRIC_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => FabricError::Newer,
        EnvelopeError::OtherFamily(_) => FabricError::OtherFamily,
        EnvelopeError::TooLarge => damaged("The file is over 64 KiB."),
        EnvelopeError::NotJson | EnvelopeError::BadVersion => {
            damaged("The file is not a fabric record.")
        }
    })?;
    if let Some(key) = value
        .as_object()
        .and_then(|map| map.keys().find(|k| !RECORD_KEYS.contains(&k.as_str())))
    {
        return Err(FabricError::Damaged(format!("Unknown key \"{key}\".")));
    }
    let json: RecordJson = serde_json::from_value(value)
        .map_err(|_| damaged("A value is missing or of the wrong type."))?;
    if record_id(file_name) != Some(json.id.as_str()) {
        return Err(damaged("The id differs from the file name."));
    }
    let name =
        fabric_name(&json.name).map_err(|_| damaged("The name is empty or over 60 characters."))?;
    let values = values_of(&json)?;
    Ok(Fabric {
        id: json.id,
        modified: json.modified,
        name,
        values,
    })
}

/// The record text of `fabric`: canonical, so read, write, read is the identity.
#[must_use]
pub fn write_fabric_record(fabric: &Fabric) -> String {
    let v = &fabric.values;
    pretty(&RecordJson {
        format_version: FABRIC_FORMAT_VERSION,
        id: fabric.id.clone(),
        kind: Family::Embroidery.key().to_owned(),
        modified: fabric.modified,
        name: fabric.name.clone(),
        fill_density_mm: v.fill_density.mm(),
        satin_density_mm: v.satin_density.mm(),
        pull_comp_mm: v.pull_comp.mm(),
        fill_underlay: v.fill_underlay,
        satin_underlay: SatinJson {
            centre_walk: v.satin_underlay.centre_walk,
            contour: v.satin_underlay.contour,
            zigzag: v.satin_underlay.zigzag,
        },
        stabiliser: v.stabiliser.key().to_owned(),
        topping: v.topping,
    })
}

/// Whether `text` is a record this reader takes: its `kind` is `embroidery` (`0159` L2).
#[must_use]
pub fn is_fabric_record(text: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .is_ok_and(|value| record_kind(&value) == KindRead::Family(Family::Embroidery))
}

/// Merges the incoming fabric record `incoming` against `local`, the record file `id` holds, by
/// this reader's outcome (criterion 100, `0116`).
#[must_use]
pub fn merge_fabric_record(id: &str, incoming: &str, local: Option<&str>) -> RecordMerge {
    let name = record_file_name(id);
    let read = |text: &str| {
        read_fabric_record(&name, text)
            .map(|fabric| fabric.modified)
            .map_err(|error| match error {
                FabricError::Newer => MergeReason::Newer,
                FabricError::OtherFamily => MergeReason::OtherFamily,
                FabricError::Damaged(_) => MergeReason::Damaged,
            })
    };
    merge_record(
        incoming,
        read(incoming),
        local.map(|local| (local, read(local))),
    )
}
