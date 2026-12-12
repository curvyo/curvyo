//! The numbers a maker typed over a linked operation's sets (ADR 0056 §5), per set and field.

use crate::machine_profile::FeedRate;
use crate::material::{Interval, Passes, PowerPercent, Settings};

/// The two sets an operation may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// The kind's set (the hatch of Engrave + Outline).
    Main,
    /// The outline of Engrave + Outline.
    Outline,
}

impl Role {
    /// The stored key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Outline => "outline",
        }
    }
}

/// The three numbers of a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    /// Power in percent.
    Power,
    /// Speed in mm/min.
    Speed,
    /// Passes.
    Passes,
}

/// The numbers the maker typed over one set of a linked operation; each field optional.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetOverride {
    /// A typed power.
    pub power: Option<PowerPercent>,
    /// A typed speed.
    pub speed: Option<FeedRate>,
    /// Typed passes.
    pub passes: Option<Passes>,
    /// A typed interval, read from a file (`overrides.main.interval_mm`, kinds with an interval only); no
    /// command of this slice writes one (`specs/0111` criterion 19).
    pub interval: Option<Interval>,
}

impl SetOverride {
    /// Whether no number is typed.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.power.is_none()
            && self.speed.is_none()
            && self.passes.is_none()
            && self.interval.is_none()
    }

    /// `set` with each typed number put over its field.
    #[must_use]
    pub fn apply(&self, set: Settings) -> Settings {
        Settings {
            power: self.power.unwrap_or(set.power),
            speed: self.speed.unwrap_or(set.speed),
            passes: self.passes.unwrap_or(set.passes),
        }
    }

    /// The typed fields, in the order power, speed, passes (a typed interval is no [`Field`]).
    #[must_use]
    pub fn fields(&self) -> Vec<Field> {
        [
            (self.power.is_some(), Field::Power),
            (self.speed.is_some(), Field::Speed),
            (self.passes.is_some(), Field::Passes),
        ]
        .into_iter()
        .filter_map(|(typed, field)| typed.then_some(field))
        .collect()
    }
}

/// The typed numbers of a linked operation per set; both empty means none (`overrides` absent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Overrides {
    /// Over the main set.
    pub main: SetOverride,
    /// Over the outline set (Engrave + Outline only).
    pub outline: SetOverride,
}

impl Overrides {
    /// Whether nothing is typed.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.main.is_empty() && self.outline.is_empty()
    }

    /// The override of `role`.
    #[must_use]
    pub const fn of(&self, role: Role) -> &SetOverride {
        match role {
            Role::Main => &self.main,
            Role::Outline => &self.outline,
        }
    }

    pub(crate) fn of_mut(&mut self, role: Role) -> &mut SetOverride {
        match role {
            Role::Main => &mut self.main,
            Role::Outline => &mut self.outline,
        }
    }
}
