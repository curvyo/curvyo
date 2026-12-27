//! Pairs a machine record's values with the connector's section of the same job mode, through the
//! family pairs `config_from_profile` and `profile_with_config`.

use curvyo_cnc_core::CncValues;
use curvyo_laser_core::ProfileValues;
use machine_formats_core::gcode::{ConfigHeader, MachineConfig};
use serde_json::{Value, json};

/// The job mode of a machine, which names the section of the config it fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum Mode {
    /// A mill: the `spindle` section.
    Spindle,
    /// A laser: the `laser` section.
    Laser,
}

impl Mode {
    /// The section's key in the config.
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Spindle => "spindle",
            Self::Laser => "laser",
        }
    }
}

/// The values of a laser or CNC record.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Values {
    Cnc(Box<CncValues>),
    Laser(Box<ProfileValues>),
}

impl Values {
    pub(super) const fn mode(&self) -> Mode {
        match self {
            Self::Cnc(_) => Mode::Spindle,
            Self::Laser(_) => Mode::Laser,
        }
    }

    /// The config these values make: only the section of their own mode is filled.
    pub(super) fn config(&self) -> MachineConfig {
        match self {
            Self::Cnc(v) => curvyo_cnc_core::config_from_profile(v),
            Self::Laser(v) => curvyo_laser_core::config_from_profile(v),
        }
    }

    /// These values with the rows of `config`'s section of their mode written in.
    pub(super) fn with(&self, config: &MachineConfig) -> Self {
        match self {
            Self::Cnc(v) => Self::Cnc(Box::new(curvyo_cnc_core::profile_with_config(v, config))),
            Self::Laser(v) => {
                Self::Laser(Box::new(curvyo_laser_core::profile_with_config(v, config)))
            }
        }
    }

    /// The JSON of the section these values make.
    pub(super) fn section(&self) -> Value {
        let whole = serde_json::to_value(self.config()).unwrap_or(Value::Null);
        whole.get(self.mode().key()).cloned().unwrap_or(Value::Null)
    }

    /// The Output format row's word.
    pub(super) fn format_label(&self) -> String {
        match self {
            Self::Cnc(v) => v.output_format.label().to_owned(),
            Self::Laser(v) => curvyo_laser_core::job::name(v.output_format).to_owned(),
        }
    }
}

/// What the connector holds for one job mode.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Held {
    /// No config at all, or none for this mode.
    Absent,
    /// A config of a format this version does not read.
    Newer,
    /// A section this version cannot read (a key or a field it does not know), with the words.
    Unreadable(String),
    /// The section, as a config that fills only that section.
    Config(Box<MachineConfig>),
}

/// The section of `mode` in the raw config the connector answered.
pub(super) fn held_section(raw: Option<&Value>, mode: Mode) -> Held {
    let Some(raw) = raw else {
        return Held::Absent;
    };
    match serde_json::from_value::<ConfigHeader>(raw.clone()) {
        Ok(header) => {
            if header.check().is_err() {
                return Held::Newer;
            }
        }
        Err(e) => return Held::Unreadable(e.to_string()),
    }
    let Some(section) = raw.get(mode.key()).filter(|v| !v.is_null()) else {
        return Held::Absent;
    };
    let format = raw.get("format").cloned().unwrap_or_else(|| json!(1));
    // The outputs go with the section: an air output names its entry there (S2-C1).
    let mut only = json!({ "format": format, mode.key(): section });
    if let Some(outputs) = raw.get("outputs") {
        only["outputs"] = outputs.clone();
    }
    match curvyo_connector_core::machine_config::read(&only) {
        Ok(config) => Held::Config(Box::new(config)),
        Err(refusal) => Held::Unreadable(refusal.0),
    }
}
