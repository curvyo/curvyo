//! The machine config the connector holds: raw JSON read into a checked config, then the stored
//! file with its `base`
//! (`specs/bkdk-canonical-machine-interface` S1b-C2, S1b-C4 to S1b-C6, `adrs.md` C15, C16, C18,
//! ADR x7wr decisions 3, 4 and 6).

use machine_formats_core::gcode::{
    ChangerPath, ConfigHeader, MachineConfig, Measure, SpindleSection, Xy,
};
use serde_json::Value;

use crate::assembly::sha256_hex;
use crate::jog::TravelBox;

/// Why a config is refused: the sentence of `InvalidConfig` (adrs.md C18), with the field named
/// as a dotted path.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ConfigRefusal(pub String);

/// What the connector knows of its machine, for the rules that need it. A part that is `None` is
/// not checked here (the app's check stays).
#[derive(Debug, Clone, Copy)]
pub struct Known<'a> {
    /// The travel the controller reported, in machine coordinates.
    pub travel: Option<&'a TravelBox>,
    /// The dialect keys the controller takes (`ControllerInfo.dialect_keys`).
    pub dialect_keys: Option<&'a [String]>,
    /// The controller's name, for "is not for a GRBL controller".
    pub controller: &'a str,
}

/// Two positions this close, or closer, are one (a geometric comparison has a tolerance).
const TOLERANCE_MM: f64 = 1e-6;
/// Two pockets closer than this are refused (S1b-C4).
const POCKET_GAP_MM: f64 = 1.0;

fn refused(text: impl Into<String>) -> ConfigRefusal {
    ConfigRefusal(text.into())
}

/// The path of a read error, `config` for the whole document.
pub(crate) fn at(path: &serde_path_to_error::Path) -> String {
    let text = path.to_string();
    if text == "." {
        "config".to_owned()
    } else {
        text
    }
}

/// Whether a rule's message starts with the dotted path it names (`outputs[1].output: ...`):
/// path characters only, then `: `. serde's own wording (`invalid type: ...`) holds a space first.
fn names_its_path(message: &str) -> bool {
    message.split_once(": ").is_some_and(|(path, _)| {
        !path.is_empty()
            && path
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '[' | ']'))
    })
}

fn refusal_of(error: &serde_path_to_error::Error<serde_json::Error>) -> ConfigRefusal {
    let path = at(error.path());
    let message = error.inner().to_string();
    // serde names the field and not where it sits: "unknown field `drawbar_wrd`, expected ...".
    let unknown = message
        .strip_prefix("unknown field `")
        .and_then(|rest| rest.split_once('`'))
        .map(|(name, _)| name);
    match unknown {
        // serde's path already ends in the unknown key.
        Some(name) if path == "config" => refused(format!("unknown field {name}")),
        Some(_) => refused(format!("unknown field {path}")),
        // A rule of the type names its own path ("spindle.header[1] holds a line break").
        None if message.starts_with(&path) => refused(message),
        // A rule between entries of the list or with the air choice is refused by the config as a
        // whole and names its own path (`outputs[1].output: ...`, `laser.air.output: ...`).
        None if path == "config" && names_its_path(&message) => refused(message),
        None => refused(format!("{path}: {message}")),
    }
}

/// The refusal of a `SetMachineConfig` while the stored file is of a newer format than this
/// connector reads: the file is never rewritten.
#[must_use]
pub fn stored_newer(found: u32) -> ConfigRefusal {
    refused(format!(
        "The stored config is of format {found}, written by a newer version (this one reads 1 to {})",
        machine_formats_core::gcode::FORMAT_NEWEST
    ))
}

/// Reads raw JSON as a config: the format first ("format: 3 was written by a newer version (this
/// one reads 1 to 1)"), then every field, an unknown one refused with its path and never dropped
/// (S1b-C6), a number out of its range with the range, a line break inside a program line.
///
/// # Errors
/// [`ConfigRefusal`] with the first field that breaks a rule.
pub fn read(value: &Value) -> Result<MachineConfig, ConfigRefusal> {
    // serde reads a JSON array as the fields of a struct; a config is an object.
    if !value.is_object() {
        return Err(refused("config: expected a JSON object"));
    }
    let header: ConfigHeader =
        serde_path_to_error::deserialize(value).map_err(|e| refusal_of(&e))?;
    header.check().map_err(|e| refused(e.to_string()))?;
    serde_path_to_error::deserialize(value).map_err(|e| refusal_of(&e))
}

fn number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        value.to_string()
    }
}

