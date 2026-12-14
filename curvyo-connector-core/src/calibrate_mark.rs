//! The air move of a mill's Calibrate Mark as legs, one `MovePath` per press (`specs/3q0n`
//! S11-C4 and C6, ADR p4a3 decision 2).
//!
//! The head moves along one axis by the commanded length with no cutting move; on X and Y the
//! first leg raises Z to the top of its travel, and only when the position is known. A move that
//! would leave a known travel is refused with the number and nothing is sent. The checks of the
//! path itself (homing, `$22`) stay `check_path`'s.

use crate::jog::{Feed, TravelBox};
use crate::millimetres::Millimetres;
use crate::move_path::Leg;

/// The axis that is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkAxis {
    /// X.
    X,
    /// Y.
    Y,
    /// Z, moving up.
    Z,
}

impl MarkAxis {
    /// The axis letter.
    #[must_use]
    pub fn letter(self) -> char {
        match self {
            Self::X => 'X',
            Self::Y => 'Y',
            Self::Z => 'Z',
        }
    }
}

/// Why a Mark is not made.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum MarkError {
    /// The length is not a positive number.
    #[error("A positive number")]
    NotALength,
    /// The target lies outside the known travel.
    #[error("{axis} {target:.3} is outside the travel ({low} to {high} mm).")]
    OutsideTravel {
        /// The axis letter.
        axis: char,
        /// Where the move would end (machine mm).
        target: f64,
        /// The travel's low end.
        low: f64,
        /// The travel's high end.
        high: f64,
    },
}

/// How far past the travel's edge a target may be and still count inside (`check_path`'s).
const EDGE_MM: f64 = 0.001;

fn trimmed(v: f64) -> f64 {
    // invariant: a travel end is finite and rounds to three decimals without overflow.
    (v * 1000.0).round() / 1000.0
}

/// The legs of the air move of `length` along `axis` from `start` (machine mm): Z to `z_top`
/// first for X and Y when it is given (the position and the travel are known), then one move
/// toward plus at `feed`.
///
/// # Errors
/// [`MarkError`], with nothing to send.
pub fn mill_legs(
    start: [f64; 3],
    axis: MarkAxis,
    length: Millimetres,
    travel: Option<&TravelBox>,
    z_top: Option<Millimetres>,
    feed: Feed,
) -> Result<Vec<Leg>, MarkError> {
    if !(length.0.is_finite() && length.0 > 0.0) {
        return Err(MarkError::NotALength);
    }
    let index = match axis {
        MarkAxis::X => 0,
        MarkAxis::Y => 1,
        MarkAxis::Z => 2,
    };
    let target = start[index] + length.0;
    let range = travel.and_then(|t| match axis {
        MarkAxis::X => Some([t.min[0], t.max[0]]),
        MarkAxis::Y => Some([t.min[1], t.max[1]]),
        MarkAxis::Z => t.z,
    });
    if let Some([low, high]) = range
        && (target < low - EDGE_MM || target > high + EDGE_MM)
    {
        return Err(MarkError::OutsideTravel {
            axis: axis.letter(),
            target,
            low: trimmed(low),
            high: trimmed(high),
        });
    }
    let mut legs = Vec::new();
    if let (Some(top), true) = (z_top, axis != MarkAxis::Z)
        && start[2] < top.0 - EDGE_MM
    {
        legs.push(Leg {
            x: None,
            y: None,
            z: Some(top),
            feed,
        });
    }
    let to = Some(Millimetres(target));
    legs.push(Leg {
        x: to.filter(|_| axis == MarkAxis::X),
        y: to.filter(|_| axis == MarkAxis::Y),
        z: to.filter(|_| axis == MarkAxis::Z),
        feed,
    });
    Ok(legs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn travel() -> TravelBox {
        TravelBox::new([300.0, 200.0], [false, false]).with_z(60.0)
    }

    #[test]
    fn s11_c4_x_and_y_raise_z_first_then_move_plus_and_z_moves_up_alone() {
        let top = Some(Millimetres(-1.0));
        let legs = mill_legs(
            [-250.0, -100.0, -20.0],
            MarkAxis::X,
            Millimetres(100.0),
            Some(&travel()),
            top,
            Feed(500.0),
        )
        .unwrap();
        assert_eq!(legs.len(), 2);
        assert_eq!((legs[0].x, legs[0].y, legs[0].z), (None, None, top));
        assert_eq!(
            (legs[1].x, legs[1].y, legs[1].z),
            (Some(Millimetres(-150.0)), None, None)
        );
        let z = mill_legs(
            [-10.0, -10.0, -30.0],
            MarkAxis::Z,
            Millimetres(10.0),
            Some(&travel()),
            top,
            Feed(200.0),
        )
        .unwrap();
        assert_eq!(z.len(), 1);
        assert_eq!(z[0].z, Some(Millimetres(-20.0)));
        let y = mill_legs(
            [-10.0, -150.0, -1.0],
            MarkAxis::Y,
            Millimetres(100.0),
            None,
            None,
            Feed(500.0),
        )
        .unwrap();
        assert_eq!(y.len(), 1, "an unknown position lists no raise leg");
    }

    #[test]
    fn s11_c6_a_target_outside_the_travel_is_refused_with_the_number() {
        let e = mill_legs(
            [-50.0, 0.0, 0.0],
            MarkAxis::X,
            Millimetres(100.0),
            Some(&travel()),
            None,
            Feed(500.0),
        )
        .unwrap_err();
        assert_eq!(
            e.to_string(),
            "X 50.000 is outside the travel (-300 to 0 mm)."
        );
        assert_eq!(
            mill_legs(
                [0.0; 3],
                MarkAxis::X,
                Millimetres(0.0),
                None,
                None,
                Feed(500.0)
            ),
            Err(MarkError::NotALength)
        );
        assert!(
            mill_legs(
                [0.0; 3],
                MarkAxis::X,
                Millimetres(f64::NAN),
                None,
                None,
                Feed(500.0)
            )
            .is_err()
        );
    }
}
