//! Reads and writes one machine profile record and the last-pick file (ADR 0038 §2, §3, §6), on
//! the shared record envelope (ADR 0055 §7).

use curvyo_document_core::DocumentSize;
use curvyo_library_core::{MachineShape, ProgramLines, limited};
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::machine_profile::{
    Acceleration, BaudRate, Connection, DefaultNumbers, FeedRate, FocusPulse, MAX_CONNECTION_CHARS,
    MachineProfile, OriginCorner, OutputFormat, PowerValue, ProfileValues, PulseMs, PulsePermille,
    is_valid_name, is_valid_work_side,
};
use crate::machine_profile_addons::{Addon, AddonJson, read_addons, write_addons};
use crate::machine_profile_heads::{Head, HeadJson, read_heads, write_heads};
use crate::machine_profile_read::ReadField;
use crate::machine_profile_sets::{SetJson, read_sets, write_sets};
use crate::material::PowerPercent;
use crate::record_envelope::{EnvelopeError, open, pretty, record_id};

/// The record format this build reads up to: 14 adds `points`, the named points of the machine
/// in machine millimetres (`specs/3q0n` slice 4c, ADR sznq), written only when there are points
/// (otherwise the record is written as 13, 12 or 11 as before) and damaged in an older record.
/// 13 adds `program_header` and `program_footer`, the
/// free header and footer lines of the job file (ADR hg07), each written only when not empty; a
/// record is written as 13 only when it has lines (otherwise as 12 or 11 by its answers), and
/// either key in an older record is damaged. 12 adds `shape`, the setup assistant's answers
/// (`specs/3q0n-machine-setup-and-jog`, ADR s0nm), after `addons`; a record is written as 12 only
/// when it has answers (otherwise as 11, so an older build keeps reading what the assistant never
/// touched), and a `shape` key in a format 11 record is damaged. 11 lets a head carry `spot_mm` after its max feed, written
/// only when set (`specs/qg91-machine-heads` adrs H9, H12), and adds `addons` after `heads` and
/// the output format `grblhal` (adrs H13, H14; `addons` written only when not empty, so a record
/// without add-ons keeps its text); a format 10 record with any of them is damaged.
/// 10 adds `heads` after `entered_over_read` (always written,
/// `[]` when empty; `specs/qg91-machine-heads` adrs H1); formats 5 to 9 read no heads and a
/// `heads` key in one of them is damaged. 9 adds `rapid_x_mm_min`, `rapid_y_mm_min`,
/// `acceleration_x_mm_s2`, `acceleration_y_mm_s2` (each only when set) and `read_from_machine`
/// (the names of the fields the last Read from machine set, only when not empty) after the focus
/// pulse (`specs/0174` J17); formats 5 to 8 read them all absent and a key of them in a format 8
/// or older record is damaged. 8 adds `focus_pulse`, `focus_pulse_power_permille` and
/// `focus_pulse_length_ms` after the default pair (`specs/0118` adrs P7), always written; formats
/// 5 to 7 read the pulse's defaults. Format 7 added `default_power_pct` and `default_speed_mm_min`
/// after `output_format` (`specs/0150` adrs.md decision 2); formats 5 and 6 read the built-in
/// pair, the speed limited to the max feed. Format 6 added `air_assist` and `output_format` after
/// `motorised_z` (ADR 0065 §3). Format 5 holds the named `fixture_sets` (ADR 0060 §1), the only
/// home of a set: every set, fixture and job carries its record `id`, sets and fixtures carry
/// `locked`, and a set has no `active`. Formats 5 to 7 are still read (the missing values at their
/// defaults) and not rewritten on read; formats 1 to 4 are older and skipped (ADR 0060 §3).
pub const RECORD_FORMAT_VERSION: u64 = 15;
/// The record format of the power test results.
const RECORD_FORMAT_POWER_TEST: u64 = 15;
/// The record format of the named points: the last one before the power test.
const RECORD_FORMAT_NO_POWER_TEST: u64 = 14;
/// The record format of the machine's named points.
const RECORD_FORMAT_POINTS: u64 = 14;
/// The record format of the header and footer lines.
const RECORD_FORMAT_PROGRAM: u64 = 13;
/// The record format of a record without program lines: the last one before them.
const RECORD_FORMAT_NO_PROGRAM: u64 = 12;
/// The record format of the setup assistant's answers.
const RECORD_FORMAT_SHAPE: u64 = 12;
/// The record format of a record without answers: the last one before `shape`.
const RECORD_FORMAT_NO_SHAPE: u64 = 11;
/// The record format of a head's spot size.
const RECORD_FORMAT_SPOT: u64 = 11;
/// The record format of the add-ons and `grblhal`.
const RECORD_FORMAT_ADDONS: u64 = 11;
/// The record format of the heads.
const RECORD_FORMAT_HEADS: u64 = 10;
/// The record format of the Rapid and Acceleration fields.
const RECORD_FORMAT_MOTION: u64 = 9;
/// The record format of the focus pulse.
const RECORD_FORMAT_PULSE: u64 = 8;
/// The oldest record format this build reads: the named sets of format 5.
const RECORD_FORMAT_SETS: u64 = 5;
/// The record format of air assist and the output format (ADR 0065 §3).
const RECORD_FORMAT_OUTPUT: u64 = 6;
/// The record format of the default pair (`specs/0150`).
const RECORD_FORMAT_DEFAULTS: u64 = 7;
/// The oldest record format there is; formats from it below [`RECORD_FORMAT_VERSION`] are older.
const RECORD_FORMAT_FIRST: u64 = 1;
/// The format of `machine-choice.json`, unchanged by the record's formats.
const CHOICE_FORMAT_VERSION: u64 = 1;
/// The largest record text that is read, shared with the CNC record (ADR 0097 decision 2).
pub use curvyo_library_core::MAX_RECORD_BYTES;
/// The only machine family this build stores.
const KIND_LASER: &str = "laser";

