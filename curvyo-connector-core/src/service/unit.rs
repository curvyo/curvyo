//! What a task counts in: its unit, the interval and counter types of each unit, and the
//! wall-clock time the caller passes in for Days (`specs/zxzg-machine-maintenance` MM8).

use serde::{Deserialize, Serialize};

use super::ServiceError;

/// Seconds in a day of a Days task: whole 24-hour periods.
pub const DAY_SECONDS: i64 = 86_400;
/// The shortest Days interval.
pub const MIN_DAYS: u16 = 1;
/// The longest Days interval (about ten years).
pub const MAX_DAYS: u16 = 3_650;
/// The shortest Cut metres interval.
pub const MIN_METRES: u32 = 1;
/// The longest Cut metres interval.
pub const MAX_METRES: u32 = 1_000_000;
/// Millimetres in a metre.
const MM_PER_METRE: u64 = 1_000;

/// The unit a task counts in; chosen when the task is added and never changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceUnit {
    /// Time a job of the job kind was running, pause excluded.
    JobHours,
    /// Time the spindle turned (`M3`/`M4` with S above 0) while a job was running.
    SpindleHours,
    /// Whole 24-hour periods on the connector's clock.
    Days,
    /// Length cut or drawn with the blade or pen down.
    CutMetres,
    /// A unit of a newer connector: shown by name only, never counted or added.
    #[serde(other)]
    Unknown,
}

impl ServiceUnit {
    /// An interval of `value` steps of this unit, as `admin.log` writes it.
    #[must_use]
    pub fn interval_words(self, value: u32) -> String {
        match self {
            Self::JobHours => format!("{value} tenths of an hour"),
            Self::SpindleHours => format!("{value} tenths of a spindle hour"),
            Self::Days => format!("{value} days"),
            Self::CutMetres => format!("{value} m"),
            Self::Unknown => format!("{value} of an unknown unit"),
        }
    }

    /// A counter of `value` steps of this unit, as `admin.log` writes it.
    #[must_use]
    pub fn counter_words(self, value: u64) -> String {
        match self {
            Self::JobHours => format!("counter {value} s"),
            Self::SpindleHours => format!("counter {value} spindle s"),
            Self::Days => format!("counter {value} days"),
            Self::CutMetres => format!("counter {value} mm"),
            Self::Unknown => format!("counter {value}"),
        }
    }
}

/// A Days interval: whole days, 1 to 3,650.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayCount(u16);

impl DayCount {
    /// An interval of `days` days.
    ///
    /// # Errors
    /// [`ServiceError::Days`] outside 1 to 3,650.
    pub fn new(days: u32) -> Result<Self, ServiceError> {
        u16::try_from(days)
            .ok()
            .filter(|d| (MIN_DAYS..=MAX_DAYS).contains(d))
            .map(Self)
            .ok_or(ServiceError::Days)
    }

    /// The interval in days.
    #[must_use]
    pub fn days(self) -> u16 {
        self.0
    }
}

/// A Cut metres interval: whole metres, 1 to 1,000,000.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetreCount(u32);

impl MetreCount {
    /// An interval of `metres` metres.
    ///
    /// # Errors
    /// [`ServiceError::Metres`] outside 1 to 1,000,000.
    pub fn new(metres: u32) -> Result<Self, ServiceError> {
        if (MIN_METRES..=MAX_METRES).contains(&metres) {
            Ok(Self(metres))
        } else {
            Err(ServiceError::Metres)
        }
    }

    /// The interval in metres.
    #[must_use]
    pub fn metres(self) -> u32 {
        self.0
    }

    /// The interval in whole millimetres.
    #[must_use]
    pub fn millimetres(self) -> u64 {
        u64::from(self.0) * MM_PER_METRE
    }
}

/// A length cut with the blade or pen down, in whole millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CutMm(pub u64);

/// The wall-clock time of a call, made once by the caller from one reading of its clock: core has
/// no clock (`CLAUDE.md` §6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    /// Seconds since 1970-01-01 UTC.
    pub unix_s: i64,
    /// The same instant as an RFC 3339 stamp, as the files and messages write dates.
    pub text: String,
}

/// Whole days from `since_s` to `now`; a clock that stepped back reads 0, never below.
#[must_use]
pub fn days_since(since_s: i64, now: &Now) -> u64 {
    u64::try_from(now.unix_s.saturating_sub(since_s).max(0) / DAY_SECONDS).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(unix_s: i64) -> Now {
        Now {
            unix_s,
            text: String::new(),
        }
    }

    #[test]
    fn days_are_whole_24_hour_periods_and_never_below_zero() {
        assert_eq!(days_since(0, &at(DAY_SECONDS - 1)), 0);
        assert_eq!(days_since(0, &at(DAY_SECONDS)), 1);
        assert_eq!(days_since(0, &at(31 * DAY_SECONDS + 5)), 31);
        // The clock stepped back behind the start (a Pi before its network time).
        assert_eq!(days_since(10 * DAY_SECONDS, &at(0)), 0);
        assert_eq!(days_since(i64::MAX, &at(i64::MIN)), 0);
    }

    #[test]
    fn a_days_interval_is_one_to_3650() {
        assert_eq!(DayCount::new(0), Err(ServiceError::Days));
        assert_eq!(DayCount::new(1).unwrap().days(), 1);
        assert_eq!(DayCount::new(3_650).unwrap().days(), 3_650);
        assert_eq!(DayCount::new(3_651), Err(ServiceError::Days));
        assert_eq!(DayCount::new(70_000), Err(ServiceError::Days));
        assert_eq!(
            ServiceError::Days.to_string(),
            "Interval is 1 to 3,650 days."
        );
    }

    #[test]
    fn ac35_a_metres_interval_is_one_to_a_million_in_whole_metres() {
        assert_eq!(MetreCount::new(0), Err(ServiceError::Metres));
        assert_eq!(MetreCount::new(1).unwrap().millimetres(), 1_000);
        assert_eq!(MetreCount::new(1_000_000).unwrap().metres(), 1_000_000);
        assert_eq!(MetreCount::new(1_000_001), Err(ServiceError::Metres));
        assert_eq!(
            ServiceError::Metres.to_string(),
            "Interval is 1 to 1,000,000 m."
        );
    }

    #[test]
    fn units_have_their_wire_words_and_an_unknown_one_still_decodes() {
        let words: Vec<String> = [
            ServiceUnit::JobHours,
            ServiceUnit::SpindleHours,
            ServiceUnit::Days,
            ServiceUnit::CutMetres,
        ]
        .iter()
        .map(|u| serde_json::to_string(u).unwrap())
        .collect();
        assert_eq!(
            words,
            [
                "\"job-hours\"",
                "\"spindle-hours\"",
                "\"days\"",
                "\"cut-metres\""
            ]
        );
        let newer: ServiceUnit = serde_json::from_str("\"stitches\"").unwrap();
        assert_eq!(newer, ServiceUnit::Unknown);
    }
}
