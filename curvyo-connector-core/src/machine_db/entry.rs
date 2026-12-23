//! The typed values of one machine database entry (`schema = 1`): ADR qhxy decision 2, as extended
//! by ADR 5wxg decision 8 (`specs/cac8` MS13).

use std::collections::BTreeMap;

use thiserror::Error;

use crate::millimetres::Millimetres;
use crate::settings_units::Rpm;

/// The largest side of a work area, a table or a travel that is physically sensible, in mm.
pub const MAX_EXTENT_MM: f64 = 10_000.0;

/// Why an entry cannot be read: the file, the field and the reason.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{file}: {field}: {why}")]
pub struct EntryError {
    /// The entry's file name, `acme-3018.toml`.
    pub file: String,
    /// The field, `machine.work_area` or `variants[2].laser.s_max`.
    pub field: String,
    /// What is wrong.
    pub why: String,
}

/// A value of an entry with the source that states it and where in that source.
#[derive(Debug, Clone, PartialEq)]
pub struct Sourced<T> {
    /// The value.
    pub v: T,
    /// The id of one of the entry's sources.
    pub src: String,
    /// Where in the source (a page, a section).
    pub at: String,
}

/// A speed in millimetres a minute.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct MmPerMin(pub f64);

/// A laser's optical power in watts.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Watts(pub f64);

/// A wavelength in nanometres.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Nanometres(pub f64);

/// A serial speed in baud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Baud(pub u32);

/// The number of a vendor-recommended `$` setting; its unit is that setting's own.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct SettingNumber(pub f64);

/// What kind of machine an entry describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A laser cutter or engraver.
    Laser,
    /// A mill.
    Cnc,
}

/// How a machine is reached (a hint, never a setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// A USB serial port.
    UsbSerial,
    /// A TCP socket.
    Tcp,
    /// Wi-Fi.
    Wifi,
}

/// How a tool is changed on a mill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    /// By hand.
    Manual,
    /// With a length sensor.
    Sensor,
    /// With a probe plate.
    Plate,
    /// By a tool changer.
    Changer,
}

/// Whether an entry is described or only known to exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Filled from vendor documents.
    Described,
    /// Known to exist, not yet filled; the note says what is missing.
    Placeholder {
        /// What is missing and why.
        note: String,
    },
}

/// A document an entry's values come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The id the values name.
    pub id: String,
    /// What the document is.
    pub title: String,
}

/// `[machine]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MachineTable {
    /// Laser or mill; never stated by a variant.
    pub kind: Option<Sourced<Kind>>,
    /// The controller's key (`grbl`); whether the app knows it is the family's to say.
    pub controller: Option<Sourced<String>>,
    /// The travel along X and Y.
    pub work_area: Option<Sourced<[Millimetres; 2]>>,
    /// The fastest travel the vendor states.
    pub max_speed: Option<Sourced<MmPerMin>>,
    /// Whether limit switches are fitted.
    pub homing: Option<Sourced<bool>>,
}

/// `[laser]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LaserTable {
    /// Optical power.
    pub optical_power: Option<Sourced<Watts>>,
    /// Wavelength.
    pub wavelength: Option<Sourced<Nanometres>>,
    /// The controller's `S` maximum (`$30`).
    pub s_max: Option<Sourced<Rpm>>,
    /// Whether an air assist is fitted.
    pub air_assist: Option<Sourced<bool>>,
}

/// `[cnc]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CncTable {
    /// How far Z travels.
    pub z_travel: Option<Sourced<Millimetres>>,
    /// The spindle's lowest and highest speed.
    pub spindle_rpm: Option<Sourced<[Rpm; 2]>>,
    /// The clamping surface along X and Y.
    pub table: Option<Sourced<[Millimetres; 2]>>,
}

/// `[connection]`, a hint.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConnectionTable {
    /// The way to reach the machine.
    pub transport: Option<Sourced<Transport>>,
    /// The serial speed.
    pub baud: Option<Sourced<Baud>>,
}

/// `[tool_change]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolChangeTable {
    /// How a tool is changed.
    pub scenario: Option<Sourced<Scenario>>,
    /// Where the length sensor is, in machine coordinates.
    pub sensor: Option<Sourced<[Millimetres; 3]>>,
}

/// The value tables of an entry, of a variant and of a combination.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Values {
    /// `[machine]`.
    pub machine: MachineTable,
    /// `[laser]`.
    pub laser: LaserTable,
    /// `[cnc]`.
    pub cnc: CncTable,
    /// `[connection]`.
    pub connection: ConnectionTable,
    /// `[tool_change]`.
    pub tool_change: ToolChangeTable,
    /// `[settings]`: the number after `$` and its value.
    pub settings: BTreeMap<u16, Sourced<SettingNumber>>,
}

/// One interchangeable part of an entry: it states only what it changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    /// The axis it belongs to (`module`, `extension`).
    pub axis: String,
    /// Its id, unique in the entry.
    pub id: String,
    /// The name people see.
    pub name: String,
    /// What it changes.
    pub values: Values,
}

/// One machine of the database.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The id, equal to the file name without `.toml`.
    pub id: String,
    /// The name people see.
    pub name: String,
    /// The maker of the machine.
    pub vendor: String,
    /// Described or a placeholder.
    pub status: Status,
    /// The documents the values come from.
    pub sources: Vec<Source>,
    /// The base values.
    pub values: Values,
    /// The interchangeable parts, in file order.
    pub variants: Vec<Variant>,
}

impl Entry {
    /// The kind, which every entry states (a variant cannot).
    #[must_use]
    pub fn kind(&self) -> Option<Kind> {
        self.values.machine.kind.as_ref().map(|k| k.v)
    }

    /// Whether the entry is only known to exist.
    #[must_use]
    pub fn is_placeholder(&self) -> bool {
        matches!(self.status, Status::Placeholder { .. })
    }
}