/// Why a record was skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    /// Not a valid record of this format: skipped, counted, left untouched.
    #[error("the record is damaged")]
    Damaged,
    /// Written by a newer build: skipped and never overwritten (ADR 0004 §9).
    #[error("the record is from a newer version")]
    Newer,
    /// Of a format before 5: skipped, counted, left untouched, never read into sets (ADR 0060 §3).
    #[error("the record has an older format")]
    Older,
    /// A profile of another machine family (ADR 0097 §4): that family's reader reads it; skipped
    /// here without a notice and never written.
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
    work_area_mm: AreaJson,
    origin: OriginCorner,
    max_feed_mm_per_min: FeedRate,
    max_power: PowerValue,
    laser_mode: bool,
    motorised_z: bool,
    /// Format 6 only (ADR 0065 §3); in a format 5 record it is an unknown key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    air_assist: Option<bool>,
    /// Format 6 on, the spelling of an [`OutputFormat`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    output_format: Option<String>,
    /// Format 7 only (`specs/0150`): Default power in percent, one decimal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_power_pct: Option<f64>,
    /// Format 7 only: Default speed in mm/min, at most the max feed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_speed_mm_min: Option<u64>,
    /// Format 8 only (`specs/0118` adrs P7); in an older record it is an unknown key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    focus_pulse: Option<bool>,
    /// Format 8 only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    focus_pulse_power_permille: Option<PulsePermille>,
    /// Format 8 only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    focus_pulse_length_ms: Option<PulseMs>,
    /// Format 9 only, each written only when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rapid_x_mm_min: Option<FeedRate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rapid_y_mm_min: Option<FeedRate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acceleration_x_mm_s2: Option<Acceleration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acceleration_y_mm_s2: Option<Acceleration>,
    /// Format 9 only, written when not empty: the spellings of [`ReadField::name`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    read_from_machine: Option<Vec<String>>,
    /// Format 9 only, written when not empty: fields a hand edit overrode after a read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entered_over_read: Option<Vec<String>>,
    /// Format 10 on, always written (`[]` when empty); in an older record it is an unknown key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    heads: Option<Vec<HeadJson>>,
    /// Format 11 on, written when not empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    addons: Option<Vec<AddonJson>>,
    /// Format 12 on, written when not empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shape: Option<MachineShape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    points: Option<Vec<curvyo_library_core::ReferencePoint>>,
    /// Format 15 on, written when set: the lowest marking power in percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    power_floor: Option<f64>,
    /// Format 15 on, written when set: the first power that gets no darker in percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    power_saturation: Option<f64>,
    /// Format 15 on, written when any reading exists: ten readings in watts, `null` for a gap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    power_curve: Option<Vec<Option<f64>>>,
    /// Format 13 on, written when not empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    program_header: Option<Vec<String>>,
    /// Format 13 on, written when not empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    program_footer: Option<Vec<String>>,
    connection: ConnectionJson,
    fixture_sets: Vec<SetJson>,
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

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChoiceJson {
    format_version: u64,
    last_picked: String,
}

