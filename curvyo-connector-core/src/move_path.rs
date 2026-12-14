//! A path of legs in machine coordinates and the rule that checks it before the first byte
//! (`specs/3q0n` S4c-C10, C12, ADR sznq decision 4).

use serde::{Deserialize, Serialize};

use crate::jog::{Feed, TravelBox};
use crate::millimetres::Millimetres;

/// The most legs one path carries.
pub const MAX_LEGS: usize = 64;
/// How far past the travel's edge a target may be and still count inside: three decimals.
const EDGE_TOLERANCE_MM: f64 = 0.001;

/// One move to a machine position: the axes that are present move, the others stay.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Leg {
    /// Machine X, when it moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<Millimetres>,
    /// Machine Y, when it moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<Millimetres>,
    /// Machine Z, when it moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<Millimetres>,
    /// The feed before the controller's own cap per axis.
    pub feed: Feed,
}

impl Leg {
    /// The target after this leg, from `from`.
    #[must_use]
    pub fn target(&self, from: [f64; 3]) -> [f64; 3] {
        [
            self.x.map_or(from[0], |m| m.0),
            self.y.map_or(from[1], |m| m.0),
            self.z.map_or(from[2], |m| m.0),
        ]
    }
}

/// Why a path is not run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    /// No leg, more than [`MAX_LEGS`], a leg without an axis or a value that is not a number.
    #[error("The path is not a path.")]
    Malformed,
    /// Homing is on and the machine is not homed.
    #[error("Home first.")]
    HomeRequired,
    /// A target lies outside the travel.
    #[error("Outside the travel.")]
    OutsideTravel,
}

/// Whether `legs`, run from machine position `from`, may go to the controller. With `$22=1`
/// (`homing_on`) and not homed: `HomeRequired`. Homed, a target outside `within` is refused,
/// never clamped. Unhomed with homing off, or with the travel unknown, nothing is checked here
/// and the controller's soft limits decide (permit over refuse).
///
/// # Errors
/// [`PathError`].
pub fn check_path(
    legs: &[Leg],
    from: [f64; 3],
    within: Option<&TravelBox>,
    homed: bool,
    homing_on: Option<bool>,
) -> Result<(), PathError> {
    let bad_leg = |leg: &Leg| {
        let values = [leg.x, leg.y, leg.z];
        values.iter().all(Option::is_none)
            || values.iter().flatten().any(|m| !m.0.is_finite())
            || !(leg.feed.0.is_finite() && leg.feed.0 > 0.0)
    };
    if legs.is_empty() || legs.len() > MAX_LEGS || legs.iter().any(bad_leg) {
        return Err(PathError::Malformed);
    }
    if homing_on == Some(true) && !homed {
        return Err(PathError::HomeRequired);
    }
    let Some(within) = within.filter(|_| homed) else {
        return Ok(());
    };
    let mut at = from;
    for leg in legs {
        at = leg.target(at);
        let outside = |value: f64, low: f64, high: f64| {
            value < low - EDGE_TOLERANCE_MM || value > high + EDGE_TOLERANCE_MM
        };
        let z_out = within
            .z
            .is_some_and(|[low, high]| outside(at[2], low, high));
        if outside(at[0], within.min[0], within.max[0])
            || outside(at[1], within.min[1], within.max[1])
            || z_out
        {
            return Err(PathError::OutsideTravel);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leg(x: Option<f64>, y: Option<f64>, z: Option<f64>) -> Leg {
        Leg {
            x: x.map(Millimetres),
            y: y.map(Millimetres),
            z: z.map(Millimetres),
            feed: Feed(3000.0),
        }
    }

    #[test]
    fn s4c_c10_a_target_outside_the_travel_is_refused_when_homed_and_never_clamped() {
        let within = TravelBox::new([400.0, 300.0], [false, false]).with_z(40.0);
        let ok = [leg(Some(-10.0), Some(-10.0), None)];
        assert_eq!(
            check_path(&ok, [0.0; 3], Some(&within), true, Some(true)),
            Ok(())
        );
        let out = [leg(Some(-10.0), None, None), leg(Some(5.0), None, None)];
        assert_eq!(
            check_path(&out, [0.0; 3], Some(&within), true, Some(true)),
            Err(PathError::OutsideTravel)
        );
        let deep = [leg(None, None, Some(-41.0))];
        assert_eq!(
            check_path(&deep, [0.0; 3], Some(&within), true, None),
            Err(PathError::OutsideTravel)
        );
    }

    #[test]
    fn s4c_c12_unhomed_with_homing_on_is_refused_and_with_homing_off_it_runs_unchecked() {
        let within = TravelBox::new([400.0, 300.0], [false, false]);
        let far = [leg(Some(500.0), None, None)];
        assert_eq!(
            check_path(&far, [0.0; 3], Some(&within), false, Some(true)),
            Err(PathError::HomeRequired)
        );
        assert_eq!(
            check_path(&far, [0.0; 3], Some(&within), false, Some(false)),
            Ok(())
        );
        assert_eq!(check_path(&far, [0.0; 3], None, false, None), Ok(()));
    }

    #[test]
    fn a_path_without_legs_or_axes_or_with_a_bad_feed_is_malformed() {
        assert_eq!(
            check_path(&[], [0.0; 3], None, true, None),
            Err(PathError::Malformed)
        );
        let empty = [leg(None, None, None)];
        assert_eq!(
            check_path(&empty, [0.0; 3], None, true, None),
            Err(PathError::Malformed)
        );
        let mut slow = leg(Some(1.0), None, None);
        slow.feed = Feed(0.0);
        assert_eq!(
            check_path(&[slow], [0.0; 3], None, true, None),
            Err(PathError::Malformed)
        );
        let many = vec![leg(Some(1.0), None, None); MAX_LEGS + 1];
        assert_eq!(
            check_path(&many, [0.0; 3], None, true, None),
            Err(PathError::Malformed)
        );
    }
}
