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
use crate::profile::{CncProfile, CncValues};
use crate::tool_change::ToolChange;
use crate::units::{AccelMmS2, FeedMmMin, PlateMm, ProbeFeedMmMin, Rpm, SpinUpS};

/// The record format this build reads up to: 19 adds `changer`, the tool changer (`specs/3q0n`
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
pub const RECORD_FORMAT_VERSION: u64 = 19;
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
    let (id, modified, values) = values_of(json, version).ok_or(RecordError::Damaged)?;
    Ok(CncProfile {
        id,
        modified,
        values,
        shape,
        points,
        fixture_sets,
    })
}

/// The record text of `profile`, its sets written by `write_sets`: canonical, so read, write,
/// read is the identity.
#[must_use]
pub fn write_record(profile: &CncProfile, write_sets: WriteSets) -> String {
    let v = &profile.values;
    pretty(&RecordJson {
        format_version: if v.changer.is_some() {
            RECORD_FORMAT_VERSION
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
mod tests {
    use super::*;
    use crate::builtins::GENERIC_GRBL_ROUTER;

    const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

    fn user() -> CncProfile {
        let mut profile = GENERIC_GRBL_ROUTER.profile();
        profile.id = ID.to_owned();
        profile.modified = 1_700_000_000_000;
        profile.values.name = "My router".to_owned();
        profile.values.connection.connector_address = "192.168.1.20:7461".to_owned();
        profile
    }

    /// The test double of the laser's set reader (the real one is passed in by the editor,
    /// `curvyo-editor-wasm/src/session/cnc/tests.rs`): sets of id, name and Lock, no fixtures;
    /// an empty name is damage.
    #[allow(clippy::needless_pass_by_value, reason = "the shape of `ReadSets`")]
    fn read_sets(value: serde_json::Value) -> Option<Vec<FixtureSetRecord>> {
        value
            .as_array()?
            .iter()
            .map(|set| {
                let text = |key: &str| set.get(key).and_then(serde_json::Value::as_str);
                let name = text("name").filter(|name| !name.is_empty())?;
                Some(FixtureSetRecord {
                    id: text("id")?.to_owned(),
                    name: name.to_owned(),
                    locked: set.get("locked")?.as_bool()?,
                    fixtures: Vec::new(),
                })
            })
            .collect()
    }

    /// The test double of the laser's set writer.
    fn write_sets(sets: &[FixtureSetRecord]) -> serde_json::Value {
        sets.iter()
            .map(|set| serde_json::json!({"id": set.id, "name": set.name, "locked": set.locked}))
            .collect()
    }

    fn read_text(file_name: &str, text: &str) -> Result<CncProfile, RecordError> {
        read_record(file_name, text, read_sets)
    }

    fn write_text(profile: &CncProfile) -> String {
        write_record(profile, write_sets)
    }

    /// `specs/0161-cnc-output` criterion 22: a CNC record holds fixture sets.
    fn sets() -> Vec<FixtureSetRecord> {
        let text =
            r#"[{"id": "00000000-0000-4000-8000-000000000001", "name": "Bed", "locked": false}]"#;
        read_sets(serde_json::from_str(text).unwrap()).unwrap()
    }

    #[test]
    fn a_format_10_record_holds_fixture_sets_and_a_format_9_record_none() {
        let mut profile = user();
        profile.fixture_sets = sets();
        let text = write_text(&profile);
        assert!(text.contains("\"format_version\": 14"), "{text}");
        let read = read_text(&record_file_name(ID), &text).unwrap();
        assert_eq!(read.fixture_sets, profile.fixture_sets);
        assert_eq!(write_text(&read), text);
        assert_eq!(MAX_RECORD_BYTES, 256 * 1024, "the shared limit");
        let mut nine = serde_json::from_str::<serde_json::Value>(&write_text(&user())).unwrap();
        nine["format_version"] = 9.into();
        let fields = nine.as_object_mut().unwrap();
        let _ = fields.remove("fixture_sets");
        let _ = fields.remove("spindle_min_rpm");
        for key in CHANGE_KEYS {
            let _ = fields.remove(key);
        }
        let nine = serde_json::to_string(&nine).unwrap();
        let read = read_text(&record_file_name(ID), &nine).unwrap();
        assert_eq!(read.fixture_sets, []);
        let damaged = text.replace("\"Bed\"", "\"\"");
        assert_eq!(
            read_text(&record_file_name(ID), &damaged),
            Err(RecordError::Damaged),
            "a set without a name"
        );
    }

    const CHANGE_KEYS: [&str; 6] = [
        "change_height_mm",
        "spin_up_s",
        "probe",
        "probe_plate_mm",
        "probe_feed_mm_min",
        "probe_distance_mm",
    ];

    /// `specs/0161-cnc-output` criterion 82: format 11 holds the change values; a format 10
    /// record reads as Probe off, Change height 30 mm (held to the Z travel), Spin-up 3 s.
    #[test]
    fn c82_a_format_11_record_holds_the_change_values_and_format_10_reads_the_defaults() {
        let mut profile = user();
        profile.values.change.probe = true;
        profile.values.change.plate = crate::units::PlateMm::new(12.5).unwrap();
        let text = write_text(&profile);
        for key in CHANGE_KEYS {
            assert!(text.contains(&format!("\"{key}\"")), "{key}");
        }
        assert_eq!(read_text(&record_file_name(ID), &text).unwrap(), profile);
        let mut ten = serde_json::from_str::<serde_json::Value>(&text).unwrap();
        ten["format_version"] = 10.into();
        ten["z_travel_mm"] = 20.0.into();
        let with_keys = serde_json::to_string(&ten).unwrap();
        assert_eq!(
            read_text(&record_file_name(ID), &with_keys),
            Err(RecordError::Damaged),
            "a change key below format 11"
        );
        let fields = ten.as_object_mut().unwrap();
        let _ = fields.remove("spindle_min_rpm");
        for key in CHANGE_KEYS {
            let _ = fields.remove(key);
        }
        let ten = serde_json::to_string(&ten).unwrap();
        let read = read_text(&record_file_name(ID), &ten).unwrap();
        assert!(!read.values.change.probe);
        assert_eq!(read.values.change.change_height.as_mm(), 20.0);
        assert_eq!(read.values.change.spin_up.get(), 3.0);
        let mut missing = serde_json::from_str::<serde_json::Value>(&text).unwrap();
        let _ = missing.as_object_mut().unwrap().remove("spin_up_s");
        let missing = serde_json::to_string(&missing).unwrap();
        assert_eq!(
            read_text(&record_file_name(ID), &missing),
            Err(RecordError::Damaged)
        );
    }

    #[test]
    fn a_record_writes_format_14_of_kind_cnc_and_reads_back() {
        let mut profile = user();
        profile.values.output_format = OutputFormat::LinuxCnc;
        let text = write_text(&profile);
        assert!(text.contains("\"format_version\": 14"), "{text}");
        assert!(text.contains("\"output_format\": \"linuxcnc\""), "{text}");
        assert!(text.contains("\"kind\": \"cnc\""));
        let read = read_text(&record_file_name(ID), &text).unwrap();
        assert_eq!(read, profile);
        assert_eq!(write_text(&read), text);
    }

    /// `specs/hhhm-cnc-materials` criterion 10: format 13 holds the spindle minimum; an earlier
    /// record reads 0 and refuses the key; a minimum above the maximum is damage; equal is fine.
    #[test]
    fn c10_format_13_holds_the_spindle_minimum_and_earlier_records_read_0() {
        let mut profile = user();
        profile.values.spindle_min = Rpm::new(2_000).unwrap();
        profile.values.spindle_max = Rpm::new(24_000).unwrap();
        let text = write_text(&profile);
        assert!(text.contains("\"spindle_min_rpm\": 2000"), "{text}");
        let name = record_file_name(ID);
        assert_eq!(read_text(&name, &text).unwrap(), profile);
        let twelve = text.replace("\"format_version\": 14", "\"format_version\": 12");
        assert_eq!(
            read_text(&name, &twelve),
            Err(RecordError::Damaged),
            "the key below 13"
        );
        let without = twelve.replace("  \"spindle_min_rpm\": 2000,\n", "");
        assert_eq!(
            read_text(&name, &without).unwrap().values.spindle_min.get(),
            0
        );
        let missing = text.replace("  \"spindle_min_rpm\": 2000,\n", "");
        assert_eq!(
            read_text(&name, &missing),
            Err(RecordError::Damaged),
            "required from 13"
        );
        let above = text.replace("\"spindle_min_rpm\": 2000", "\"spindle_min_rpm\": 24001");
        assert_eq!(read_text(&name, &above), Err(RecordError::Damaged));
        let equal = text.replace("\"spindle_min_rpm\": 2000", "\"spindle_min_rpm\": 24000");
        assert_eq!(
            read_text(&name, &equal).unwrap().values.spindle_min.get(),
            24_000
        );
    }

    #[test]
    fn s1b_c13_the_answers_make_a_format_15_record_and_round_trip() {
        let mut profile = user();
        let name = record_file_name(ID);
        let plain = write_text(&profile);
        assert!(plain.contains("\"format_version\": 14") && !plain.contains("shape"));
        assert!(
            profile.shape.set("rigidity", "rigid") && profile.shape.set("drive_z", "ball_screw")
        );
        let text = write_text(&profile);
        assert!(text.contains("\"format_version\": 15"), "{text}");
        assert!(text.contains("\"shape\": {"));
        let read = read_text(&name, &text).unwrap();
        assert_eq!(read, profile);
        assert_eq!(write_text(&read), text);
        let fourteen = text.replace("\"format_version\": 15", "\"format_version\": 14");
        assert_eq!(read_text(&name, &fourteen), Err(RecordError::Damaged));
    }

    #[test]
    fn s4c_c13_points_make_a_format_17_record_written_only_with_points_and_round_trip() {
        use curvyo_library_core::{MachineMm, ReferencePoint};
        let mut profile = user();
        let name = record_file_name(ID);
        let plain = write_text(&profile);
        assert!(plain.contains("\"format_version\": 14") && !plain.contains("points"));
        profile
            .points
            .add(ReferencePoint {
                name: "Sensor".to_owned(),
                x: MachineMm(-12.5),
                y: MachineMm(-30.0),
                z: Some(MachineMm(-5.0)),
            })
            .unwrap();
        let text = write_text(&profile);
        assert!(text.contains("\"format_version\": 17"), "{text}");
        assert!(text.contains("\"points\": ["));
        let read = read_text(&name, &text).unwrap();
        assert_eq!(read, profile);
        assert_eq!(write_text(&read), text);
        let sixteen = text.replace("\"format_version\": 17", "\"format_version\": 16");
        assert_eq!(read_text(&name, &sixteen), Err(RecordError::Damaged));
        // An older record opens unchanged, with no points.
        assert!(read_text(&name, &plain).unwrap().points.is_empty());
        let bad = text.replace("\"Sensor\"", "\"\"");
        assert_eq!(read_text(&name, &bad), Err(RecordError::Damaged));
    }

    #[test]
    fn another_family_a_damaged_and_a_newer_record_are_skipped() {
        let name = record_file_name(ID);
        let cutter = format!(r#"{{"format_version": 10, "id": "{ID}", "kind": "cutter"}}"#);
        assert_eq!(read_text(&name, &cutter), Err(RecordError::OtherFamily));
        let damaged = write_text(&user()).replace("\"grbl\"", "\"fanuc\"");
        assert_eq!(read_text(&name, &damaged), Err(RecordError::Damaged));
        let newer = write_text(&user()).replace("\"format_version\": 14", "\"format_version\": 20");
        assert_eq!(read_text(&name, &newer), Err(RecordError::Newer));
    }

    #[test]
    fn the_newer_record_wins_a_merge() {
        let local = user();
        let mut incoming = user();
        incoming.modified += 1;
        let (local, incoming) = (write_text(&local), write_text(&incoming));
        assert_eq!(
            merge_cnc_record(ID, &incoming, Some(&local), read_sets),
            RecordMerge::IncomingWins {
                loser: Some(local.clone())
            }
        );
    }
}