/// The profile the record file `file_name` holds.
///
/// # Errors
/// [`RecordError::OtherFamily`] for a `kind` of another family this build knows, whatever its
/// version (ADR 0097 §4); [`RecordError::Newer`] for a `format_version` above 8 or a `kind` this
/// build does not know; [`RecordError::Older`] for formats 1
/// to 4; [`RecordError::Damaged`] for a text over 256 KiB, a JSON or type error, a missing or
/// unknown key (`fixtures` included; `air_assist` or `output_format` in a format 5 record, a
/// default key in a format 5 or 6 record, a focus pulse key in a format 5 to 7 record), an
/// `output_format` this build does not know, a value out of its range (a Default speed above the
/// max feed among them), a `kind` that is not text, an id that differs from the file name, or
/// damaged fixture sets (ADR 0060 §2). A format 5 record reads air assist off and GRBL (ADR 0065
/// §3); formats 5 and 6 read the built-in default pair, formats 5 to 7 the focus pulse's
/// defaults. Nothing is written on read.
pub fn read_record(file_name: &str, text: &str) -> Result<MachineProfile, RecordError> {
    let (value, version) = open(
        text,
        MAX_RECORD_BYTES,
        RECORD_FORMAT_FIRST,
        RECORD_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => RecordError::Newer,
        EnvelopeError::OtherFamily(_) => RecordError::OtherFamily,
        EnvelopeError::TooLarge | EnvelopeError::NotJson | EnvelopeError::BadVersion => {
            RecordError::Damaged
        }
    })?;
    if version < RECORD_FORMAT_SETS {
        return Err(RecordError::Older);
    }
    let mut record: RecordJson = serde_json::from_value(value).map_err(|_| RecordError::Damaged)?;
    let (air_assist, output_format) = output_values(version, &record)?;
    let defaults = default_values(version, &record)?;
    let focus_pulse = focus_values(version, &record)?;
    let (read_from_machine, entered_over_read) = read_marks(version, &record)?;
    let heads = head_values(version, record.heads.take())?;
    let addons = addon_values(version, record.addons.as_deref())?;
    let shape = match record.shape {
        Some(_) if version < RECORD_FORMAT_SHAPE => return Err(RecordError::Damaged),
        shape => shape.unwrap_or_default(),
    };
    let points = match record.points.take() {
        None => curvyo_library_core::ReferencePoints::default(),
        Some(_) if version < RECORD_FORMAT_POINTS => return Err(RecordError::Damaged),
        Some(list) => {
            curvyo_library_core::ReferencePoints::read(list).ok_or(RecordError::Damaged)?
        }
    };
    let power_test = power_test_values(version, &record)?;
    let program = match (record.program_header.take(), record.program_footer.take()) {
        (None, None) => ProgramLines::default(),
        _ if version < RECORD_FORMAT_PROGRAM => return Err(RecordError::Damaged),
        (header, footer) => ProgramLines {
            header: limited(header.unwrap_or_default()),
            footer: limited(footer.unwrap_or_default()),
        },
    };
    let fixture_sets = read_sets(record.fixture_sets).ok_or(RecordError::Damaged)?;
    let valid = record_id(file_name) == Some(record.id.as_str())
        && record.kind == KIND_LASER
        && is_valid_name(&record.name)
        && is_valid_work_side(record.work_area_mm.width)
        && is_valid_work_side(record.work_area_mm.height)
        && record.connection.connector_address.chars().count() <= MAX_CONNECTION_CHARS
        && record.connection.controller_port.chars().count() <= MAX_CONNECTION_CHARS;
    if !valid {
        return Err(RecordError::Damaged);
    }
    Ok(MachineProfile {
        id: record.id,
        modified: record.modified,
        values: ProfileValues {
            name: record.name,
            origin: record.origin,
            max_feed: record.max_feed_mm_per_min,
            max_power: record.max_power,
            laser_mode: record.laser_mode,
            motorised_z: record.motorised_z,
            air_assist,
            output_format,
            defaults,
            focus_pulse,
            rapid_x: record.rapid_x_mm_min,
            rapid_y: record.rapid_y_mm_min,
            acceleration_x: record.acceleration_x_mm_s2,
            acceleration_y: record.acceleration_y_mm_s2,
            heads,
            addons,
            program,
        },
        work_area: DocumentSize::from_mm(record.work_area_mm.width, record.work_area_mm.height),
        connection: Connection {
            connector_address: record.connection.connector_address,
            controller_port: record.connection.controller_port,
            baud_rate: record.connection.baud_rate,
        },
        shape,
        points,
        power_test,
        fixture_sets,
        read_from_machine,
        entered_over_read,
    })
}

