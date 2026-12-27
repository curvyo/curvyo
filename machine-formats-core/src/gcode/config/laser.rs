//! The laser section: what a laser's jobs are translated with (ADR x7wr decision 1). It holds no
//! maximum power: the controller's `$30` scales `S` (Frage 7c26 A).

use serde::{Deserialize, Serialize};

use super::key;
use super::lines;
use super::outputs::OutputNo;
use crate::laser::Dialect;

/// An analog output number, 0 to 15 (grblHAL's `M67 E<n>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct AirOutput(u8);

impl AirOutput {
    /// The highest output number.
    pub const MAX: u8 = 15;

    /// The output `n`, `None` above 15.
    #[must_use]
    pub const fn new(n: u8) -> Option<Self> {
        if n <= Self::MAX { Some(Self(n)) } else { None }
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for AirOutput {
    type Error = String;

    fn try_from(n: u8) -> Result<Self, String> {
        Self::new(n).ok_or_else(|| format!("{n} is outside 0 to {}", Self::MAX))
    }
}

impl From<AirOutput> for u8 {
    fn from(o: AirOutput) -> Self {
        o.0
    }
}

/// An air flow in whole percent, 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct AirFlow(u8);

impl AirFlow {
    /// The flow of `percent`, `None` above 100.
    #[must_use]
    pub const fn new(percent: u8) -> Option<Self> {
        if percent <= 100 {
            Some(Self(percent))
        } else {
            None
        }
    }

    /// The percent.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for AirFlow {
    type Error = String;

    fn try_from(n: u8) -> Result<Self, String> {
        Self::new(n).ok_or_else(|| format!("{n} is outside 0 to 100"))
    }
}

impl From<AirFlow> for u8 {
    fn from(f: AirFlow) -> Self {
        f.0
    }
}

/// The id of a connector add-on, `[a-z0-9-]{1,32}` (ADR gy9m R1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct HookId(String);

impl HookId {
    /// `text` as an id, `None` unless it is 1 to 32 of `a-z`, `0-9` and `-`.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let valid = (1..=32).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        valid.then(|| Self(text.to_owned()))
    }

    /// The id.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for HookId {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Self::new(&text).ok_or_else(|| format!("{text} is not 1 to 32 of a-z, 0-9 and -"))
    }
}

impl From<HookId> for String {
    fn from(id: HookId) -> Self {
        id.0
    }
}

/// The air choice of a laser: how the air pump's flow is set (`Output` is format 2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum AirChoice {
    /// No air pump.
    #[default]
    None,
    /// `M67 E<output> Q<flow>` on a grblHAL analog output.
    Analog {
        /// The analog output.
        output: AirOutput,
        /// The flow of an operation without its own.
        default_flow_pct: AirFlow,
    },
    /// The connector add-on's marker lines.
    Marker {
        /// The add-on.
        hook: HookId,
        /// The flow of an operation without its own.
        default_flow_pct: AirFlow,
    },
    /// An analog logical output of the config's `outputs` (format 2).
    Output {
        /// The output's number; an analog entry of `outputs` holds it.
        output: OutputNo,
        /// The flow of an operation without its own.
        default_flow_pct: AirFlow,
    },
}

/// The section of a laser's jobs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaserSection {
    /// The dialect, a `laser-*` key.
    #[serde(with = "key::laser")]
    pub dialect: Dialect,
    /// The header lines of a laser job, as typed.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "lines::laser_header"
    )]
    pub header: Vec<String>,
    /// The footer lines of a laser job, as typed.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "lines::laser_footer"
    )]
    pub footer: Vec<String>,
    /// The air choice; absent is no air pump.
    #[serde(default)]
    pub air: AirChoice,
}

impl LaserSection {
    /// A section of `dialect` with the kind's defaults: no lines, no air pump.
    #[must_use]
    pub const fn new(dialect: Dialect) -> Self {
        Self {
            dialect,
            header: Vec::new(),
            footer: Vec::new(),
            air: AirChoice::None,
        }
    }
}
