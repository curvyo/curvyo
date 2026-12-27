//! Turns a machine database combination into a laser machine profile (`specs/cac8` MS14, ADR 5wxg
//! decision 1), or into an error that names the offending field.

use curvyo_connector_core::machine_db::{
    Combination, Entry, EntryError, Kind, PickState, pick_state as state_of,
};
use curvyo_document_core::DocumentSize;

use crate::machine_profile::{
    DefaultNumbers, FeedRate, MAX_NAME_CHARS, MachineProfile, OutputFormat, PowerValue,
    ProfileValues, is_valid_work_side,
};

/// The format a database controller key names, `None` for a key this build does not write: never a
/// fallback to GRBL. Only the keys of laser controllers this app writes jobs for.
#[must_use]
pub fn output_format_of(controller: &str) -> Option<OutputFormat> {
    match controller {
        "grbl" => Some(OutputFormat::Grbl),
        "grblhal" => Some(OutputFormat::GrblHal),
        "smoothieware" => Some(OutputFormat::Smoothie),
        "fluidnc" => Some(OutputFormat::FluidNc),
        "marlin" => Some(OutputFormat::Marlin),
        _ => None,
    }
}

/// Whether a maker can pick `entry` as a laser, and if not, why.
#[must_use]
pub fn pick_state(entry: &Entry) -> PickState {
    if let Some(kind) = entry.kind().filter(|kind| *kind != Kind::Laser) {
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

/// A number the family keeps as a whole number within `1..=max`.
fn whole(combination: &Combination, field: &str, value: f64, max: f64) -> Result<u64, EntryError> {
    let rounded = value.round();
    if !(1.0..=max).contains(&rounded) {
        return Err(fail(
            combination,
            field,
            "outside the range of a laser profile",
        ));
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: `rounded` is within 1 to `max`, far below u64's range
    Ok(rounded as u64)
}

/// The laser profile of `combination`: its work area, controller as output format, max speed as the
/// maximum feed (rapid rates stay unset), `S` maximum and air assist. The profile's id is the
/// combination's; the caller gives it its own.
///
/// # Errors
/// [`EntryError`] naming the field when the combination states no work area, a controller this
/// build does not write, or a number outside the family's range.
pub fn profile_from(combination: &Combination) -> Result<MachineProfile, EntryError> {
    let machine = &combination.values.machine;
    if combination.kind != Some(Kind::Laser) {
        return Err(fail(combination, "machine.kind", "not a laser"));
    }
    let Some(area) = combination.work_area() else {
        return Err(fail(combination, "machine.work_area", "no work area"));
    };
    if !area.iter().all(|side| is_valid_work_side(side.0)) {
        return Err(fail(
            combination,
            "machine.work_area",
            "outside the range of a laser profile",
        ));
    }
    let controller = combination.controller().unwrap_or_default();
    let output_format = output_format_of(controller)
        .ok_or_else(|| fail(combination, "machine.controller", "not supported yet"))?;
    let mut values = ProfileValues {
        name: combination.name.chars().take(MAX_NAME_CHARS).collect(),
        output_format,
        ..ProfileValues::default()
    };
    if let Some(speed) = &machine.max_speed {
        let feed = whole(
            combination,
            "machine.max_speed",
            speed.v.0,
            f64::from(FeedRate::MAX),
        )?;
        values.max_feed = FeedRate::new(feed)
            .ok_or_else(|| fail(combination, "machine.max_speed", "outside the range"))?;
    }
    if let Some(s_max) = &combination.values.laser.s_max {
        let power = whole(
            combination,
            "laser.s_max",
            s_max.v.0,
            f64::from(PowerValue::MAX),
        )?;
        values.max_power = PowerValue::new(power)
            .ok_or_else(|| fail(combination, "laser.s_max", "outside the range"))?;
    }
    if let Some(air) = &combination.values.laser.air_assist {
        values.air_assist = air.v;
    }
    values.defaults = DefaultNumbers::BUILT_IN.limited_to(values.max_feed);
    Ok(MachineProfile {
        id: combination.id.clone(),
        values,
        work_area: DocumentSize::from_mm(area[0].0, area[1].0),
        ..MachineProfile::generic_laser()
    })
}