/// Air assist and the output format of a record of `version` (ADR 0065 §3): format 5 has
/// neither key and reads off and GRBL; format 6 has both, with a known output format.
fn output_values(version: u64, record: &RecordJson) -> Result<(bool, OutputFormat), RecordError> {
    match (version, record.air_assist, record.output_format.as_deref()) {
        (RECORD_FORMAT_SETS, None, None) => Ok((false, OutputFormat::Grbl)),
        (RECORD_FORMAT_OUTPUT.., Some(air_assist), Some(format)) => OutputFormat::parse(format)
            .filter(|format| *format == OutputFormat::Grbl || version >= RECORD_FORMAT_ADDONS)
            .map(|format| (air_assist, format))
            .ok_or(RecordError::Damaged),
        _ => Err(RecordError::Damaged),
    }
}

/// The default pair of a record of `version` (`specs/0150` adrs.md decision 2): formats 5 and 6
/// have neither key and read the built-in pair limited to the max feed; formats 7 and 8 have both,
/// power 1 to 100 with one decimal, speed 1 to the record's max feed.
fn default_values(version: u64, record: &RecordJson) -> Result<DefaultNumbers, RecordError> {
    let max_feed = record.max_feed_mm_per_min;
    match (
        version,
        record.default_power_pct,
        record.default_speed_mm_min,
    ) {
        (RECORD_FORMAT_SETS | RECORD_FORMAT_OUTPUT, None, None) => {
            Ok(DefaultNumbers::BUILT_IN.limited_to(max_feed))
        }
        (RECORD_FORMAT_DEFAULTS.., Some(power), Some(speed)) => {
            let power = PowerPercent::from_percent(power).ok_or(RecordError::Damaged)?;
            let speed = FeedRate::new(speed)
                .filter(|speed| speed.get() <= max_feed.get())
                .ok_or(RecordError::Damaged)?;
            Ok(DefaultNumbers { power, speed })
        }
        _ => Err(RecordError::Damaged),
    }
}

/// The focus pulse of a record of `version` (`specs/0118` adrs P7): formats 5 to 7 have none of
/// its keys and read the defaults (off, 1 %, 300 ms); format 8 has all three.
fn focus_values(version: u64, record: &RecordJson) -> Result<FocusPulse, RecordError> {
    let keys = (
        record.focus_pulse,
        record.focus_pulse_power_permille,
        record.focus_pulse_length_ms,
    );
    match (version, keys) {
        (RECORD_FORMAT_SETS..=RECORD_FORMAT_DEFAULTS, (None, None, None)) => {
            Ok(FocusPulse::default())
        }
        (RECORD_FORMAT_PULSE.., (Some(on), Some(power), Some(length))) => {
            Ok(FocusPulse { on, power, length })
        }
        _ => Err(RecordError::Damaged),
    }
}

/// The heads of a record of `version`: formats 5 to 9 have no key and read none; format 10 has the
/// list, every head valid; a spot size needs format 11.
fn head_values(version: u64, stored: Option<Vec<HeadJson>>) -> Result<Vec<Head>, RecordError> {
    let early_spot = version < RECORD_FORMAT_SPOT
        && stored
            .as_ref()
            .is_some_and(|list| list.iter().any(HeadJson::has_spot));
    if early_spot {
        return Err(RecordError::Damaged);
    }
    match (version >= RECORD_FORMAT_HEADS, stored) {
        (false, None) => Ok(Vec::new()),
        (true, Some(list)) => read_heads(list).ok_or(RecordError::Damaged),
        _ => Err(RecordError::Damaged),
    }
}

