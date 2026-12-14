//! The time types of the cloud's records: Unix seconds, spans, civil days and their texts.

use std::fmt;

use serde::Deserialize;

/// A point in time as whole seconds since 1970-01-01 00:00:00 UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(transparent)]
pub struct UnixTime(pub u64);

/// A span of whole seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Seconds(pub u64);

/// A civil day in UTC, as the number of days since 1970-01-01.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day(u32);

const DAY_SECONDS: u64 = 86_400;

impl UnixTime {
    /// The time `span` later, saturating.
    #[must_use]
    pub fn plus(self, span: Seconds) -> Self {
        Self(self.0.saturating_add(span.0))
    }

    /// The span since `earlier`; zero when `earlier` is not earlier.
    #[must_use]
    pub fn since(self, earlier: Self) -> Seconds {
        Seconds(self.0.saturating_sub(earlier.0))
    }

    /// The time rounded down to a multiple of `step` (a zero step leaves it as it is).
    #[must_use]
    pub fn floor(self, step: Seconds) -> Self {
        Self(self.0.checked_div(step.0).map_or(self.0, |n| n * step.0))
    }

    /// The first 00:00:00 UTC at or after this time (saturating).
    #[must_use]
    pub fn ceil_day(self) -> Self {
        let floor = self.floor(Seconds(DAY_SECONDS));
        if floor == self {
            floor
        } else {
            floor.plus(Seconds(DAY_SECONDS))
        }
    }

    /// The UTC day this time falls on.
    #[must_use]
    pub fn day(self) -> Day {
        // invariant: a u64 of seconds is at most 2^64 / 86_400 days; clamped to the u32 range.
        Day(u32::try_from(self.0 / DAY_SECONDS).unwrap_or(u32::MAX))
    }

    /// `YYYY-MM-DDTHH:MM:SSZ`, the audit log's time.
    #[must_use]
    pub fn utc_text(self) -> String {
        let (year, month, day) = civil(self.day().0);
        let rest = self.0 % DAY_SECONDS;
        format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
            rest / 3600,
            rest % 3600 / 60,
            rest % 60
        )
    }
}

impl Day {
    /// 00:00:00 UTC of this day.
    #[must_use]
    pub fn start(self) -> UnixTime {
        UnixTime(u64::from(self.0) * DAY_SECONDS)
    }

    /// The day `YYYY-MM-DD`; `None` for text that is not a real date from 1970 on.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let digits = |range: std::ops::Range<usize>| -> Option<u32> {
            let part = bytes.get(range)?;
            if part.iter().all(u8::is_ascii_digit) {
                std::str::from_utf8(part).ok()?.parse().ok()
            } else {
                None
            }
        };
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let (year, month, day) = (digits(0..4)?, digits(5..7)?, digits(8..10)?);
        let days = days_from_civil(year, month, day)?;
        // A date that does not exist (30 February) comes back as another one.
        (civil(days) == (year, month, day)).then_some(Self(days))
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = civil(self.0);
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

/// Days since 1970-01-01 of a civil date; `None` before 1970 or for a month or day out of range.
fn days_from_civil(year: u32, month: u32, day: u32) -> Option<u32> {
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Howard Hinnant's algorithm, years counted from March.
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (i64::from(month) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    u32::try_from(era * 146_097 + doe - 719_468).ok()
}

/// The civil date (year, month, day) of a number of days since 1970-01-01.
fn civil(days: u32) -> (u32, u32, u32) {
    let z = i64::from(days) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    // invariant: the inputs are days of a u32, so the date's parts are small and positive.
    let part = |n: i64| u32::try_from(n).unwrap_or(0);
    (part(year), part(month), part(day))
}
