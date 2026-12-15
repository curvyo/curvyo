//! Where a settings table comes from and what a key names (ADR rgmg decision 3, ADR xc9v): the
//! GRBL `$` table, a `LinuxCNC` INI file, a Smoothieware `config` or a Duet `config.g`, told apart
//! by the key's prefix.

use serde::{Deserialize, Serialize};

use crate::points::PointKey;

/// What a file source with no path says in place of rows (S10a-C7).
pub const NEEDS_ADAPTER: &str = "Settings need the Curvyo adapter on the LinuxCNC host";
/// What a Duet with no `config.g` path on the connector's host says in place of rows (S10c-C3).
pub const NEEDS_CONFIG_G: &str = "Settings need config.g on the connector's host";
/// What a Smoothieware without a link says in place of rows (S10b-C1).
pub const NEEDS_SMOOTHIE_LINK: &str = "Smoothieware is not connected";

/// The prefix of a `LinuxCNC` INI key (`ini:AXIS_X.MAX_VELOCITY`).
pub const INI_PREFIX: &str = "ini:";

/// The prefix of a Smoothieware config key (`smoothie:alpha_steps_per_mm`).
pub const SMOOTHIE_PREFIX: &str = "smoothie:";

/// The prefix of a Duet `config.g` key (`duet:M92.X`).
pub const DUET_PREFIX: &str = "duet:";

/// Where a table was read from. The GRBL table and three file-like sources (ADR rgmg, xc9v).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsSource {
    /// The `$` table of a GRBL-family controller.
    #[default]
    Grbl,
    /// The INI file of a `LinuxCNC` machine, on the connector's host.
    LinuxcncIni,
    /// The `config` file of a Smoothieware board, read with `cat` and written per key.
    SmoothieConfig,
    /// The `config.g` file of a Duet, on the connector's host.
    DuetConfigG,
}

impl SettingsSource {
    /// Whether this is the default source, so a message leaves the field out.
    #[must_use]
    pub const fn is_grbl(&self) -> bool {
        matches!(self, Self::Grbl)
    }

    /// Whether the table is a file: a write is a diff, then Confirm, with a backup.
    #[must_use]
    pub const fn is_file(&self) -> bool {
        !self.is_grbl()
    }

    /// Whether the file is written as a whole (a diff of the file); Smoothieware is written per
    /// key, so its review is a table of key, old and new (S10b-C2).
    #[must_use]
    pub const fn is_whole_file(&self) -> bool {
        matches!(self, Self::LinuxcncIni | Self::DuetConfigG)
    }

    /// The state line once a row was written: Curvyo never restarts or resets (S10a-C6, S10b-C3,
    /// S10c-C4).
    #[must_use]
    pub const fn takes_effect_line(&self) -> Option<&'static str> {
        match self {
            Self::Grbl => None,
            Self::LinuxcncIni => Some("Takes effect after LinuxCNC restarts"),
            Self::SmoothieConfig => Some("Takes effect after a reset"),
            Self::DuetConfigG => Some("Takes effect after a restart"),
        }
    }

    /// The words after a written row's key: "after restart" or "after reset".
    #[must_use]
    pub const fn row_note(&self) -> &'static str {
        match self {
            Self::SmoothieConfig => "after reset",
            _ => "after restart",
        }
    }

    /// What the tab says in place of rows when the source cannot be reached at all.
    #[must_use]
    pub const fn unreachable_words(&self) -> &'static str {
        match self {
            Self::DuetConfigG => NEEDS_CONFIG_G,
            Self::SmoothieConfig => NEEDS_SMOOTHIE_LINK,
            _ => NEEDS_ADAPTER,
        }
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
    /// A key of a Smoothieware `config` file, as the file spells it.
    Smoothie(String),
    /// One parameter of one M-code line of a Duet `config.g`: `M92.X` is code `M92`, letter `X`.
    Duet {
        /// The code, upper case; `M208` carries its `S` word (`M208S1`).
        code: String,
        /// The parameter letter, upper case.
        letter: char,
    },
}

impl KeyKind {
    /// The source whose table holds a key of this kind.
    #[must_use]
    pub const fn source(&self) -> SettingsSource {
        match self {
            Self::Ini { .. } => SettingsSource::LinuxcncIni,
            Self::Smoothie(_) => SettingsSource::SmoothieConfig,
            Self::Duet { .. } => SettingsSource::DuetConfigG,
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

/// Whether `text` is a Smoothieware config key: 1 to 96 bytes of letters, digits, `_`, `.` and
/// `-`, so no space, `#`, line break or other character can reach a `config-set` line.
#[must_use]
pub fn is_smoothie_key(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 96
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// Whether `text` is a Duet code as a key spells it: `G` or `M`, digits, an optional `.digits`
/// and an optional `S<digits>` (the limit kind of `M208S1`), upper case.
#[must_use]
pub fn is_duet_code(text: &str) -> bool {
    let Some(rest) = text.strip_prefix(['G', 'M']) else {
        return false;
    };
    let (number, qualifier) = match rest.split_once('S') {
        Some((n, q)) => (n, Some(q)),
        None => (rest, None),
    };
    let digits = |s: &str| !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit());
    let number_ok = match number.split_once('.') {
        Some((a, b)) => digits(a) && digits(b),
        None => digits(number),
    };
    number_ok && qualifier.is_none_or(digits)
}