/// The add-ons of a record of `version`: none before format 11, every one valid from it.
fn addon_values(version: u64, stored: Option<&[AddonJson]>) -> Result<Vec<Addon>, RecordError> {
    match stored {
        None => Ok(Vec::new()),
        Some(_) if version < RECORD_FORMAT_ADDONS => Err(RecordError::Damaged),
        Some(list) => read_addons(list).ok_or(RecordError::Damaged),
    }
}

/// The fields a record's `read_from_machine` and `entered_over_read` name; formats before 9 hold
/// no motion key and no list, a name this build does not know or a repeated one is damage.
fn read_marks(
    version: u64,
    record: &RecordJson,
) -> Result<(BTreeSet<ReadField>, BTreeSet<ReadField>), RecordError> {
    let motion = record.rapid_x_mm_min.is_some()
        || record.rapid_y_mm_min.is_some()
        || record.acceleration_x_mm_s2.is_some()
        || record.acceleration_y_mm_s2.is_some()
        || record.read_from_machine.is_some()
        || record.entered_over_read.is_some();
    if version < RECORD_FORMAT_MOTION {
        return if motion {
            Err(RecordError::Damaged)
        } else {
            Ok((BTreeSet::new(), BTreeSet::new()))
        };
    }
    let set = |names: &Option<Vec<String>>| {
        let mut marks = BTreeSet::new();
        for name in names.iter().flatten() {
            let field = ReadField::parse(name).ok_or(RecordError::Damaged)?;
            if !marks.insert(field) {
                return Err(RecordError::Damaged);
            }
        }
        Ok(marks)
    };
    let (read, over) = (
        set(&record.read_from_machine)?,
        set(&record.entered_over_read)?,
    );
    if read.intersection(&over).next().is_some() {
        return Err(RecordError::Damaged);
    }
    Ok((read, over))
}

/// The names of `marks` for the record, `None` when empty.
fn names(marks: &BTreeSet<ReadField>) -> Option<Vec<String>> {
    (!marks.is_empty()).then(|| marks.iter().map(|f| f.name().to_owned()).collect())
}

/// The power test results of `record`: a key of them in a record older than 15, a curve that is
/// not ten entries, or a number out of range is damaged.
fn power_test_values(
    version: u64,
    record: &RecordJson,
) -> Result<crate::power_curve::PowerTest, RecordError> {
    let present = record.power_floor.is_some()
        || record.power_saturation.is_some()
        || record.power_curve.is_some();
    if present && version < RECORD_FORMAT_POWER_TEST {
        return Err(RecordError::Damaged);
    }
    let mut curve = [None; crate::power_curve::CURVE_STEPS];
    if let Some(list) = &record.power_curve {
        if list.len() != curve.len() {
            return Err(RecordError::Damaged);
        }
        curve.copy_from_slice(list);
    }
    let test = crate::power_curve::PowerTest {
        floor: record.power_floor,
        saturation: record.power_saturation,
        curve,
    };
    if test.is_valid() {
        Ok(test)
    } else {
        Err(RecordError::Damaged)
    }
}

