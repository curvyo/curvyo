//! The one pure function that turns a measurement into a proposed correction (ADR je51).
//!
//! Slice 11 builds the steps-per-mm kind; the power and offset kinds of slices 12 and 16 are new
//! arms of the `#[non_exhaustive]` enums, so the callers match with a wildcard and stay as they are.
//! No I/O, no clock: the caller passes everything in, and nothing here is stored.

use crate::setup_units::{LengthMm, StepsPerMm, Watts};

mod guard;
mod second;
pub use guard::{Expiry, IDLE_LIMIT, Life, clock, clock_is_sane, state_is_idle};
pub use second::{Drift, drift, second_entry};

/// A correction above this many percent needs a second, agreeing measurement (S11-C2, ADR je51).
pub const SECOND_ENTRY_PERCENT: f64 = 5.0;
/// The largest steps per mm a proposal may be (no real axis comes near; it keeps absurd ratios out).
pub const MAX_STEPS_PER_MM: f64 = 1_000_000.0;
/// An offset change above this many mm needs a second, agreeing measurement (S14-C3).
pub const SECOND_ENTRY_MM: f64 = 2.0;
/// A typed power reading is known to this share of itself (S14-C2, ADR je51 decision 2).
pub const METER_ACCURACY_PERCENT: f64 = 2.0;
/// A measured length outside this share of the commanded one is flagged "far" (S11-C2).
pub const FAR_RATIO: (f64, f64) = (0.5, 2.0);

/// Where a measured value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// The maker typed it.
    Typed,
    /// The maker typed the readings of a power meter (slice 12).
    Meter,
    /// A probe cycle read it (slice 16).
    Probe,
}

impl Source {
    /// The words of the proposal's second line.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Typed => "From your measurement",
            Self::Meter => "From the power meter readings",
            Self::Probe => "From the probe",
        }
    }
}

/// How exactly a measurement is known, in the unit of its kind: mm for a length or an offset
/// (a typed length: 0.05 mm, a probe: its repeatability), watts for a power reading (2 % of it).
/// Both are **Proposals** of ADR je51.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accuracy(pub LengthMm);

impl Accuracy {
    /// The default of a typed length.
    #[must_use]
    pub fn typed_length() -> Self {
        Self(LengthMm(0.05))
    }
}

/// What was measured.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Measured {
    /// An axis moved `commanded` and the maker found `measured`; `old` is the controller's value.
    Steps {
        /// The controller's last read of the key.
        old: StepsPerMm,
        /// The length the head was told to move.
        commanded: LengthMm,
        /// The length the maker measured.
        measured: LengthMm,
    },
    /// The head's optical power: the power meter read `measured` at the full `S`, where the
    /// profile has `old` (S12-C10). A proposal of this kind has no lengths: `commanded` and
    /// `measured` of the [`Proposal`] are 0 mm.
    Watts {
        /// The head's `optical_power` now.
        old: Watts,
        /// The meter's reading at the full `S`.
        measured: Watts,
    },
    /// A probe cycle found a work offset (S16-C8): the system's `old` value on the axis and the
    /// `new` one that puts the work zero at the probed point. A proposal of this kind has no
    /// lengths: `commanded` and `measured` of the [`Proposal`] are 0 mm.
    Offset {
        /// The work offset of the axis now.
        old: LengthMm,
        /// The offset that puts the zero at the probed point.
        new: LengthMm,
    },
}

/// One measurement with its source and accuracy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measurement {
    /// The numbers.
    pub what: Measured,
    /// Where they came from.
    pub source: Source,
    /// How exact they are.
    pub accuracy: Accuracy,
}

impl Measurement {
    /// A steps-per-mm measurement the maker typed.
    #[must_use]
    pub fn typed_steps(old: StepsPerMm, commanded: LengthMm, measured: LengthMm) -> Self {
        Self {
            what: Measured::Steps {
                old,
                commanded,
                measured,
            },
            source: Source::Typed,
            accuracy: Accuracy::typed_length(),
        }
    }
}

/// A value in the unit of its kind.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Quantity {
    /// Steps per mm.
    Steps(StepsPerMm),
    /// Optical power in watts.
    Watts(Watts),
    /// A work offset of one axis in mm.
    Offset(LengthMm),
}

