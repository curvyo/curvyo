//! The legs of Go to and Lower Z, computed from the read offsets (`specs/3q0n` S4c-C7 to C9,
//! ADR sznq decision 5). The two-step Z rule lives here, in the client, not in the connector:
//! no function of this file returns a leg that lowers Z but [`lower_leg`].

use super::{PointKey, PointsTable};
use crate::jog::Feed;
use crate::millimetres::Millimetres;
use crate::move_path::Leg;

/// The feed a leg takes when no axis' maximum rate is known: the pad's fastest step.
pub const FALLBACK_FEED: Feed = Feed(3_000.0);
/// How near the head has to be to a point's X and Y for Lower Z.
const THERE_MM: f64 = 0.01;
/// A Z at or above the raise height within this needs no raise.
const RAISED_MM: f64 = 0.001;

/// Where Go to goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GoTarget {
    /// A controller row: a stored position, a work zero (its machine position) or `G92`.
    Row(PointKey),
    /// An own point, in machine millimetres, Z when it has one.
    Own {
        /// Machine X.
        x: Millimetres,
        /// Machine Y.
        y: Millimetres,
        /// Machine Z, when the point has one.
        z: Option<Millimetres>,
    },
}

/// The machine the legs are for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Head {
    /// A laser: X and Y only, Z (even a motorised one) untouched.
    Laser,
    /// A mill: Z up to the Change height first, then X and Y, and stop.
    Mill {
        /// The profile's Change height, a work Z.
        raise_to: Millimetres,
        /// The top of the Z travel in machine coordinates (usually 0), when it is known.
        top: Option<Millimetres>,
    },
}

/// Why there is no leg.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GoError {
    /// The controller did not answer the row, or the offsets needed.
    #[error("Not read.")]
    NotRead,
    /// Lower Z for a point without a Z.
    #[error("This point has no Z.")]
    NoZ,
    /// Lower Z when the head is not at the point's X and Y.
    #[error("The head is not at the point.")]
    NotThere,
    /// Lower Z on a laser: Go to never touches Z there.
    #[error("A laser has no second step: Go to never moves Z.")]
    LaserNoZ,
}

fn feed_for(moving: [bool; 3], rates: [Option<Feed>; 3]) -> Feed {
    rates
        .iter()
        .zip(moving)
        .filter(|(_, moves)| *moves)
        .filter_map(|(rate, _)| rate.map(|f| f.0).filter(|f| *f > 0.0))
        .reduce(f64::min)
        .map_or(FALLBACK_FEED, Feed)
}

/// The work offset in force: the active system plus `G92`.
fn offset(points: &PointsTable) -> Result<[f64; 3], GoError> {
    let active = points.active.ok_or(GoError::NotRead)?;
    let base = points.row(active).ok_or(GoError::NotRead)?;
    let extra = points.row(PointKey::G92).unwrap_or([0.0; 3]);
    Ok([0, 1, 2].map(|i| base[i] + extra[i]))
}

/// The machine position of `target`: X, Y and Z when it has one.
fn position(target: GoTarget, points: &PointsTable) -> Result<([f64; 2], Option<f64>), GoError> {
    match target {
        GoTarget::Own { x, y, z } => Ok(([x.0, y.0], z.map(|z| z.0))),
        GoTarget::Row(PointKey::G92) => {
            let both = offset(points)?;
            points.row(PointKey::G92).ok_or(GoError::NotRead)?;
            Ok(([both[0], both[1]], Some(both[2])))
        }
        GoTarget::Row(key) => {
            let [x, y, z] = points.offsets.get(&key).ok_or(GoError::NotRead)?;
            let x = x.ok_or(GoError::NotRead)?.0;
            let y = y.ok_or(GoError::NotRead)?.0;
            Ok(([x, y], z.map(|z| z.0)))
        }
    }
}