/// The canonical text of a record, format 11 (12 with answers) with `heads` after the read marks and `air_assist`, `output_format`,
/// `default_power_pct`, `default_speed_mm_min` and the three focus pulse keys after `motorised_z`
/// and its `fixture_sets` after `connection` (ADR 0060 §1, §4; ADR 0065 §3; `specs/0150`;
/// `specs/0118` adrs P7): fixed key order, two-space indent, trailing newline, so read, write,
/// read is the identity.
#[must_use]
pub fn write_record(profile: &MachineProfile) -> String {
    let record = RecordJson {
        format_version: if !profile.power_test.is_empty() {
            RECORD_FORMAT_VERSION
        } else if !profile.points.is_empty() {
            RECORD_FORMAT_NO_POWER_TEST
        } else if !profile.values.program.is_empty() {
            RECORD_FORMAT_PROGRAM
        } else if profile.shape.is_empty() {
            RECORD_FORMAT_NO_SHAPE
        } else {
            RECORD_FORMAT_NO_PROGRAM
        },
        id: profile.id.clone(),
        kind: KIND_LASER.to_owned(),
        modified: profile.modified,
        name: profile.values.name.clone(),
        work_area_mm: AreaJson {
            width: profile.work_area.width.as_mm(),
            height: profile.work_area.height.as_mm(),
        },
        origin: profile.values.origin,
        max_feed_mm_per_min: profile.values.max_feed,
        max_power: profile.values.max_power,
        laser_mode: profile.values.laser_mode,
        motorised_z: profile.values.motorised_z,
        air_assist: Some(profile.values.air_assist),
        output_format: Some(profile.values.output_format.as_str().to_owned()),
        default_power_pct: Some(profile.values.defaults.power.percent()),
        default_speed_mm_min: Some(profile.values.defaults.speed.get().into()),
        focus_pulse: Some(profile.values.focus_pulse.on),
        focus_pulse_power_permille: Some(profile.values.focus_pulse.power),
        focus_pulse_length_ms: Some(profile.values.focus_pulse.length),
        rapid_x_mm_min: profile.values.rapid_x,
        rapid_y_mm_min: profile.values.rapid_y,
        acceleration_x_mm_s2: profile.values.acceleration_x,
        acceleration_y_mm_s2: profile.values.acceleration_y,
        read_from_machine: names(&profile.read_from_machine),
        entered_over_read: names(&profile.entered_over_read),
        heads: Some(write_heads(&profile.values.heads)),
        addons: (!profile.values.addons.is_empty()).then(|| write_addons(&profile.values.addons)),
        shape: (!profile.shape.is_empty()).then_some(profile.shape),
        points: (!profile.points.is_empty()).then(|| profile.points.all().to_vec()),
        power_floor: profile.power_test.floor,
        power_saturation: profile.power_test.saturation,
        power_curve: profile
            .power_test
            .curve
            .iter()
            .any(Option::is_some)
            .then(|| profile.power_test.curve.to_vec()),
        program_header: (!profile.values.program.header.is_empty())
            .then(|| profile.values.program.header.clone()),
        program_footer: (!profile.values.program.footer.is_empty())
            .then(|| profile.values.program.footer.clone()),
        connection: ConnectionJson {
            connector_address: profile.connection.connector_address.clone(),
            controller_port: profile.connection.controller_port.clone(),
            baud_rate: profile.connection.baud_rate,
        },
        fixture_sets: write_sets(&profile.fixture_sets),
    };
    pretty(&record)
}

/// The profile id `machine-choice.json` names as last picked; `None` for a missing, damaged or
/// newer file.
#[must_use]
pub fn read_choice(text: &str) -> Option<String> {
    serde_json::from_str::<ChoiceJson>(text)
        .ok()
        .filter(|choice| choice.format_version == CHOICE_FORMAT_VERSION)
        .map(|choice| choice.last_picked)
}

