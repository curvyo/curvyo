//! Reads and writes one CNC profile record of kind `cnc` in `machines/` (`specs/0161-cnc-output`
//! criterion 2, `adrs.md` CN1) on the shared record envelope (ADR 0097 §4), and merges a synced
//! record by this reader's outcome.

use curvyo_document_core::{DocumentSize, FixtureSetRecord, Length};
use curvyo_library_core::{
    BaudRate, Connection, EnvelopeError, Family, MachineShape, MergeReason, ProgramLines,
    RecordMerge, limited, merge_record, open_family, pretty, record_file_name, record_id,
};
use serde::{Deserialize, Serialize};

use crate::gcode::OutputFormat;
use crate::profile::{CncProfile, CncValues, WORK_AREA_MM};
use crate::tool_change::ToolChange;
use crate::units::{AccelMmS2, FeedMmMin, PlateMm, ProbeFeedMmMin, Rpm, SpinUpS};

/// The record format this build reads up to: 21 adds `tool_table`, the copy of the machine's tool
/// table held by the connector (`specs/cac8` slice 4, MS22), written only when there is one
/// (otherwise as 20 or below) and damaged below 21. 20 adds `travel_taken_mm`, the travel `[x, y]` the
/// last Take from machine put into the profile (`specs/cac8` MS3), written only when set (otherwise
/// as 19 or below) and damaged below 20. 19 adds `changer`, the tool changer (`specs/3q0n`
/// slice 9, ADR qyhc), written only when there is one (otherwise as 18 or below) and damaged below
/// 19. 18 adds `change_setup`, the tool-change description
/// (`specs/3q0n` slice 7, ADR 5r7c), written only when there is one (otherwise as 17 or below) and
/// damaged below 18. 17 adds `points`, the named points of the machine
/// in machine millimetres (`specs/3q0n` slice 4c, ADR sznq), written only when there are points
/// (otherwise the record is written as 16, 15 or 14 as before) and damaged below 17. 16 adds `program_header` and `program_footer`, the
/// free header and footer lines of the job file (ADR hg07), each written only when not empty; a
/// record is written as 16 only when it has lines (otherwise as 15 or 14 by its answers), and
/// either key below 16 is damaged. 15 adds `shape`, the setup assistant's answers (ADR
/// s0nm), written only when there are answers (otherwise the record is written as 14, so an older
/// build keeps reading what the assistant never touched); a `shape` key below 15 is damaged. 14, with the seven controllers' output formats
/// (`specs/t049-cnc-controllers` criteria 5, 14, 24, 29, `adrs.md` CC4; always written as 12 and 13
/// were, `parse` accepts every known key whatever the version; 13 added the spindle minimum,
/// `specs/hhhm-cnc-materials` criterion 10, `adrs.md` MR9; 12 added the dialects' output formats,
/// `specs/0161-cnc-output` criterion 93, `adrs.md` CN38; 11 added the tool change and probe
/// values, 10 the fixture sets; ADR 0097 §4: a family's version moves on its own).
pub const RECORD_FORMAT_VERSION: u64 = 21;
/// The record format of the tool table copy.
const TOOL_TABLE_FORMAT: u64 = 21;
/// The record format of the travel last taken from the machine.
const TRAVEL_FORMAT: u64 = 20;
/// The record format of the tool-change description.
const SETUP_FORMAT: u64 = 18;
const CHANGER_FORMAT: u64 = 19;
/// The record format of the machine's named points.
const POINTS_FORMAT: u64 = 17;
/// The record format of the header and footer lines.
const PROGRAM_FORMAT: u64 = 16;
/// The record format written when there are no lines: the last one before them (15 with answers).
const NO_PROGRAM_FORMAT: u64 = 15;
/// The first record format with the setup assistant's answers.
const SHAPE_FORMAT: u64 = 15;
/// The record format written when there are no answers: the last one before `shape`.
const NO_SHAPE_FORMAT: u64 = 14;
/// The first record format with the spindle minimum.
const SPINDLE_MIN_FORMAT: u64 = 13;
/// The first record format with the tool change and probe values (criterion 82).
const CHANGE_FORMAT: u64 = 11;