/// The legs of Go to from the head at machine position `at`. A mill: raise Z to the Change height
/// (left out when the head is already higher), then X and Y; Z is never lowered. A laser: X and Y.
///
/// # Errors
/// [`GoError::NotRead`] for a row or offset the controller did not answer.
pub fn go_legs(
    target: GoTarget,
    points: &PointsTable,
    at: [f64; 3],
    head: Head,
    rates: [Option<Feed>; 3],
) -> Result<Vec<Leg>, GoError> {
    let ([x, y], _) = position(target, points)?;
    let across = Leg {
        x: Some(Millimetres(x)),
        y: Some(Millimetres(y)),
        z: None,
        feed: feed_for([true, true, false], rates),
    };
    let Head::Mill { raise_to, top } = head else {
        return Ok(vec![across]);
    };
    let mut raised = raise_to.0 + offset(points)?[2];
    if let Some(top) = top {
        raised = raised.min(top.0);
    }
    let mut legs = Vec::with_capacity(2);
    if at[2] < raised - RAISED_MM {
        legs.push(Leg {
            x: None,
            y: None,
            z: Some(Millimetres(raised)),
            feed: feed_for([false, false, true], rates),
        });
    }
    legs.push(across);
    Ok(legs)
}

/// The one leg that lowers Z to the target's Z, when the head stands at its X and Y.
///
/// # Errors
/// [`GoError::NoZ`] for a target without a Z, [`GoError::NotThere`] when the head is not at its
/// X and Y, [`GoError::NotRead`] as for [`go_legs`].
pub fn lower_leg(
    target: GoTarget,
    points: &PointsTable,
    at: [f64; 3],
    rates: [Option<Feed>; 3],
) -> Result<Leg, GoError> {
    let ([x, y], z) = position(target, points)?;
    let z = z.ok_or(GoError::NoZ)?;
    if (at[0] - x).abs() > THERE_MM || (at[1] - y).abs() > THERE_MM {
        return Err(GoError::NotThere);
    }
    Ok(Leg {
        x: None,
        y: None,
        z: Some(Millimetres(z)),
        feed: feed_for([false, false, true], rates),
    })
}

