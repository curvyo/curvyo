//! How a tool goes down into the material: plunge, ramp legs and helix half turns
//! (`specs/bn46-cnc-flat-and-round-operations` criteria 4, 10, 20, 37, `adrs.md` FR6).

use crate::work::WorkPoint;

/// How the tool enters the material (criterion 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Entry {
    /// Straight down.
    Plunge,
    /// Down along a straight line, back and forth on it.
    #[default]
    Ramp,
    /// Down along a circle of turns.
    Helix,
}

impl Entry {
    /// Every entry.
    pub const ALL: [Self; 3] = [Self::Plunge, Self::Ramp, Self::Helix];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Plunge => "plunge",
            Self::Ramp => "ramp",
            Self::Helix => "helix",
        }
    }

    /// The word ("Ramp").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Plunge => "Plunge",
            Self::Ramp => "Ramp",
            Self::Helix => "Helix",
        }
    }

    /// The entry a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.key() == key)
    }
}

/// The slope of a ramp or helix against the horizontal in degrees, 1 to 20 (criterion 4).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct RampAngle(f64);

impl RampAngle {
    /// The smallest angle.
    pub const MIN: f64 = 1.0;
    /// The largest angle.
    pub const MAX: f64 = 20.0;
    /// A new operation's angle (Proposal).
    pub const DEFAULT: f64 = 3.0;

    /// `deg` when it lies within the range.
    #[must_use]
    pub fn new(deg: f64) -> Option<Self> {
        (deg.is_finite() && (Self::MIN - 1e-9..=Self::MAX + 1e-9).contains(&deg))
            .then_some(Self(deg))
    }

    /// The value in degrees.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// The tangent of the angle.
    #[must_use]
    pub fn tan(self) -> f64 {
        libm::tan(self.0 * (core::f64::consts::PI / 180.0))
    }
}

impl Default for RampAngle {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}

/// The points after `a` of a ramp from `a` at `from_z` along the line to `b`, back and forth
/// until `to_z`: each leg descends at `angle`, the last ends exactly at `to_z`, so a line too
/// short for the descent takes more legs.
#[must_use]
pub fn ramp_legs(
    a: WorkPoint,
    b: WorkPoint,
    from_z: f64,
    to_z: f64,
    angle: RampAngle,
) -> Vec<WorkPoint> {
    let length = libm::hypot(b.x() - a.x(), b.y() - a.y());
    let drop = from_z - to_z;
    if length < 1e-9 || drop <= 0.0 {
        return vec![a.at_z(to_z)];
    }
    let total = drop / angle.tan();
    let mut out = Vec::new();
    let (mut done, mut forward) = (0.0, true);
    while done < total - 1e-9 {
        let leg = length.min(total - done);
        done += leg;
        let t = leg / length;
        let (from, to) = if forward { (a, b) } else { (b, a) };
        let z = if done >= total - 1e-9 {
            to_z
        } else {
            from_z - drop * done / total
        };
        out.push(WorkPoint::mm(
            from.x() + (to.x() - from.x()) * t,
            from.y() + (to.y() - from.y()) * t,
            z,
        ));
        forward = !forward;
    }
    out
}

/// One half turn of a helix: where it ends and its sense.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HalfTurn {
    /// The end, at the Z the half turn reaches.
    pub to: WorkPoint,
    /// Clockwise in work coordinates (`G2`).
    pub clockwise: bool,
}

/// The turns a helix of ring radius `rho` mm needs to drop `drop` mm at `angle`: the smallest
/// whole number that keeps the slope at or below it.
#[must_use]
pub fn helix_turns(rho: f64, drop: f64, angle: RampAngle) -> u32 {
    let per_turn = std::f64::consts::TAU * rho * angle.tan();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a bounded drop over a positive drop per turn
    let turns = ((drop / per_turn.max(1e-9)) - 1e-9).ceil().max(1.0) as u32;
    turns
}

/// The half turns of the helix around `centre` from `start` (on the circle) at `from_z` down to
/// `to_z`, each turn dropping the same, the last ending on `start` exactly at `to_z`. Each half
/// turn ends where the start mirrored through the centre does, so the written radii are equal.
#[must_use]
pub fn helix(
    centre: WorkPoint,
    start: WorkPoint,
    from_z: f64,
    to_z: f64,
    angle: RampAngle,
    clockwise: bool,
) -> Vec<HalfTurn> {
    let rho = libm::hypot(start.x() - centre.x(), start.y() - centre.y());
    let halves = 2 * helix_turns(rho, from_z - to_z, angle);
    let mirror = WorkPoint::mm(
        2.0 * centre.x() - start.x(),
        2.0 * centre.y() - start.y(),
        0.0,
    );
    (1..=halves)
        .map(|k| {
            let end = if k % 2 == 0 { start } else { mirror };
            let z = if k == halves {
                to_z
            } else {
                from_z - (from_z - to_z) * f64::from(k) / f64::from(halves)
            };
            HalfTurn {
                to: end.at_z(z),
                clockwise,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a3() -> RampAngle {
        RampAngle::new(3.0).unwrap()
    }

    #[test]
    fn c10_a_ramp_of_1_mm_at_3_degrees_is_19_081_mm_long_and_two_legs_on_a_10_mm_line() {
        let a = WorkPoint::mm(0.0, 0.0, 0.0);
        let long = ramp_legs(a, WorkPoint::mm(50.0, 0.0, 0.0), 0.0, -1.0, a3());
        assert_eq!(long.len(), 1);
        assert!((long[0].x() - 19.081).abs() < 0.05 && long[0].z() == -1.0);
        let short = ramp_legs(a, WorkPoint::mm(10.0, 0.0, 0.0), 0.0, -1.0, a3());
        assert_eq!(short.len(), 2);
        assert!((short[0].x() - 10.0).abs() < 1e-9);
        assert!(
            (short[1].x() - (10.0 - 9.081)).abs() < 0.05,
            "{}",
            short[1].x()
        );
    }

    #[test]
    fn c20_a_helix_of_ring_radius_7_drops_3_mm_in_two_turns() {
        let c = WorkPoint::mm(0.0, 0.0, 0.0);
        let s = WorkPoint::mm(7.0, 0.0, 0.0);
        assert_eq!(helix_turns(7.0, 3.0, a3()), 2);
        let h = helix(c, s, 0.0, -3.0, a3(), false);
        assert_eq!(h.len(), 4);
        assert!((h[1].to.z() + 1.5).abs() < 1e-9 && h[3].to.z() == -3.0);
        assert_eq!(h[1].to.x(), 7.0);
        assert_eq!(h[0].to.x(), -7.0);
    }
}