/// The oldest record format read: 9, without fixture sets.
pub const RECORD_FORMAT_OLDEST: u64 = 9;
/// The largest record text that is read: the shared limit of a record with fixture sets.
pub use curvyo_library_core::MAX_RECORD_BYTES;

/// Reads the `fixture_sets` value of a record; `None` when it is damaged. The editor passes the
/// laser's reader (`curvyo_laser_core::read_fixture_sets`), since no family crate depends on
/// another (ADR 0097 decision 2).
pub type ReadSets = fn(serde_json::Value) -> Option<Vec<FixtureSetRecord>>;
/// Writes the `fixture_sets` value of a record; the editor passes the laser's writer
/// (`curvyo_laser_core::write_fixture_sets`).
pub type WriteSets = fn(&[FixtureSetRecord]) -> serde_json::Value;

/// Why a record was skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    /// Not a valid CNC record: skipped, counted, left untouched.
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
    work_area_mm: AreaJson,
    z_travel_mm: f64,
    /// From format 13 on; in an earlier record it is an unknown key and the minimum reads 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spindle_min_rpm: Option<u64>,
    spindle_max_rpm: u64,
    max_rate_mm_min: [f64; 3],
    acceleration_mm_s2: [f64; 3],
    safe_height_mm: f64,
    connection: ConnectionJson,
    /// From format 10 on; in a format 9 record it is an unknown key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fixture_sets: Option<serde_json::Value>,
    /// From format 11 on, with the other five change values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    change_height_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spin_up_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    probe: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    probe_plate_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    probe_feed_mm_min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    probe_distance_mm: Option<f64>,
    /// From format 15 on, written when not empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shape: Option<MachineShape>,
    /// From format 17 on, written when not empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    points: Option<Vec<curvyo_library_core::ReferencePoint>>,
    /// From format 18 on, written when there is a description (`specs/3q0n` slice 7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    change_setup: Option<serde_json::Value>,
    /// From format 19 on, written when there is a changer (`specs/3q0n` slice 9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    changer: Option<serde_json::Value>,
    /// From format 20 on, written when set: the travel last taken from the machine, in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    travel_taken_mm: Option<[f64; 2]>,
    /// From format 21 on, written when there is a copy of the machine's tool table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tool_table: Option<serde_json::Value>,
    /// From format 16 on, written when not empty (ADR hg07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    program_header: Option<Vec<String>>,
    /// From format 16 on, written when not empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    program_footer: Option<Vec<String>>,
}

