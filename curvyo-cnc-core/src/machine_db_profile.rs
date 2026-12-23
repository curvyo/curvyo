//! Turns a machine database combination into a CNC machine profile (`specs/cac8` MS14, ADR 5wxg
//! decision 1), or into an error that names the offending field.

use curvyo_connector_core::machine_db::{
    Combination, Entry, EntryError, Kind, PickState, pick_state as state_of,
};
use curvyo_document_core::{DocumentSize, Length};

use crate::builtins::DEFAULT_BUILTIN;
use crate::gcode::OutputFormat;
use crate::profile::{CncProfile, MAX_NAME_CHARS, WORK_AREA_MM, Z_TRAVEL_MM};
use crate::tool_change::ToolChange;
use crate::units::{FeedMmMin, Rpm};

/// The format a database controller key names, `None` for a key this build does not write: never a
/// fallback. The database spells `smoothie` as `smoothieware`; `duet`, `uccnc`, `grblm3`, `grblstm`
/// and `generic` are left out on purpose until an entry needs one (MS14).
#[must_use]
pub fn output_format_of(controller: &str) -> Option<OutputFormat> {
    // MS14's table lives in the dialect registry (`Dialect::database_key`): a dialect added later is
    // not pickable from the database until its facts say so.
    OutputFormat::from_database_key(controller)
}

/// Whether a maker can pick `entry` as a mill, and if not, why.
#[must_use]
pub fn pick_state(entry: &Entry) -> PickState {
    if let Some(kind) = entry.kind().filter(|kind| *kind != Kind::Cnc) {
        return PickState::NotSupported(format!("{kind:?}").to_lowercase());
    }
    state_of(entry, |key| output_format_of(key).is_some())
}

fn fail(combination: &Combination, field: &str, why: &str) -> EntryError {
    EntryError {
        file: format!("{}.toml", combination.entry),
        field: field.to_owned(),
        why: why.to_owned(),
    }
}

fn out_of_range(combination: &Combination, field: &str) -> EntryError {
    fail(combination, field, "outside the range of a CNC profile")
}

/// A spindle speed in whole revolutions per minute.
fn spindle(combination: &Combination, value: f64) -> Result<Rpm, EntryError> {
    let field = "cnc.spindle_rpm";
    if value.fract() != 0.0 || !(0.0..=f64::from(Rpm::MAX)).contains(&value) {
        return Err(out_of_range(combination, field));
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a whole number from 0 to 100 000
    Rpm::new(value as u64).ok_or_else(|| out_of_range(combination, field))
}

/// The CNC profile of `combination`: its work area, controller as output format, max speed as the
/// maximum rate of X and Y, Z travel (the safe and change heights held within it as Take from
/// machine holds them) and spindle range. The profile's id is the combination's; the caller gives
/// it its own.
///
/// # Errors
/// [`EntryError`] naming the field when the combination states no work area, a controller this
/// build does not write, or a number outside the family's range.
pub fn profile_from(combination: &Combination) -> Result<CncProfile, EntryError> {
    if combination.kind != Some(Kind::Cnc) {
        return Err(fail(combination, "machine.kind", "not a mill"));
    }
    let Some(area) = combination.work_area() else {
        return Err(fail(combination, "machine.work_area", "no work area"));
    };
    let within = |mm: f64| (WORK_AREA_MM.0..=WORK_AREA_MM.1).contains(&mm);
    if !(within(area[0].0) && within(area[1].0)) {
        return Err(out_of_range(combination, "machine.work_area"));
    }
    let controller = combination.controller().unwrap_or_default();
    let output_format = output_format_of(controller)
        .ok_or_else(|| fail(combination, "machine.controller", "not supported yet"))?;
    let mut profile = DEFAULT_BUILTIN.profile();
    profile.id.clone_from(&combination.id);
    let values = &mut profile.values;
    values.name = combination.name.chars().take(MAX_NAME_CHARS).collect();
    values.output_format = output_format;
    values.work_area = DocumentSize::from_mm(area[0].0, area[1].0);
    if let Some(speed) = &combination.values.machine.max_speed {
        let rate = FeedMmMin::new(speed.v.0)
            .ok_or_else(|| out_of_range(combination, "machine.max_speed"))?;
        values.max_rate[0] = rate;
        values.max_rate[1] = rate;
    }
    if let Some(z) = &combination.values.cnc.z_travel {
        if !(Z_TRAVEL_MM.0..=Z_TRAVEL_MM.1).contains(&z.v.0) {
            return Err(out_of_range(combination, "cnc.z_travel"));
        }
        values.z_travel = Length::from_mm(z.v.0);
        if values.safe_height.as_mm() > z.v.0 {
            values.safe_height = values.z_travel;
        }
        values.change = ToolChange::default_for(values.safe_height, values.z_travel);
    }
    if let Some(range) = &combination.values.cnc.spindle_rpm {
        values.spindle_min = spindle(combination, range.v[0].0)?;
        values.spindle_max = spindle(combination, range.v[1].0)?;
    }
    Ok(profile)
}
