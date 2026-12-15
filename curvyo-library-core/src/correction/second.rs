//! The second measurement of one correction and the drift between two measurements of one
//! reference (S14-C3, S14-C8): the same rule for steps, power and offsets.

use super::Accuracy;
use super::{
    MeasureError, Measured, Measurement, Proposal, Quantity, SecondError, positive, round1, round3,
};
use crate::setup_units::LengthMm;

/// Whether two measurements of one reference agree within the accuracy, or the position was lost
/// between them (S14-C3, S14-C8): the loop never guesses a cause.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drift {
    /// The two agree within the accuracy.
    Agree,
    /// They differ by more than the accuracy with no setting changed.
    PositionLost {
        /// How far apart they are.
        difference: LengthMm,
    },
}

/// Compares two measurements of the same reference.
#[must_use]
pub fn drift(first: f64, second: f64, accuracy: Accuracy) -> Drift {
    let difference = (second - first).abs();
    // A number that is not one, or an accuracy that is not one, never agrees; the rounding of a
    // stored value is no disagreement.
    let sane = difference.is_finite() && accuracy.0.0.is_finite() && accuracy.0.0 > 0.0;
    if !sane || difference > accuracy.0.0 + 1e-9 {
        Drift::PositionLost {
            difference: LengthMm(difference),
        }
    } else {
        Drift::Agree
    }
}

/// The proposal `first` with its second measurement `again` (the same kind, of the same old
/// value): the two agree within the accuracy, then the press is possible (`needs_second_entry`
/// is cleared); else nothing is proposed.
///
/// # Errors
/// [`SecondError`].
pub fn second_entry(first: &Proposal, again: &Measurement) -> Result<Proposal, SecondError> {
    // The first proposal is a checked one; the second measurement is checked here, once.
    let sane = |v: f64| v.is_finite() && v.abs() <= super::MAX_OFFSET_MM;
    let numbers_ok = match again.what {
        Measured::Steps { measured, .. } => positive(measured.0),
        Measured::Watts { measured, .. } => positive(measured.0),
        Measured::Offset { old, new } => {
            if !sane(old.0) || !sane(new.0) {
                return Err(MeasureError::NotFinite.into());
            }
            true
        }
    };
    if !numbers_ok {
        return Err(MeasureError::NotPositive.into());
    }
    let (second, first_value) = match again.what {
        Measured::Steps {
            old,
            commanded,
            measured,
        } => {
            if !positive(measured.0) {
                return Err(MeasureError::NotPositive.into());
            }
            if first.old != Quantity::Steps(old) || first.commanded != commanded {
                return Err(SecondError::Other);
            }
            (measured.0, first.measured.0)
        }
        Measured::Watts { old, measured } => {
            if !positive(measured.0) {
                return Err(MeasureError::NotPositive.into());
            }
            let (Quantity::Watts(was), Quantity::Watts(new)) = (first.old, first.new) else {
                return Err(SecondError::Other);
            };
            if was != old {
                return Err(SecondError::Other);
            }
            (round1(measured.0), new.0)
        }
        Measured::Offset { old, new } => {
            let (Quantity::Offset(was), Quantity::Offset(first_new)) = (first.old, first.new)
            else {
                return Err(SecondError::Other);
            };
            if was != LengthMm(round3(old.0)) {
                return Err(SecondError::Other);
            }
            (round3(new.0), first_new.0)
        }
    };
    match drift(first_value, second, first.accuracy) {
        Drift::Agree => Ok(Proposal {
            needs_second_entry: false,
            ..*first
        }),
        Drift::PositionLost { difference } => Err(SecondError::Disagree { difference }),
    }
}