/// The legs of the second step for `head`: a laser has none, a mill gets [`lower_leg`]. This is
/// the entry point of every caller, so the laser rule cannot differ between app and `curvyoctl`.
///
/// # Errors
/// [`GoError::LaserNoZ`] on a laser, else as [`lower_leg`].
pub fn lower_legs(
    target: GoTarget,
    points: &PointsTable,
    at: [f64; 3],
    head: Head,
    rates: [Option<Feed>; 3],
) -> Result<Vec<Leg>, GoError> {
    match head {
        Head::Laser => Err(GoError::LaserNoZ),
        Head::Mill { .. } => lower_leg(target, points, at, rates).map(|leg| vec![leg]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> PointsTable {
        let mut t = PointsTable::default();
        let row = |x, y, z| [x, y, z].map(|v: f64| Some(Millimetres(v)));
        t.offsets.insert(PointKey::G54, row(-100.0, -50.0, -20.0));
        t.offsets.insert(PointKey::G55, row(-200.0, -80.0, -30.0));
        t.offsets.insert(PointKey::G28, row(-5.0, -6.0, -2.0));
        t.offsets.insert(PointKey::G92, row(0.0, 0.0, 0.0));
        t.active = Some(PointKey::G54);
        t
    }

    fn mill() -> Head {
        Head::Mill {
            raise_to: Millimetres(10.0),
            top: Some(Millimetres(0.0)),
        }
    }

    fn xyz(leg: &Leg) -> [Option<f64>; 3] {
        [leg.x, leg.y, leg.z].map(|m| m.map(|m| m.0))
    }

    const RATES: [Option<Feed>; 3] = [Some(Feed(5000.0)), Some(Feed(4000.0)), Some(Feed(800.0))];

    #[test]
    fn s4c_c07_a_mill_raises_to_the_change_height_then_moves_xy_and_never_lowers() {
        let legs = go_legs(
            GoTarget::Row(PointKey::G55),
            &table(),
            [-50.0, -50.0, -60.0],
            mill(),
            RATES,
        )
        .unwrap();
        assert_eq!(legs.len(), 2);
        // Change height 10 above the active work zero's Z of -20: machine -10.
        assert_eq!(xyz(&legs[0]), [None, None, Some(-10.0)]);
        assert_eq!(xyz(&legs[1]), [Some(-200.0), Some(-80.0), None]);
        assert!((legs[0].feed.0 - 800.0).abs() < 1e-9);
        assert!((legs[1].feed.0 - 4000.0).abs() < 1e-9);
        // Already higher: no raise, still no Z word.
        let high = go_legs(
            GoTarget::Row(PointKey::G28),
            &table(),
            [0.0, 0.0, -2.0],
            mill(),
            RATES,
        )
        .unwrap();
        assert_eq!(high.len(), 1);
        assert!(high.iter().all(|l| l.z.is_none()));
        // The raise is capped at the top of the Z travel.
        let tall = Head::Mill {
            raise_to: Millimetres(100.0),
            top: Some(Millimetres(0.0)),
        };
        let capped = go_legs(
            GoTarget::Row(PointKey::G28),
            &table(),
            [0.0, 0.0, -40.0],
            tall,
            RATES,
        )
        .unwrap();
        assert_eq!(xyz(&capped[0]), [None, None, Some(0.0)]);
    }

    #[test]
    fn s4c_c09_a_laser_moves_xy_only_and_leaves_z_alone() {
        let legs = go_legs(
            GoTarget::Row(PointKey::G54),
            &table(),
            [0.0, 0.0, -9.0],
            Head::Laser,
            RATES,
        )
        .unwrap();
        assert_eq!(legs.len(), 1);
        assert_eq!(xyz(&legs[0]), [Some(-100.0), Some(-50.0), None]);
    }

    #[test]
    fn s4c_c10_a_zero_row_goes_to_machine_zero_and_an_unread_row_is_not_guessed() {
        let mut t = table();
        t.offsets.insert(PointKey::G56, [Some(Millimetres(0.0)); 3]);
        let legs = go_legs(
            GoTarget::Row(PointKey::G56),
            &t,
            [-5.0, -5.0, 0.0],
            Head::Laser,
            RATES,
        )
        .unwrap();
        assert_eq!(xyz(&legs[0]), [Some(0.0), Some(0.0), None]);
        assert_eq!(
            go_legs(
                GoTarget::Row(PointKey::G59),
                &t,
                [0.0; 3],
                Head::Laser,
                RATES
            ),
            Err(GoError::NotRead)
        );
        assert_eq!(
            go_legs(
                GoTarget::Row(PointKey::G54),
                &PointsTable::default(),
                [0.0; 3],
                mill(),
                RATES
            ),
            Err(GoError::NotRead)
        );
    }

    #[test]
    fn s4c_c08_lower_z_is_one_z_leg_only_for_a_point_with_a_z_and_only_at_its_xy() {
        let own = GoTarget::Own {
            x: Millimetres(-30.0),
            y: Millimetres(-40.0),
            z: Some(Millimetres(-25.0)),
        };
        let leg = lower_leg(own, &table(), [-30.0, -40.0, -10.0], RATES).unwrap();
        assert_eq!(xyz(&leg), [None, None, Some(-25.0)]);
        assert_eq!(
            lower_leg(own, &table(), [-30.5, -40.0, -10.0], RATES),
            Err(GoError::NotThere)
        );
        let flat = GoTarget::Own {
            x: Millimetres(-30.0),
            y: Millimetres(-40.0),
            z: None,
        };
        assert_eq!(
            lower_leg(flat, &table(), [-30.0, -40.0, -10.0], RATES),
            Err(GoError::NoZ)
        );
        // Without rates the pad's fastest feed is used.
        let slow = lower_leg(own, &table(), [-30.0, -40.0, -10.0], [None; 3]).unwrap();
        assert_eq!(slow.feed, FALLBACK_FEED);
    }

    #[test]
    fn s4c_c09_a_laser_has_no_lower_step() {
        let own = GoTarget::Own {
            x: Millimetres(-30.0),
            y: Millimetres(-40.0),
            z: Some(Millimetres(-25.0)),
        };
        assert_eq!(
            lower_legs(own, &table(), [-30.0, -40.0, -10.0], Head::Laser, RATES),
            Err(GoError::LaserNoZ)
        );
        assert_eq!(
            lower_legs(own, &table(), [-30.0, -40.0, -10.0], mill(), RATES)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn the_temporary_offset_row_goes_to_the_active_offset_plus_g92() {
        let mut t = table();
        t.offsets
            .insert(PointKey::G92, [1.0, 2.0, 3.0].map(|v| Some(Millimetres(v))));
        let legs = go_legs(
            GoTarget::Row(PointKey::G92),
            &t,
            [0.0; 3],
            Head::Laser,
            RATES,
        )
        .unwrap();
        assert_eq!(xyz(&legs[0]), [Some(-99.0), Some(-48.0), None]);
    }
}