/// How far the new value is from the old.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Change {
    /// Percent of the old value, from the rounded new value.
    Percent(f64),
    /// The new value minus the old one, in mm (a work offset).
    Difference(f64),
}

/// A proposed correction (never written by this crate).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Proposal {
    /// The controller's value now.
    pub old: Quantity,
    /// What is proposed, rounded to what the controller stores.
    pub new: Quantity,
    /// The change from `old` to `new`.
    pub change: Change,
    /// The commanded length of the measurement.
    pub commanded: LengthMm,
    /// The measured length.
    pub measured: LengthMm,
    /// Where the measurement came from.
    pub source: Source,
    /// How exact it is.
    pub accuracy: Accuracy,
    /// Above 5 %: the maker measures a second time before the press is possible.
    pub needs_second_entry: bool,
    /// The measured length is outside 50 % to 200 % of the commanded one: flagged, not refused.
    pub far: bool,
}

impl Proposal {
    /// The old and the new steps per mm of a steps proposal.
    #[must_use]
    pub fn steps(&self) -> Option<(f64, f64)> {
        match (self.old, self.new) {
            (Quantity::Steps(old), Quantity::Steps(new)) => Some((old.0, new.0)),
            _ => None,
        }
    }

    /// The old and the new watts of a power-scale proposal.
    #[must_use]
    pub fn watts(&self) -> Option<(f64, f64)> {
        match (self.old, self.new) {
            (Quantity::Watts(old), Quantity::Watts(new)) => Some((old.0, new.0)),
            _ => None,
        }
    }

    /// The change in percent.
    #[must_use]
    pub fn percent(&self) -> f64 {
        match self.change {
            Change::Percent(v) => v,
            Change::Difference(_) => 0.0,
        }
    }

    /// The old and the new work offset of an offset proposal.
    #[must_use]
    pub fn offset(&self) -> Option<(f64, f64)> {
        match (self.old, self.new) {
            (Quantity::Offset(old), Quantity::Offset(new)) => Some((old.0, new.0)),
            _ => None,
        }
    }

    /// The difference in mm of an offset proposal.
    #[must_use]
    pub fn difference(&self) -> Option<f64> {
        match self.change {
            Change::Difference(d) => Some(d),
            Change::Percent(_) => None,
        }
    }
}

/// What a measurement came to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    /// The machine is as exact as the measurement: no change is proposed.
    WithinTolerance {
        /// How far the measured length was from the commanded one.
        residual: LengthMm,
    },
    /// A correction.
    Propose(Proposal),
}

/// Why a measurement gives no proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MeasureError {
    /// The measured length is zero, negative or not a number.
    #[error("A positive number")]
    NotPositive,
    /// The commanded length is zero, negative or not a number.
    #[error("The commanded length must be a positive number")]
    BadCommanded,
    /// The controller's value is zero, negative or not a number.
    #[error("The controller's value is not a positive number")]
    BadOld,
    /// The corrected value is not a number the controller can store.
    #[error("The measurement gives a value the controller cannot store")]
    Absurd,
    /// The accuracy of the measurement is zero, negative or not a number.
    #[error("The accuracy of the measurement is not a positive number")]
    BadAccuracy,
    /// An offset is not a finite number of a sane size.
    #[error("An offset is not a number the controller can store")]
    NotFinite,
}

/// The two measurements of one correction do not agree.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum SecondError {
    /// The second measurement is not one.
    #[error(transparent)]
    Measure(#[from] MeasureError),
    /// The two lengths differ by more than the accuracy; nothing is proposed.
    #[error("The two measurements differ by {:.3} mm", difference.0)]
    Disagree {
        /// The difference of the two measured lengths.
        difference: LengthMm,
    },
    /// The second measurement is not of the same commanded length and value as the first.
    #[error("The second measurement is of another move")]
    Other,
}

/// What the controller stores: three decimals.
#[must_use]
pub fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// The raw formula of S11-C1: `old * commanded / measured`, rounded to three decimals.
#[must_use]
pub fn steps_formula(old: f64, commanded: f64, measured: f64) -> f64 {
    round3(old * commanded / measured)
}

