//! Where a settings table comes from and what a key names (ADR rgmg decision 3): the GRBL `$`
//! table or a `LinuxCNC` INI file, told apart by the key's prefix.

use serde::{Deserialize, Serialize};

use crate::points::PointKey;

/// What a file source with no path says in place of rows (S10a-C7).
pub const NEEDS_ADAPTER: &str = "Settings need the Curvyo adapter on the LinuxCNC host";

/// The prefix of a `LinuxCNC` INI key (`ini:AXIS_X.MAX_VELOCITY`).
pub const INI_PREFIX: &str = "ini:";

/// Where a table was read from. Two sources today; a third and fourth (ADR xc9v) are arms.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsSource {
    /// The `$` table of a GRBL-family controller.
    #[default]
    Grbl,
    /// The INI file of a `LinuxCNC` machine, on the connector's host.
    LinuxcncIni,
}

impl SettingsSource {
    /// Whether this is the default source, so a message leaves the field out.
    #[must_use]
    pub const fn is_grbl(&self) -> bool {
        matches!(self, Self::Grbl)
    }

    /// Whether the table is a file on the host: a write is a diff, then Confirm, with a backup.
    #[must_use]
    pub const fn is_file(&self) -> bool {
        !self.is_grbl()
    }
}

/// What a key names, from its text alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyKind {
    /// `$110`.
    Dollar(u16),
    /// A stored position (`G28`, `G54`, ...).
    Point(PointKey),
    /// The active work system.
    ActiveSystem,
    /// A key of a `LinuxCNC` INI file.
    Ini {
        /// The section, upper case (`AXIS_X`).
        section: String,
        /// The key's name, upper case (`MAX_VELOCITY`).
        name: String,
    },
}

impl KeyKind {
    /// The source whose table holds a key of this kind.
    #[must_use]
    pub const fn source(&self) -> SettingsSource {
        match self {
            Self::Ini { .. } => SettingsSource::LinuxcncIni,
            _ => SettingsSource::Grbl,
        }
    }
}

/// Whether `text` is a non-empty run of upper-case letters, digits and `_`.
#[must_use]
pub fn is_ini_word(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}