fn outside_xy(path: &str, at: &Xy, travel: &TravelBox) -> Result<(), ConfigRefusal> {
    let values = [at.x.get(), at.y.get()];
    for (i, value) in values.into_iter().enumerate() {
        let (low, high) = (travel.min[i], travel.max[i]);
        if value < low - TOLERANCE_MM || value > high + TOLERANCE_MM {
            let (name, axis) = if i == 0 { ('x', 'X') } else { ('y', 'Y') };
            return Err(refused(format!(
                "{path}.{name}: {} is outside the travel ({axis} {} to {})",
                number(value),
                number(low),
                number(high)
            )));
        }
    }
    Ok(())
}

fn outside_z(path: &str, z: f64, travel: &TravelBox) -> Result<(), ConfigRefusal> {
    let Some([low, high]) = travel.z else {
        return Ok(());
    };
    let range = format!("(Z {} to {})", number(low), number(high));
    if z > high + TOLERANCE_MM {
        return Err(refused(format!(
            "{path}: {} is above the Z travel {range}",
            number(z)
        )));
    }
    if z < low - TOLERANCE_MM {
        return Err(refused(format!(
            "{path}: {} is below the Z travel {range}",
            number(z)
        )));
    }
    Ok(())
}

fn dialect_key(path: &str, key: &str, known: &Known<'_>) -> Result<(), ConfigRefusal> {
    match known.dialect_keys {
        Some(keys) if !keys.iter().any(|k| k == key) => Err(refused(format!(
            "{path}: {key} is not for a {} controller",
            known.controller
        ))),
        _ => Ok(()),
    }
}

/// The changer's path against the section's dialect, in the words of the translation's own refusal: the
/// job would be refused when sent, so the config is refused when stored (S1b-C18).
fn changer_path(spindle: &SpindleSection) -> Result<(), ConfigRefusal> {
    let Some(changer) = &spindle.changer else {
        return Ok(());
    };
    match changer.path {
        ChangerPath::ControllerMacro if !spindle.dialect.has_controller_changer() => Err(refused(
            "spindle.changer.path: the controller's changer macro needs grblHAL",
        )),
        ChangerPath::Written if !spindle.dialect.uses_change_setup() => Err(refused(
            "spindle.changer.path: the changer's written moves are for GRBL and grblHAL only",
        )),
        ChangerPath::ControllerMacro | ChangerPath::Written => Ok(()),
    }
}

fn pockets(config: &MachineConfig) -> Result<(), ConfigRefusal> {
    let Some(changer) = config.spindle.as_ref().and_then(|s| s.changer.as_ref()) else {
        return Ok(());
    };
    for (later, pocket) in changer.pockets.iter().enumerate() {
        for (earlier, other) in changer.pockets.iter().enumerate().take(later) {
            let dx = pocket.at_mm.x.get() - other.at_mm.x.get();
            let dy = pocket.at_mm.y.get() - other.at_mm.y.get();
            if libm::hypot(dx, dy) + TOLERANCE_MM < POCKET_GAP_MM {
                // Pockets are list indices from 0, as in every other path of a refusal.
                return Err(refused(format!(
                    "spindle.changer.pockets.{later}: within 1 mm of pocket {earlier}",
                )));
            }
        }
    }
    Ok(())
}

fn spindle_positions(config: &MachineConfig, travel: &TravelBox) -> Result<(), ConfigRefusal> {
    let Some(spindle) = &config.spindle else {
        return Ok(());
    };
    if let Some(change) = &spindle.change {
        outside_z("spindle.change.safe_z_mm", change.safe_z_mm.get(), travel)?;
        if let Some(at) = &change.change_at_mm {
            outside_xy("spindle.change.change_at_mm", at, travel)?;
        }
        for (i, point) in change.route_mm.iter().enumerate() {
            outside_xy(&format!("spindle.change.route_mm.{i}"), point, travel)?;
        }
        match &change.measure {
            // A plate on the stock is a work position (the page's stock), not a machine one.
            Measure::None | Measure::PlateOnStock { .. } => {}
            Measure::Plate { at_mm, .. } => {
                outside_xy("spindle.change.measure.plate.at_mm", at_mm, travel)?;
            }
            Measure::Sensor { at_mm, .. } => {
                outside_xy("spindle.change.measure.sensor.at_mm", at_mm, travel)?;
            }
        }
    }
    if let Some(changer) = &spindle.changer {
        outside_z("spindle.changer.safe_z_mm", changer.safe_z_mm.get(), travel)?;
        outside_xy(
            "spindle.changer.sensor.at_mm",
            &changer.sensor.at_mm,
            travel,
        )?;
        for (i, point) in changer.route_mm.iter().enumerate() {
            outside_xy(&format!("spindle.changer.route_mm.{i}"), point, travel)?;
        }
        for (i, pocket) in changer.pockets.iter().enumerate() {
            outside_xy(
                &format!("spindle.changer.pockets.{i}.at_mm"),
                &pocket.at_mm,
                travel,
            )?;
            // written under `G53`: a pick height outside the Z travel would be refused by the
            // controller or hit its limit
            outside_z(
                &format!("spindle.changer.pockets.{i}.pick_z_mm"),
                pocket.pick_z_mm.get(),
                travel,
            )?;
        }
    }
    Ok(())
}