impl RecordJson {
    /// The change values a record of format `version` holds: the defaults below 11 (where the
    /// keys are unknown), else all six; `None` when that does not hold.
    fn change(&self, version: u64) -> Option<ToolChange> {
        let safe = Length::from_mm(self.safe_height_mm);
        let z = Length::from_mm(self.z_travel_mm);
        let keys = [
            self.change_height_mm.is_some(),
            self.spin_up_s.is_some(),
            self.probe.is_some(),
            self.probe_plate_mm.is_some(),
            self.probe_feed_mm_min.is_some(),
            self.probe_distance_mm.is_some(),
        ];
        if version < CHANGE_FORMAT {
            return (!keys.contains(&true)).then(|| ToolChange::default_for(safe, z));
        }
        Some(ToolChange {
            change_height: Length::from_mm(self.change_height_mm?),
            spin_up: SpinUpS::new(self.spin_up_s?)?,
            probe: self.probe?,
            plate: PlateMm::new(self.probe_plate_mm?)?,
            probe_feed: ProbeFeedMmMin::new(self.probe_feed_mm_min?)?,
            probe_distance: Length::from_mm(self.probe_distance_mm?),
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AreaJson {
    width: f64,
    height: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectionJson {
    connector_address: String,
    controller_port: String,
    baud_rate: BaudRate,
}

fn values_of(json: RecordJson, version: u64) -> Option<(String, i64, CncValues)> {
    let change = json.change(version)?;
    let change_setup = match json.change_setup {
        None => None,
        Some(_) if version < SETUP_FORMAT => return None,
        Some(value) => Some(crate::change_setup_file::read_setup(&value)?),
    };
    let changer = match json.changer {
        None => None,
        Some(_) if version < CHANGER_FORMAT => return None,
        Some(value) => Some(Box::new(crate::changer_file::read_changer(&value)?)),
    };
    let program = match (json.program_header, json.program_footer) {
        (None, None) => ProgramLines::default(),
        _ if version < PROGRAM_FORMAT => return None,
        (header, footer) => ProgramLines {
            header: limited(header.unwrap_or_default()),
            footer: limited(footer.unwrap_or_default()),
        },
    };
    let spindle_min = match (version >= SPINDLE_MIN_FORMAT, json.spindle_min_rpm) {
        (true, Some(rpm)) => Rpm::new(rpm)?,
        (false, None) => Rpm::new(0)?,
        _ => return None,
    };
    let rates = json.max_rate_mm_min.map(FeedMmMin::new);
    let accels = json.acceleration_mm_s2.map(AccelMmS2::new);
    let values = CncValues {
        name: json.name,
        output_format: OutputFormat::parse(&json.output_format)?,
        work_area: DocumentSize::from_mm(json.work_area_mm.width, json.work_area_mm.height),
        z_travel: Length::from_mm(json.z_travel_mm),
        spindle_min,
        spindle_max: Rpm::new(json.spindle_max_rpm)?,
        max_rate: [rates[0]?, rates[1]?, rates[2]?],
        acceleration: [accels[0]?, accels[1]?, accels[2]?],
        safe_height: Length::from_mm(json.safe_height_mm),
        change,
        connection: Connection {
            connector_address: json.connection.connector_address,
            controller_port: json.connection.controller_port,
            baud_rate: json.connection.baud_rate,
        },
        program,
        change_setup,
        changer,
    };
    values
        .is_valid()
        .then_some((json.id, json.modified, values))
}

/// The profile the record file `file_name` holds.
///
/// # Errors
/// [`RecordError::OtherFamily`] for a record of another known family; [`RecordError::Newer`] for
/// a `format_version` above 15 or an unknown `kind`; [`RecordError::Damaged`] for a text over
/// 256 KiB, a format below 9, a JSON or type error, a missing or unknown key (`fixture_sets` in a
/// format 9 record), an unknown spelling, a value out of its range, an id that differs from the
/// file name, invalid values or damaged fixture sets (as a laser record's), a change key below
/// format 11 or a missing one from it, a spindle minimum below format 13, a missing one from it or
/// one above the maximum. A format 9 record holds no sets; a record below 11 reads
/// as Probe off, Spin-up 3 s and Change height 30 mm held to the Z travel. `read_sets` reads the sets. Nothing is written.
pub fn read_record(
    file_name: &str,
    text: &str,
    read_sets: ReadSets,
) -> Result<CncProfile, RecordError> {
    let (value, version) = open_family(
        text,
        MAX_RECORD_BYTES,
        Family::Cnc,
        RECORD_FORMAT_OLDEST,
        RECORD_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => RecordError::Newer,
        EnvelopeError::OtherFamily(_) => RecordError::OtherFamily,
        _ => RecordError::Damaged,
    })?;
    let mut json: RecordJson = serde_json::from_value(value).map_err(|_| RecordError::Damaged)?;
    if json.kind != Family::Cnc.key() || record_id(file_name) != Some(json.id.as_str()) {
        return Err(RecordError::Damaged);
    }
    let fixture_sets = match (version == RECORD_FORMAT_OLDEST, json.fixture_sets.take()) {
        (true, None) => Vec::new(),
        (false, Some(sets)) => read_sets(sets).ok_or(RecordError::Damaged)?,
        _ => return Err(RecordError::Damaged),
    };
    let shape = match json.shape.take() {
        Some(_) if version < SHAPE_FORMAT => return Err(RecordError::Damaged),
        shape => shape.unwrap_or_default(),
    };
    let points = match json.points.take() {
        None => curvyo_library_core::ReferencePoints::default(),
        Some(_) if version < POINTS_FORMAT => return Err(RecordError::Damaged),
        Some(list) => {
            curvyo_library_core::ReferencePoints::read(list).ok_or(RecordError::Damaged)?
        }
    };
    let travel_taken = match json.travel_taken_mm {
        None => None,
        Some(_) if version < TRAVEL_FORMAT => return Err(RecordError::Damaged),
        Some([x, y]) => {
            let side = |mm: f64| mm.is_finite() && (WORK_AREA_MM.0..=WORK_AREA_MM.1).contains(&mm);
            if !side(x) || !side(y) {
                return Err(RecordError::Damaged);
            }
            Some(DocumentSize::from_mm(x, y))
        }
    };
    let tool_table = match json.tool_table.take() {
        None => None,
        Some(_) if version < TOOL_TABLE_FORMAT => return Err(RecordError::Damaged),
        Some(table @ serde_json::Value::Object(_)) => Some(table),
        Some(_) => return Err(RecordError::Damaged),
    };
    let (id, modified, values) = values_of(json, version).ok_or(RecordError::Damaged)?;
    Ok(CncProfile {
        id,
        modified,
        values,
        shape,
        points,
        travel_taken,
        tool_table,
        fixture_sets,
    })
}

/// The record text of `profile`, its sets written by `write_sets`: canonical, so read, write,
/// read is the identity.
#[must_use]
pub fn write_record(profile: &CncProfile, write_sets: WriteSets) -> String {
    let v = &profile.values;
    pretty(&RecordJson {
        format_version: if profile.tool_table.is_some() {
            TOOL_TABLE_FORMAT
        } else if profile.travel_taken.is_some() {
            TRAVEL_FORMAT
        } else if v.changer.is_some() {
            CHANGER_FORMAT
        } else if v.change_setup.is_some() {
            SETUP_FORMAT
        } else if !profile.points.is_empty() {
            POINTS_FORMAT
        } else if !v.program.is_empty() {
            PROGRAM_FORMAT
        } else if profile.shape.is_empty() {
            NO_SHAPE_FORMAT
        } else {
            NO_PROGRAM_FORMAT
        },
        id: profile.id.clone(),
        kind: Family::Cnc.key().to_owned(),
        modified: profile.modified,
        name: v.name.clone(),
        output_format: v.output_format.key().to_owned(),
        work_area_mm: AreaJson {
            width: v.work_area.width.as_mm(),
            height: v.work_area.height.as_mm(),
        },
        z_travel_mm: v.z_travel.as_mm(),
        spindle_min_rpm: Some(u64::from(v.spindle_min.get())),
        spindle_max_rpm: u64::from(v.spindle_max.get()),
        max_rate_mm_min: v.max_rate.map(FeedMmMin::get),
        acceleration_mm_s2: v.acceleration.map(AccelMmS2::get),
        safe_height_mm: v.safe_height.as_mm(),
        connection: ConnectionJson {
            connector_address: v.connection.connector_address.clone(),
            controller_port: v.connection.controller_port.clone(),
            baud_rate: v.connection.baud_rate,
        },
        fixture_sets: Some(write_sets(&profile.fixture_sets)),
        change_height_mm: Some(v.change.change_height.as_mm()),
        spin_up_s: Some(v.change.spin_up.get()),
        probe: Some(v.change.probe),
        probe_plate_mm: Some(v.change.plate.get()),
        probe_feed_mm_min: Some(v.change.probe_feed.get()),
        probe_distance_mm: Some(v.change.probe_distance.as_mm()),
        shape: (!profile.shape.is_empty()).then_some(profile.shape),
        points: (!profile.points.is_empty()).then(|| profile.points.all().to_vec()),
        change_setup: v
            .change_setup
            .as_ref()
            .map(crate::change_setup_file::write_setup),
        changer: v.changer.as_deref().map(crate::changer_file::write_changer),
        travel_taken_mm: profile
            .travel_taken
            .map(|travel| [travel.width.as_mm(), travel.height.as_mm()]),
        tool_table: profile.tool_table.clone(),
        program_header: (!v.program.header.is_empty()).then(|| v.program.header.clone()),
        program_footer: (!v.program.footer.is_empty()).then(|| v.program.footer.clone()),
    })
}

/// Merges the incoming CNC record `incoming` against `local`, the record file `id` holds, by
/// this reader's outcome (criterion 2, ADR 0097 §4), the sets read by `read_sets`.
#[must_use]
pub fn merge_cnc_record(
    id: &str,
    incoming: &str,
    local: Option<&str>,
    read_sets: ReadSets,
) -> RecordMerge {
    let name = record_file_name(id);
    let read = |text: &str| {
        read_record(&name, text, read_sets)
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
mod tests;
