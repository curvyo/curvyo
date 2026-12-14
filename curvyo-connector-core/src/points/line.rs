//! The G-code line of a write on a point row, the one function every entry point uses
//! (`specs/3q0n` S4c-C3 to C5, ADR sznq decision 2).

use super::{AxesPick, PointKey, PointSet};
use crate::millimetres::Millimetres;

/// Why a write on a row is no line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PointError {
    /// The pair of row and action does not exist (typed values for `G28`, Activate on `G92`).
    #[error("This row does not take that.")]
    Malformed,
    /// No axis is picked or typed.
    #[error("No axis picked.")]
    NoAxis,
    /// A typed value is not a finite number.
    #[error("A value is not a number.")]
    NotANumber,
}

/// A coordinate as the line carries it: three decimals, trailing zeros dropped.
fn number(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

fn words(x: Option<f64>, y: Option<f64>, z: Option<f64>) -> Result<String, PointError> {
    let mut out = String::new();
    for (letter, value) in [('X', x), ('Y', y), ('Z', z)] {
        if let Some(value) = value {
            if !value.is_finite() {
                return Err(PointError::NotANumber);
            }
            out.push(' ');
            out.push(letter);
            out.push_str(&number(value));
        }
    }
    if out.is_empty() {
        return Err(PointError::NoAxis);
    }
    Ok(out)
}

fn picked(axes: AxesPick) -> Result<String, PointError> {
    let zero = |on: bool| on.then_some(0.0);
    words(zero(axes.x), zero(axes.y), zero(axes.z))
}

fn typed(
    x: Option<Millimetres>,
    y: Option<Millimetres>,
    z: Option<Millimetres>,
) -> Result<String, PointError> {
    words(x.map(|v| v.0), y.map(|v| v.0), z.map(|v| v.0))
}

/// The line that does `how` to `key`.
///
/// # Errors
/// [`PointError`] for a pair that does not exist, no axis or a value that is not a number.
pub fn line(key: PointKey, how: PointSet) -> Result<String, PointError> {
    match (key, how) {
        (PointKey::G28, PointSet::Here { .. }) => Ok("G28.1".to_owned()),
        (PointKey::G30, PointSet::Here { .. }) => Ok("G30.1".to_owned()),
        (PointKey::G92, PointSet::Here { axes }) => Ok(format!("G92{}", picked(axes)?)),
        (PointKey::G92, PointSet::Clear) => Ok("G92.1".to_owned()),
        (PointKey::G92, _) => Err(PointError::Malformed),
        (key, PointSet::Here { axes }) => {
            let p = key.system().ok_or(PointError::Malformed)?;
            Ok(format!("G10 L20 P{p}{}", picked(axes)?))
        }
        (key, PointSet::Values { x, y, z } | PointSet::ActiveValues { x, y, z }) => {
            let p = key.system().ok_or(PointError::Malformed)?;
            Ok(format!("G10 L20 P{p}{}", typed(x, y, z)?))
        }
        (key, PointSet::Activate) if key.system().is_some() => Ok(key.name().to_owned()),
        _ => Err(PointError::Malformed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::unnecessary_wraps)] // the fields it fills are options
    fn mm(v: f64) -> Option<Millimetres> {
        Some(Millimetres(v))
    }

    #[test]
    fn s4c_c03_the_stored_positions_are_set_by_their_own_word_alone() {
        let here = PointSet::Here {
            axes: AxesPick::ALL,
        };
        assert_eq!(line(PointKey::G28, here), Ok("G28.1".to_owned()));
        assert_eq!(line(PointKey::G30, here), Ok("G30.1".to_owned()));
        let typed = PointSet::Values {
            x: mm(1.0),
            y: None,
            z: None,
        };
        assert_eq!(line(PointKey::G28, typed), Err(PointError::Malformed));
        assert_eq!(
            line(PointKey::G30, PointSet::Activate),
            Err(PointError::Malformed)
        );
    }

    #[test]
    fn s4c_c04_the_exact_lines_of_every_action() {
        let pick = |x, y, z| PointSet::Here {
            axes: AxesPick { x, y, z },
        };
        let table = [
            (PointKey::G54, pick(true, true, false), "G10 L20 P1 X0 Y0"),
            (PointKey::G55, pick(false, false, true), "G10 L20 P2 Z0"),
            (
                PointKey::G59,
                AxesPick::ALL.into_here(),
                "G10 L20 P6 X0 Y0 Z0",
            ),
            (PointKey::G57, PointSet::Activate, "G57"),
            (PointKey::G92, pick(true, false, true), "G92 X0 Z0"),
            (PointKey::G92, PointSet::Clear, "G92.1"),
        ];
        for (key, how, text) in table {
            assert_eq!(line(key, how).as_deref(), Ok(text), "{key} {how:?}");
        }
        let values = PointSet::Values {
            x: mm(12.5),
            y: mm(-0.0004),
            z: mm(-3.0),
        };
        assert_eq!(
            line(PointKey::G56, values).as_deref(),
            Ok("G10 L20 P3 X12.5 Y0 Z-3")
        );
        // G92 takes Here and Clear only (ADR sznq decision 2).
        assert_eq!(line(PointKey::G92, values), Err(PointError::Malformed));
        assert_eq!(
            line(PointKey::G54, pick(false, false, false)),
            Err(PointError::NoAxis)
        );
        assert_eq!(
            line(PointKey::G54, PointSet::Clear),
            Err(PointError::Malformed)
        );
        assert_eq!(
            line(
                PointKey::G54,
                PointSet::Values {
                    x: mm(f64::NAN),
                    y: None,
                    z: None
                }
            ),
            Err(PointError::NotANumber)
        );
    }

    impl AxesPick {
        fn into_here(self) -> PointSet {
            PointSet::Here { axes: self }
        }
    }
}