/// The rules of S1b-C4 that need the machine: the dialect keys of the controller, a pocket within
/// 1 mm of another, positions inside the travel and a safe Z inside the Z travel. Where the
/// connector knows no travel, no position is checked. A doubtful header, footer or description
/// line is never refused here: it is stored as typed.
///
/// # Errors
/// [`ConfigRefusal`] with the first field that breaks a rule.
pub fn check(config: &MachineConfig, known: &Known<'_>) -> Result<(), ConfigRefusal> {
    if let Some(spindle) = &config.spindle {
        dialect_key("spindle.dialect", spindle.dialect.key(), known)?;
        changer_path(spindle)?;
    }
    if let Some(laser) = &config.laser {
        dialect_key("laser.dialect", laser.dialect.key(), known)?;
    }
    pockets(config)?;
    match known.travel {
        Some(travel) => spindle_positions(config, travel),
        None => Ok(()),
    }
}

/// The stored file: its text, the JSON it holds and its `base`.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    /// The JSON of the file, as the answers carry it.
    pub value: Value,
    /// The SHA-256 of the file's bytes, lower-case hex (ADR x7wr decision 3).
    pub base: String,
    /// The format of a file this connector cannot read (a downgraded connector): the file is
    /// never rewritten, a canonical job is refused, and every `SetMachineConfig` is refused.
    pub newer: Option<u32>,
    /// The file is of a format this connector reads but names a dialect key it does not know (a
    /// newer connector wrote it): held as it is, a canonical job is refused (S1b-C23).
    pub unreadable: bool,
}

/// A config in the form the file takes: `to_string_pretty` plus one `\n`.
///
/// # Errors
/// [`ConfigRefusal`] when the config cannot be written or read back (it does not happen for a
/// config read by [`read`]).
pub fn file_text(config: &MachineConfig) -> Result<(String, Held), ConfigRefusal> {
    let render = |config: &MachineConfig| {
        serde_json::to_string_pretty(config)
            .map(|text| text + "\n")
            .map_err(|e| refused(e.to_string()))
    };
    // `serde_json` has no exact float round trip here (x7wr decision 3): the bytes are read back
    // and written once more, so what is stored is what a restart reads and writes again.
    let again: MachineConfig =
        serde_json::from_str(&render(config)?).map_err(|e| refused(e.to_string()))?;
    let text = render(&again)?;
    let value = serde_json::from_str(&text).map_err(|e| refused(e.to_string()))?;
    let base = sha256_hex(&text);
    Ok((
        text,
        Held {
            value,
            base,
            newer: None,
            unreadable: false,
        },
    ))
}

/// Reads the stored file at the start. A file of a newer format, or one this release reads with a
/// refusal (a key or field it does not know, a value out of range), is held as it is; a file that
/// is no JSON object or has no readable header is the caller's to keep aside.
///
/// # Errors
/// [`ConfigRefusal`] with the cause, for `admin.log`.
pub fn load(bytes: &[u8]) -> Result<Held, ConfigRefusal> {
    let text = std::str::from_utf8(bytes).map_err(|e| refused(e.to_string()))?;
    let value: Value = serde_json::from_str(text).map_err(|e| refused(e.to_string()))?;
    if !value.is_object() {
        return Err(refused("config: expected a JSON object"));
    }
    let header: ConfigHeader =
        serde_json::from_value(value.clone()).map_err(|e| refused(e.to_string()))?;
    let mut unreadable = false;
    let newer = match header.check() {
        Ok(()) => {
            // A value this release refuses (an unknown key or field, a number out of range) may
            // be a newer connector's: held as it is, a canonical job is refused (architect
            // should 10); only a file with no readable header is the caller's to keep aside.
            unreadable = read(&value).is_err();
            None
        }
        Err(machine_formats_core::gcode::FormatError::Newer { found }) => Some(found),
        Err(e) => return Err(refused(e.to_string())),
    };
    Ok(Held {
        value,
        base: sha256_hex(text),
        newer,
        unreadable,
    })
}
