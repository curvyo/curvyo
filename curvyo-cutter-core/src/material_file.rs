//! Reads and writes one cutter material record of kind `cutter` in `materials/`
//! (`specs/0159-cutting-plotter` criterion 63, `adrs.md` L1, L4, PL21) on the shared record
//! envelope, and merges a synced record by this reader's outcome.

use curvyo_library_core::{
    EnvelopeError, Family, KindRead, MergeReason, RecordMerge, merge_record, open_family, pretty,
    record_file_name, record_id, record_kind,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::material::{
    CutTest, CutterMaterial, CutterSet, MachineTie, MaterialSpeed, MaterialTool, SetSource,
    Thickness, design_space_setting, material_name,
};
use crate::numbers::{Passes, PressurePct};

/// The cutter material record format: 6, one above the laser material's 5 in `materials/` (ADR
/// 0097 §4, `adrs.md` L1).
pub const MATERIAL_FORMAT_VERSION: u64 = 6;
/// The largest cutter material record text that is read: the envelope's 256 KiB (PL21).
pub const MAX_MATERIAL_BYTES: usize = 256 * 1024;
/// The most tests a record keeps.
const MAX_TESTS: usize = 1_000;

/// Why a cutter material record was skipped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MaterialError {
    /// Not a valid material: listed once as "Damaged material" with this reason, never
    /// rewritten.
    #[error("{0}")]
    Damaged(String),
    /// Written by a newer build: listed as "Needs a newer Curvyo", never written.
    #[error("Needs a newer Curvyo")]
    Newer,
    /// A record of another family in `materials/` (a laser material or a fabric): skipped
    /// silently.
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
    machine: MachineJson,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thickness_mm: Option<f64>,
    design_space_setting: String,
    sets: Vec<SetJson>,
    tests: Vec<TestJson>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MachineJson {
    id: String,
    name: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetJson {
    tool: String,
    pressure_pct: u64,
    speed_mm_s: u64,
    passes: u64,
    source: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestJson {
    id: String,
    cells: u8,
    pressure_from_pct: u64,
    pressure_to_pct: u64,
    speed_mm_s: u64,
    passes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    best: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    second: Option<u8>,
}

fn damaged(reason: &str) -> MaterialError {
    MaterialError::Damaged(reason.to_owned())
}

/// Whether `id` is a test id: 1 to 16 ASCII letters and digits.
fn test_id_valid(id: &str) -> bool {
    (1..=16).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric())
}

/// The stored text of `source`: `typed` or `test:<id>`.
fn source_text(source: &SetSource) -> String {
    match source {
        SetSource::Typed => "typed".to_owned(),
        SetSource::Test(id) => format!("test:{id}"),
    }
}

fn source_of(text: &str) -> Option<SetSource> {
    if text == "typed" {
        return Some(SetSource::Typed);
    }
    let id = text.strip_prefix("test:")?;
    test_id_valid(id).then(|| SetSource::Test(id.to_owned()))
}

fn set_of(json: &SetJson) -> Result<CutterSet, MaterialError> {
    Ok(CutterSet {
        tool: MaterialTool::parse(&json.tool).ok_or_else(|| damaged("A set's tool is unknown."))?,
        pressure: PressurePct::new(json.pressure_pct)
            .ok_or_else(|| damaged("Pressure is 1 to 100 %."))?,
        speed: MaterialSpeed::new(json.speed_mm_s)
            .ok_or_else(|| damaged("Speed is 1 to 10,000 mm/s."))?,
        passes: Passes::new(json.passes).ok_or_else(|| damaged("Passes is 1 to 10."))?,
        source: source_of(&json.source).ok_or_else(|| damaged("A set's source is unknown."))?,
    })
}

fn test_of(json: &TestJson) -> Result<CutTest, MaterialError> {
    let cell = |c: Option<u8>| c.is_none_or(|c| c < json.cells);
    if !test_id_valid(&json.id)
        || !(1..=10).contains(&json.cells)
        || !cell(json.best)
        || !cell(json.second)
    {
        return Err(damaged("A test is not valid."));
    }
    let pressure = |n| PressurePct::new(n).ok_or_else(|| damaged("Pressure is 1 to 100 %."));
    Ok(CutTest {
        id: json.id.clone(),
        cells: json.cells,
        pressure_from: pressure(json.pressure_from_pct)?,
        pressure_to: pressure(json.pressure_to_pct)?,
        speed: MaterialSpeed::new(json.speed_mm_s)
            .ok_or_else(|| damaged("Speed is 1 to 10,000 mm/s."))?,
        passes: Passes::new(json.passes).ok_or_else(|| damaged("Passes is 1 to 10."))?,
        best: json.best,
        second: json.second,
    })
}

/// The cutter material the record file `file_name` holds.
///
/// # Errors
/// [`MaterialError::OtherFamily`] for any record whose `kind` is not `cutter` (a laser material,
/// a fabric, an unknown family, or no `kind`), checked first so another family's large record is
/// never "damaged" here; [`MaterialError::Newer`] above format 6; [`MaterialError::Damaged`] with
/// one reason for a text over 256 KiB, an unknown key, a value of the wrong type or out of its
/// range, two sets of one tool, a name or setting over 60 characters or an id that differs from
/// the file name. Nothing is written on read.
pub fn read_material_record(file_name: &str, text: &str) -> Result<CutterMaterial, MaterialError> {
    let value: Value = serde_json::from_str(text).map_err(|_| MaterialError::OtherFamily)?;
    if record_kind(&value) != KindRead::Family(Family::Cutter) {
        return Err(MaterialError::OtherFamily);
    }
    let (value, _) = open_family(
        text,
        MAX_MATERIAL_BYTES,
        Family::Cutter,
        MATERIAL_FORMAT_VERSION,
        MATERIAL_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => MaterialError::Newer,
        EnvelopeError::OtherFamily(_) => MaterialError::OtherFamily,
        EnvelopeError::TooLarge => damaged("The file is over 256 KiB."),
        EnvelopeError::NotJson | EnvelopeError::BadVersion => {
            damaged("The file is not a cutter material record.")
        }
    })?;
    let json: RecordJson = serde_json::from_value(value)
        .map_err(|_| damaged("A value is missing, unknown or of the wrong type."))?;
    if record_id(file_name) != Some(json.id.as_str()) {
        return Err(damaged("The id differs from the file name."));
    }
    let name = material_name(&json.name)
        .map_err(|_| damaged("The name is empty or over 60 characters."))?;
    let setting = design_space_setting(&json.design_space_setting)
        .map_err(|_| damaged("The Design Space setting is over 60 characters."))?;
    let thickness = match json.thickness_mm {
        None => None,
        Some(mm) => {
            Some(Thickness::from_mm(mm).ok_or_else(|| damaged("Thickness is 0.01 to 10.00 mm."))?)
        }
    };
    if json.tests.len() > MAX_TESTS {
        return Err(damaged("The record holds over 1,000 tests."));
    }
    let material = CutterMaterial {
        id: json.id,
        modified: json.modified,
        name,
        machine: MachineTie {
            id: json.machine.id,
            name: json.machine.name,
        },
        thickness,
        design_space_setting: setting,
        sets: json.sets.iter().map(set_of).collect::<Result<_, _>>()?,
        tests: json.tests.iter().map(test_of).collect::<Result<_, _>>()?,
    };
    if !material.is_valid() {
        return Err(damaged("A tool has two sets."));
    }
    Ok(material)
}

/// The record text of `material`: canonical, so read, write, read is the identity.
#[must_use]
pub fn write_material_record(material: &CutterMaterial) -> String {
    pretty(&RecordJson {
        format_version: MATERIAL_FORMAT_VERSION,
        id: material.id.clone(),
        kind: Family::Cutter.key().to_owned(),
        modified: material.modified,
        name: material.name.clone(),
        machine: MachineJson {
            id: material.machine.id.clone(),
            name: material.machine.name.clone(),
        },
        thickness_mm: material.thickness.map(Thickness::mm),
        design_space_setting: material.design_space_setting.clone(),
        sets: material
            .sets
            .iter()
            .map(|set| SetJson {
                tool: set.tool.key().to_owned(),
                pressure_pct: u64::from(set.pressure.get()),
                speed_mm_s: u64::from(set.speed.get()),
                passes: u64::from(set.passes.get()),
                source: source_text(&set.source),
            })
            .collect(),
        tests: material
            .tests
            .iter()
            .map(|test| TestJson {
                id: test.id.clone(),
                cells: test.cells,
                pressure_from_pct: u64::from(test.pressure_from.get()),
                pressure_to_pct: u64::from(test.pressure_to.get()),
                speed_mm_s: u64::from(test.speed.get()),
                passes: u64::from(test.passes.get()),
                best: test.best,
                second: test.second,
            })
            .collect(),
    })
}

/// Whether `text` is a record this reader takes: its `kind` is `cutter` (`adrs.md` L2).
#[must_use]
pub fn is_cutter_material_record(text: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .is_ok_and(|value| record_kind(&value) == KindRead::Family(Family::Cutter))
}

/// Merges the incoming material record `incoming` against `local`, the record file `id` holds,
/// by this reader's outcome (criterion 63, `0116`).
#[must_use]
pub fn merge_cutter_material_record(id: &str, incoming: &str, local: Option<&str>) -> RecordMerge {
    let name = record_file_name(id);
    let read = |text: &str| {
        read_material_record(&name, text)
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