/// The text of `machine-choice.json` naming `id`.
#[must_use]
pub fn write_choice(id: &str) -> String {
    pretty(&ChoiceJson {
        format_version: CHOICE_FORMAT_VERSION,
        last_picked: id.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record_envelope::record_file_name;

    const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

    /// The two default keys as a format 8 record writes them for the built-in pair.
    const PAIR: &str = "  \"default_power_pct\": 10.0,\n  \"default_speed_mm_min\": 1000,\n";
    /// The three focus pulse keys a format 8 record writes for the defaults.
    const HEADS_KEY: &str = "  \"heads\": [],\n";
    const FOCUS_KEYS: &str = "  \"focus_pulse\": false,\n  \"focus_pulse_power_permille\": 10,\n  \"focus_pulse_length_ms\": 300,\n";

    #[test]
    fn a_new_profile_writes_format_11_with_empty_sets_and_reads_back() {
        let mut profile = MachineProfile::generic_laser();
        ID.clone_into(&mut profile.id);
        let text = write_record(&profile);
        assert!(text.starts_with("{\n  \"format_version\": 11,"));
        assert!(text.contains(&format!(
            "  \"motorised_z\": false,\n  \"air_assist\": false,\n  \"output_format\": \"grbl\",\n{PAIR}{FOCUS_KEYS}  \"heads\": [],\n  \"connection\""
        )));
        assert!(text.ends_with("  },\n  \"fixture_sets\": []\n}\n"));
        assert_eq!(read_record(&record_file_name(ID), &text), Ok(profile));
    }

    #[test]
    fn formats_1_to_4_are_older_and_above_11_newer() {
        let mut profile = MachineProfile::generic_laser();
        ID.clone_into(&mut profile.id);
        let text = write_record(&profile);
        let name = record_file_name(ID);
        for version in 1..=4 {
            let older = text.replacen(
                "\"format_version\": 11",
                &format!("\"format_version\": {version}"),
                1,
            );
            assert_eq!(read_record(&name, &older), Err(RecordError::Older));
        }
        let newer = text.replacen("\"format_version\": 11", "\"format_version\": 16", 1);
        assert_eq!(read_record(&name, &newer), Err(RecordError::Newer));
        let zero = text.replacen("\"format_version\": 11", "\"format_version\": 0", 1);
        assert_eq!(read_record(&name, &zero), Err(RecordError::Damaged));
    }

    #[test]
    fn format_5_reads_air_assist_off_and_grbl_and_refuses_either_new_key() {
        let mut profile = MachineProfile::generic_laser();
        ID.clone_into(&mut profile.id);
        profile.values.air_assist = true;
        let text = write_record(&profile)
            .replacen(PAIR, "", 1)
            .replacen(HEADS_KEY, "", 1)
            .replacen(FOCUS_KEYS, "", 1);
        let name = record_file_name(ID);
        let five = text
            .replacen("\"format_version\": 11", "\"format_version\": 5", 1)
            .replacen(
                "  \"air_assist\": true,\n  \"output_format\": \"grbl\",\n",
                "",
                1,
            );
        let read = read_record(&name, &five).unwrap();
        assert!(!read.values.air_assist);
        assert_eq!(read.values.output_format, OutputFormat::Grbl);
        let six = text.replacen("\"format_version\": 11", "\"format_version\": 6", 1);
        for key in [
            "  \"air_assist\": true,\n",
            "  \"output_format\": \"grbl\",\n",
        ] {
            let with_key = six
                .replacen("\"format_version\": 6", "\"format_version\": 5", 1)
                .replacen(key, "", 1);
            assert_eq!(
                read_record(&name, &with_key),
                Err(RecordError::Damaged),
                "{key}"
            );
            let without = six.replacen(key, "", 1);
            assert_eq!(
                read_record(&name, &without),
                Err(RecordError::Damaged),
                "{key}"
            );
        }
        let marlin = six.replacen("\"grbl\"", "\"marlin\"", 1);
        assert_eq!(read_record(&name, &marlin), Err(RecordError::Damaged));
        assert_eq!(read_record(&name, &six).unwrap().values, profile.values);
    }

    #[test]
    fn format_8_round_trips_the_focus_pulse_and_older_formats_read_its_defaults() {
        let mut profile = MachineProfile::generic_laser();
        ID.clone_into(&mut profile.id);
        profile.values.focus_pulse = FocusPulse {
            on: true,
            power: PulsePermille::new(25).unwrap(),
            length: PulseMs::new(500).unwrap(),
        };
        let text = write_record(&profile);
        let name = record_file_name(ID);
        assert!(text.contains(
            "  \"focus_pulse\": true,\n  \"focus_pulse_power_permille\": 25,\n  \"focus_pulse_length_ms\": 500,\n"
        ));
        assert_eq!(read_record(&name, &text), Ok(profile.clone()));
        let keys = "  \"focus_pulse\": true,\n  \"focus_pulse_power_permille\": 25,\n  \"focus_pulse_length_ms\": 500,\n";
        let seven = text
            .replacen("\"format_version\": 11", "\"format_version\": 7", 1)
            .replacen(HEADS_KEY, "", 1)
            .replacen(keys, "", 1);
        assert_eq!(
            read_record(&name, &seven).unwrap().values.focus_pulse,
            FocusPulse::default()
        );
        for key in keys.split_inclusive('\n') {
            let missing = text.replacen(key, "", 1);
            assert_eq!(
                read_record(&name, &missing),
                Err(RecordError::Damaged),
                "{key}"
            );
            let stray = text
                .replacen("\"format_version\": 11", "\"format_version\": 7", 1)
                .replacen(keys, key, 1);
            assert_eq!(
                read_record(&name, &stray),
                Err(RecordError::Damaged),
                "{key}"
            );
        }
        for (from, to) in [
            (
                "\"focus_pulse_power_permille\": 25",
                "\"focus_pulse_power_permille\": 0",
            ),
            (
                "\"focus_pulse_power_permille\": 25",
                "\"focus_pulse_power_permille\": 51",
            ),
            (
                "\"focus_pulse_length_ms\": 500",
                "\"focus_pulse_length_ms\": 49",
            ),
            (
                "\"focus_pulse_length_ms\": 500",
                "\"focus_pulse_length_ms\": 2001",
            ),
            ("\"focus_pulse\": true", "\"focus_pulse\": \"on\""),
        ] {
            let bad = text.replacen(from, to, 1);
            assert_eq!(read_record(&name, &bad), Err(RecordError::Damaged), "{to}");
        }
    }

    #[test]
    fn s1b_c13_the_answers_make_a_format_12_record_and_round_trip() {
        use curvyo_library_core::{Answer, Drive};
        let mut profile = MachineProfile::generic_laser();
        ID.clone_into(&mut profile.id);
        let name = record_file_name(ID);
        assert!(write_record(&profile).starts_with("{\n  \"format_version\": 11,"));
        assert!(!write_record(&profile).contains("shape"));
        assert!(profile.shape.set("drive_x", "belt") && profile.shape.set("kinematics", "unknown"));
        let text = write_record(&profile);
        assert!(text.starts_with("{\n  \"format_version\": 12,"));
        assert!(text.contains("\"shape\": {\n    \"drive_x\": \"belt\","));
        let read = read_record(&name, &text).unwrap();
        assert_eq!(read, profile);
        assert_eq!(read.shape.drive_x, Some(Answer::Known(Drive::Belt)));
        assert_eq!(write_record(&read), text, "read, write is the identity");
        let eleven = text.replacen("\"format_version\": 12", "\"format_version\": 11", 1);
        assert_eq!(read_record(&name, &eleven), Err(RecordError::Damaged));
        let bad = text.replacen("\"belt\"", "\"magic\"", 1);
        assert_eq!(read_record(&name, &bad), Err(RecordError::Damaged));
    }

    #[test]
    fn s4c_c13_points_make_a_format_14_record_written_only_with_points_and_round_trip() {
        use curvyo_library_core::{MachineMm, ReferencePoint};
        let mut profile = MachineProfile::generic_laser();
        ID.clone_into(&mut profile.id);
        let name = record_file_name(ID);
        let plain = write_record(&profile);
        assert!(plain.starts_with("{\n  \"format_version\": 11,") && !plain.contains("points"));
        profile
            .points
            .add(ReferencePoint {
                name: "Corner".to_owned(),
                x: MachineMm(-10.0),
                y: MachineMm(-20.0),
                z: None,
            })
            .unwrap();
        let text = write_record(&profile);
        assert!(text.starts_with("{\n  \"format_version\": 14,"), "{text}");
        assert!(text.contains("\"points\": ["));
        assert!(!text.contains("\"z\""), "a point without Z writes no Z");
        let read = read_record(&name, &text).unwrap();
        assert_eq!(read, profile);
        assert_eq!(write_record(&read), text, "read, write is the identity");
        let thirteen = text.replacen("\"format_version\": 14", "\"format_version\": 13", 1);
        assert_eq!(read_record(&name, &thirteen), Err(RecordError::Damaged));
        assert!(read_record(&name, &plain).unwrap().points.is_empty());
    }

    #[test]
    fn the_choice_file_round_trips() {
        let text = write_choice(ID);
        assert_eq!(
            text,
            format!("{{\n  \"format_version\": 1,\n  \"last_picked\": \"{ID}\"\n}}\n")
        );
        assert_eq!(read_choice(&text).as_deref(), Some(ID));
        assert_eq!(read_choice("{"), None);
        assert_eq!(
            read_choice(r#"{"format_version": 2, "last_picked": "x"}"#),
            None
        );
    }
}
