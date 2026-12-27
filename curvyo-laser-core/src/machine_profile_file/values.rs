//! The values a record's keys stand for in each format version.

use super::{
    Addon, AddonJson, BTreeSet, DefaultNumbers, FeedRate, FocusPulse, Head, HeadJson, OutputFormat,
    PowerPercent, RECORD_FORMAT_ADDONS, RECORD_FORMAT_DEFAULTS, RECORD_FORMAT_DIALECTS,
    RECORD_FORMAT_HEADS, RECORD_FORMAT_MOTION, RECORD_FORMAT_OUTPUT, RECORD_FORMAT_POWER_TEST,
    RECORD_FORMAT_PULSE, RECORD_FORMAT_SETS, RECORD_FORMAT_SPOT, RECORD_FORMAT_TRAVEL, ReadField,
    RecordError, RecordJson, read_addons, read_heads,
};
use crate::machine_profile::is_valid_work_side;

/// Air assist and the output format of a record of `version` (ADR 0065 §3): format 5 has
/// neither key and reads off and GRBL; format 6 has both, with a known output format.
pub(super) fn output_values(
    version: u64,
    record: &RecordJson,
) -> Result<(bool, OutputFormat), RecordError> {
    match (version, record.air_assist, record.output_format.as_deref()) {
        (RECORD_FORMAT_SETS, None, None) => Ok((false, OutputFormat::Grbl)),
        (RECORD_FORMAT_OUTPUT.., Some(air_assist), Some(format)) => OutputFormat::parse(format)
            .filter(|format| match format {
                OutputFormat::Grbl => true,
                OutputFormat::GrblHal => version >= RECORD_FORMAT_ADDONS,
                _ => version >= RECORD_FORMAT_DIALECTS,
            })
            .map(|format| (air_assist, format))
            .ok_or(RecordError::Damaged),
        _ => Err(RecordError::Damaged),
    }
}

/// The default pair of a record of `version` (`specs/0150` adrs.md decision 2): formats 5 and 6
/// have neither key and read the built-in pair limited to the max feed; formats 7 and 8 have both,
/// power 1 to 100 with one decimal, speed 1 to the record's max feed.
pub(super) fn default_values(
    version: u64,
    record: &RecordJson,
) -> Result<DefaultNumbers, RecordError> {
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
pub(super) fn focus_values(version: u64, record: &RecordJson) -> Result<FocusPulse, RecordError> {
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
pub(super) fn head_values(
    version: u64,
    stored: Option<Vec<HeadJson>>,
) -> Result<Vec<Head>, RecordError> {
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
pub(super) fn addon_values(
    version: u64,
    stored: Option<&[AddonJson]>,
) -> Result<Vec<Addon>, RecordError> {
    match stored {
        None => Ok(Vec::new()),
        Some(_) if version < RECORD_FORMAT_ADDONS => Err(RecordError::Damaged),
        Some(list) => read_addons(list).ok_or(RecordError::Damaged),
    }
}

/// The fields a record's `read_from_machine` and `entered_over_read` name; formats before 9 hold
/// no motion key and no list, a name this build does not know or a repeated one is damage.
pub(super) fn read_marks(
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
pub(super) fn names(marks: &BTreeSet<ReadField>) -> Option<Vec<String>> {
    (!marks.is_empty()).then(|| marks.iter().map(|f| f.name().to_owned()).collect())
}

/// The power test results of `record`: a key of them in a record older than 15, a curve that is
/// not ten entries, or a number out of range is damaged.
pub(super) fn power_test_values(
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

/// The travel taken of a record of `version`: a key below format 16 or a side outside the work
/// area range is damaged.
pub(super) fn travel_values(
    version: u64,
    stored: Option<[f64; 2]>,
) -> Result<Option<curvyo_document_core::DocumentSize>, RecordError> {
    match stored {
        None => Ok(None),
        Some(_) if version < RECORD_FORMAT_TRAVEL => Err(RecordError::Damaged),
        Some([x, y]) if is_valid_work_side(x) && is_valid_work_side(y) => {
            Ok(Some(curvyo_document_core::DocumentSize::from_mm(x, y)))
        }
        Some(_) => Err(RecordError::Damaged),
    }
}