/// The smallest steps per mm the controller's value may have for a correction to be sane: below
/// it (or subnormal) the percentage of a change is meaningless.
pub const MIN_OLD_STEPS_PER_MM: f64 = 0.001;

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

/// The largest accuracy that makes sense (mm or watts); it keeps the integer comparison exact.
const MAX_ACCURACY: f64 = 1_000_000.0;
/// The largest work offset in mm a proposal may have.
pub const MAX_OFFSET_MM: f64 = 1_000_000.0;

/// Float noise of a subtraction of two lengths (far below a micrometre): a residual within this
/// of the accuracy is "exactly the accuracy", which is not smaller than it (S14-C2).
const NOISE: f64 = 1e-9;

/// Whether `residual` is smaller than `accuracy` (both checked numbers in mm or watts): exactly the
/// accuracy is not, and `100.05 - 100.0` is exactly 0.05 although a float says 0.04999999999999716.
pub(super) fn smaller_than(residual: f64, accuracy: f64) -> bool {
    residual < accuracy - NOISE
}

/// The accuracy of a measurement, checked once at the boundary.
fn check_accuracy(accuracy: Accuracy) -> Result<(), MeasureError> {
    if positive(accuracy.0.0) && accuracy.0.0 <= MAX_ACCURACY {
        Ok(())
    } else {
        Err(MeasureError::BadAccuracy)
    }
}

/// The proposal of one measurement.
///
/// # Errors
/// [`MeasureError`] for a zero, negative or non-finite number, or a result the controller cannot
/// store (not finite, or `0.000` after rounding).
pub fn correct(m: &Measurement) -> Result<Outcome, MeasureError> {
    let (old, commanded, measured) = match m.what {
        Measured::Steps {
            old,
            commanded,
            measured,
        } => (old, commanded, measured),
        Measured::Watts { old, measured } => return correct_watts(m, old, measured),
        Measured::Offset { old, new } => return correct_offset(m, old, new),
    };
    if !positive(measured.0) {
        return Err(MeasureError::NotPositive);
    }
    if !positive(commanded.0) {
        return Err(MeasureError::BadCommanded);
    }
    if !positive(old.0) || old.0 < MIN_OLD_STEPS_PER_MM || old.0 > MAX_STEPS_PER_MM {
        return Err(MeasureError::BadOld);
    }
    check_accuracy(m.accuracy)?;
    let residual = LengthMm((measured.0 - commanded.0).abs());
    if !residual.0.is_finite() {
        return Err(MeasureError::Absurd);
    }
    if smaller_than(residual.0, m.accuracy.0.0) {
        return Ok(Outcome::WithinTolerance { residual });
    }
    let new = steps_formula(old.0, commanded.0, measured.0);
    if !positive(new) || new > MAX_STEPS_PER_MM {
        return Err(MeasureError::Absurd);
    }
    if (new - round3(old.0)).abs() < 5e-4 {
        // The rounded value is the old one: the residual is below what the controller stores.
        return Ok(Outcome::WithinTolerance { residual });
    }
    let percent = (new - old.0) / old.0 * 100.0;
    let ratio = measured.0 / commanded.0;
    Ok(Outcome::Propose(Proposal {
        old: Quantity::Steps(old),
        new: Quantity::Steps(StepsPerMm(new)),
        change: Change::Percent(percent),
        commanded,
        measured,
        source: m.source,
        accuracy: m.accuracy,
        needs_second_entry: percent.abs() > SECOND_ENTRY_PERCENT,
        far: ratio < FAR_RATIO.0 || ratio > FAR_RATIO.1,
    }))
}

/// The most watts a head's power may be (a sanity bound; the profile field accepts the same).
pub const MAX_WATTS: f64 = 1_000_000.0;

