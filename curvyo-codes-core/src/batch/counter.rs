//! The counter data source of a QR series: start, end, step, digits, prefix and suffix to the value of each row.

/// The most rows one series holds (criterion 62, **Proposal**).
pub const MAX_ROWS: u32 = 10_000;
/// The largest magnitude of start, end and step.
pub const LIMIT: i64 = 1_000_000_000_000_000;
/// The most digits a value is padded to.
pub const MAX_DIGITS: u32 = 18;
/// The most bytes of a prefix or a suffix.
pub const MAX_AFFIX_BYTES: usize = 64;

/// Why a counter makes no series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CounterError {
    /// Step 0 never reaches End.
    #[error("step 0 makes no series")]
    StepZero,
    /// Start, End or Step is beyond plus or minus 10^15.
    #[error("{0} is beyond the limit of 10^15")]
    OutOfRange(&'static str),
    /// Start is beyond End in the direction of Step.
    #[error("start is beyond end for this step")]
    StartBeyondEnd,
    /// More rows than one series holds.
    #[error("more than {limit} codes")]
    TooMany {
        /// The limit.
        limit: u32,
    },
    /// Digits above 18.
    #[error("digits above {MAX_DIGITS}")]
    DigitsTooMany,
    /// A prefix over 64 bytes.
    #[error("the prefix is longer than {MAX_AFFIX_BYTES} bytes")]
    PrefixTooLong,
    /// A suffix over 64 bytes.
    #[error("the suffix is longer than {MAX_AFFIX_BYTES} bytes")]
    SuffixTooLong,
}

/// The settings of a counter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counter {
    /// The first value.
    pub start: i64,
    /// The value the series does not pass.
    pub end: i64,
    /// The difference between two values; not 0.
    pub step: i64,
    /// The magnitude is zero-padded to this many digits, never cut.
    pub digits: u32,
    /// Literal text before the value.
    pub prefix: String,
    /// Literal text after the value.
    pub suffix: String,
}

impl Default for Counter {
    fn default() -> Self {
        Self {
            start: 1,
            end: 100,
            step: 1,
            digits: 0,
            prefix: String::new(),
            suffix: String::new(),
        }
    }
}

impl Counter {
    /// The number of rows.
    ///
    /// # Errors
    /// The first rule the counter breaks, in the order of the fields.
    pub fn count(&self) -> Result<u32, CounterError> {
        for (name, value) in [
            ("start", self.start),
            ("end", self.end),
            ("step", self.step),
        ] {
            if value.abs() > LIMIT {
                return Err(CounterError::OutOfRange(name));
            }
        }
        if self.step == 0 {
            return Err(CounterError::StepZero);
        }
        if self.digits > MAX_DIGITS {
            return Err(CounterError::DigitsTooMany);
        }
        if self.prefix.len() > MAX_AFFIX_BYTES {
            return Err(CounterError::PrefixTooLong);
        }
        if self.suffix.len() > MAX_AFFIX_BYTES {
            return Err(CounterError::SuffixTooLong);
        }
        let span = self.end - self.start;
        if (self.step > 0) != (span >= 0) && span != 0 {
            return Err(CounterError::StartBeyondEnd);
        }
        // invariant: both operands are within 2e15, so the sum cannot overflow an i64.
        let count = span / self.step + 1;
        u32::try_from(count)
            .ok()
            .filter(|count| *count <= MAX_ROWS)
            .ok_or(CounterError::TooMany { limit: MAX_ROWS })
    }

    /// The value of the row at `index` (0 based), as written.
    #[must_use]
    pub fn value(&self, index: u32) -> String {
        let number = self
            .start
            .saturating_add(self.step.saturating_mul(i64::from(index)));
        let magnitude = number.unsigned_abs();
        let sign = if number < 0 { "-" } else { "" };
        let width = self.digits as usize;
        format!("{}{sign}{magnitude:0width$}{}", self.prefix, self.suffix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counter(start: i64, end: i64, step: i64, digits: u32) -> Counter {
        Counter {
            start,
            end,
            step,
            digits,
            ..Counter::default()
        }
    }

    #[test]
    fn counts_with_an_end_that_is_not_hit() {
        assert_eq!(counter(1, 10, 3, 0).count(), Ok(4));
        assert_eq!(counter(1, 10, 3, 0).value(3), "10");
        assert_eq!(counter(1, 1, 1, 0).count(), Ok(1));
        assert_eq!(counter(10, 1, -3, 0).count(), Ok(4));
    }

    #[test]
    fn the_sign_comes_before_the_padding() {
        assert_eq!(counter(-7, 0, 1, 3).value(0), "-007");
        let c = Counter {
            prefix: "SN-".into(),
            suffix: "x".into(),
            ..counter(1, 5, 1, 4)
        };
        assert_eq!(c.value(1), "SN-0002x");
    }

    #[test]
    fn rules() {
        assert_eq!(counter(1, 5, 0, 0).count(), Err(CounterError::StepZero));
        assert_eq!(
            counter(5, 1, 1, 0).count(),
            Err(CounterError::StartBeyondEnd)
        );
        assert_eq!(
            counter(1, 5, -1, 0).count(),
            Err(CounterError::StartBeyondEnd)
        );
        assert_eq!(
            counter(1, 10_001, 1, 0).count(),
            Err(CounterError::TooMany { limit: 10_000 })
        );
        assert_eq!(counter(1, 10_000, 1, 0).count(), Ok(10_000));
        assert_eq!(
            counter(-LIMIT, LIMIT + 1, 1, 0).count(),
            Err(CounterError::OutOfRange("end"))
        );
        assert_eq!(
            counter(-LIMIT, LIMIT, 1, 0).count(),
            Err(CounterError::TooMany { limit: 10_000 })
        );
        assert_eq!(
            counter(1, 5, 1, 19).count(),
            Err(CounterError::DigitsTooMany)
        );
        assert_eq!(
            counter(i64::MIN / 8, 1, 1, 0).count(),
            Err(CounterError::OutOfRange("start"))
        );
    }

    #[test]
    fn a_value_at_the_limit_pads_without_overflow() {
        assert_eq!(counter(LIMIT, LIMIT, 1, 18).value(0), "001000000000000000");
    }
}