/// What the profile stores of a power: one decimal.
#[must_use]
pub fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// The power-scale kind of [`correct`]: the meter's reading at the full `S` becomes the head's
/// `optical_power`, rounded to a tenth of a watt. A reading that rounds to the old value gives
/// `WithinTolerance`; a second measurement is never asked for (the maker reads the proposal and
/// presses).
fn correct_watts(m: &Measurement, old: Watts, measured: Watts) -> Result<Outcome, MeasureError> {
    if !positive(measured.0) {
        return Err(MeasureError::NotPositive);
    }
    if !positive(old.0) || old.0 > MAX_WATTS {
        return Err(MeasureError::BadOld);
    }
    check_accuracy(m.accuracy)?;
    let new = round1(measured.0);
    if !positive(new) || new > MAX_WATTS {
        return Err(MeasureError::Absurd);
    }
    let zero = LengthMm(0.0);
    let residual = LengthMm((new - round1(old.0)).abs());
    if residual.0 < 5e-2 || smaller_than(residual.0, m.accuracy.0.0) {
        return Ok(Outcome::WithinTolerance { residual });
    }
    let percent = (new - old.0) / old.0 * 100.0;
    Ok(Outcome::Propose(Proposal {
        old: Quantity::Watts(old),
        new: Quantity::Watts(Watts(new)),
        change: Change::Percent(percent),
        commanded: zero,
        measured: zero,
        source: m.source,
        accuracy: m.accuracy,
        needs_second_entry: percent.abs() > SECOND_ENTRY_PERCENT,
        far: false,
    }))
}

/// The work-offset kind of [`correct`]: the offset is stored with three decimals; one that
/// rounds to the old value gives `WithinTolerance`, else the difference is the proposal.
fn correct_offset(m: &Measurement, old: LengthMm, new: LengthMm) -> Result<Outcome, MeasureError> {
    let sane = |v: f64| v.is_finite() && v.abs() <= MAX_OFFSET_MM;
    if !sane(old.0) || !sane(new.0) {
        return Err(MeasureError::NotFinite);
    }
    check_accuracy(m.accuracy)?;
    let (old3, new3) = (round3(old.0), round3(new.0));
    let zero = LengthMm(0.0);
    let residual = LengthMm((new3 - old3).abs());
    if residual.0 < 5e-4 || smaller_than(residual.0, m.accuracy.0.0) {
        return Ok(Outcome::WithinTolerance { residual });
    }
    Ok(Outcome::Propose(Proposal {
        old: Quantity::Offset(LengthMm(old3)),
        new: Quantity::Offset(LengthMm(new3)),
        change: Change::Difference(round3(new3 - old3)),
        commanded: zero,
        measured: zero,
        source: m.source,
        accuracy: m.accuracy,
        needs_second_entry: residual.0 > SECOND_ENTRY_MM,
        far: false,
    }))
}

impl Measurement {
    /// A work-offset measurement of a probe cycle (S16-C8): `old` and `new` offset of one axis,
    /// `repeatability` the probe's accuracy.
    #[must_use]
    pub fn probed_offset(old: LengthMm, new: LengthMm, repeatability: LengthMm) -> Self {
        Self {
            what: Measured::Offset { old, new },
            source: Source::Probe,
            accuracy: Accuracy(repeatability),
        }
    }

    /// A power-scale measurement from a power meter: `measured` watts at the full `S` where the
    /// head has `old`; a typed reading is known to 2 % of itself.
    #[must_use]
    pub fn meter_watts(old: Watts, measured: Watts) -> Self {
        let accuracy = if positive(measured.0) {
            measured.0 * METER_ACCURACY_PERCENT / 100.0
        } else {
            0.0
        };
        Self {
            what: Measured::Watts { old, measured },
            source: Source::Meter,
            accuracy: Accuracy(LengthMm(accuracy)),
        }
    }
}

/// "811.359": a value as the controller prints it, three decimals.
#[must_use]
pub fn steps_text(value: f64) -> String {
    format!("{value:.3}")
}

/// "+1.42 %" or "−4.50 %" (a true minus sign).
#[must_use]
pub fn percent_text(percent: f64) -> String {
    let rounded = (percent * 100.0).round() / 100.0;
    if rounded < 0.0 {
        format!("\u{2212}{:.2} %", -rounded)
    } else {
        format!("+{rounded:.2} %")
    }
}

#[cfg(test)]
mod tests;
