//! The reviewed class table of the setup assistant: start, typical and cap per setting and class.
//!
//! The numbers are the product owner's cautious **(Proposal)** of `specs/3q0n-machine-setup-and-jog`
//! (S1b-C9) and are reviewed with the customer (S5); a change is a reviewed pull request with its
//! `why`. The table is code, never fetched; `start <= 0.5 * typical <= typical <= cap` is tested.

use crate::setup_units::{AccelMmS2, DeviationMm, LengthMm, RateMmMin, Triple};

/// A class of axis of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    /// Laser, a moving bed carries the axis: the lowest laser class.
    LaserMovingBed,
    /// Laser with a lead or ball screw.
    LaserLeadScrew,
    /// Laser, belt (or rack) gantry.
    LaserBelt,
    /// Mill X and Y, light frame or a belt.
    MillXyLight,
    /// Mill X and Y, medium frame with a lead screw.
    MillXyMedium,
    /// Mill X and Y, rigid frame with a ball screw or a rack.
    MillXyRigid,
    /// Mill Z, light or medium.
    MillZLight,
    /// Mill Z, rigid with a ball screw.
    MillZRigid,
}

/// One row: the rate and the acceleration of an axis of `class`, and why.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassRow {
    /// The class.
    pub class: Class,
    /// Max rate, `$110` to `$112`.
    pub rate: Triple<RateMmMin>,
    /// Acceleration, `$120` to `$122`.
    pub accel: Triple<AccelMmS2>,
    /// Why the numbers are what they are.
    pub why: &'static str,
}

const fn rate(start: f64, typical: f64, cap: f64) -> Triple<RateMmMin> {
    Triple {
        start: RateMmMin(start),
        typical: RateMmMin(typical),
        cap: RateMmMin(cap),
    }
}

const fn accel(start: f64, typical: f64, cap: f64) -> Triple<AccelMmS2> {
    Triple {
        start: AccelMmS2(start),
        typical: AccelMmS2(typical),
        cap: AccelMmS2(cap),
    }
}

/// Every class, lowest of its kind first within a family.
pub const CLASSES: [ClassRow; 8] = [
    ClassRow {
        class: Class::LaserMovingBed,
        rate: rate(2000.0, 4000.0, 8000.0),
        accel: accel(100.0, 250.0, 500.0),
        why: "A moving bed carries the workpiece: more mass, so lower speed and acceleration than a gantry.",
    },
    ClassRow {
        class: Class::LaserLeadScrew,
        rate: rate(2000.0, 4000.0, 8000.0),
        accel: accel(150.0, 300.0, 600.0),
        why: "A screw drive is slower and heavier than a belt; the rate follows the bed's.",
    },
    ClassRow {
        class: Class::LaserBelt,
        rate: rate(3000.0, 6000.0, 12000.0),
        accel: accel(250.0, 500.0, 1000.0),
        why: "A light belt-driven gantry moves little mass: the usual diode and CO2 desktop laser.",
    },
    ClassRow {
        class: Class::MillXyLight,
        rate: rate(500.0, 1000.0, 2000.0),
        accel: accel(20.0, 40.0, 80.0),
        why: "A light desktop mill (a 3018) or any belt drive flexes under cutting forces: slow and gentle.",
    },
    ClassRow {
        class: Class::MillXyMedium,
        rate: rate(750.0, 1500.0, 3000.0),
        accel: accel(30.0, 60.0, 120.0),
        why: "A medium frame with lead screws is stiffer than a desktop mill, not yet a machine tool.",
    },
    ClassRow {
        class: Class::MillXyRigid,
        rate: rate(1500.0, 3000.0, 6000.0),
        accel: accel(50.0, 100.0, 200.0),
        why: "A rigid frame with ball screws or a rack holds position under load.",
    },
    ClassRow {
        class: Class::MillZLight,
        rate: rate(250.0, 500.0, 1000.0),
        accel: accel(10.0, 20.0, 40.0),
        why: "Z carries the spindle's weight and plunges into the material: slower than X and Y.",
    },
    ClassRow {
        class: Class::MillZRigid,
        rate: rate(500.0, 1000.0, 2000.0),
        accel: accel(20.0, 40.0, 80.0),
        why: "A rigid Z with a ball screw carries the spindle with little backlash.",
    },
];

/// The row of `class`.
#[must_use]
pub fn row(class: Class) -> &'static ClassRow {
    // invariant: every class has exactly one row (tested)
    CLASSES
        .iter()
        .find(|r| r.class == class)
        .unwrap_or(&CLASSES[0])
}

/// Junction deviation, `$11`, for every class (where the controller has it).
pub const JUNCTION: Triple<DeviationMm> = Triple {
    start: DeviationMm(0.005),
    typical: DeviationMm(0.01),
    cap: DeviationMm(0.02),
};
/// Why the junction deviation is what it is.
pub const JUNCTION_WHY: &str = "GRBL's default is 0.010; a smaller deviation slows corners and is gentler on a machine nobody has tested.";

/// The homing feeds, proposed only on an answer "yes" to limit switches (S4: never `$21`, `$22`).
/// Not in the customer's reviewed table: a **(Proposal)** around GRBL's defaults (500, 25, 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Homing {
    /// Seek, `$25`; at most the lowest start rate of any class.
    pub seek: Triple<RateMmMin>,
    /// Locate feed, `$24`.
    pub feed: Triple<RateMmMin>,
    /// Pull-off, `$27`.
    pub pull_off: Triple<LengthMm>,
    /// Why.
    pub why: &'static str,
}

/// The homing feeds of every machine.
pub const HOMING: Homing = Homing {
    seek: rate(250.0, 500.0, 1000.0),
    feed: rate(10.0, 25.0, 100.0),
    pull_off: Triple {
        start: LengthMm(1.0),
        typical: LengthMm(2.0),
        cap: LengthMm(5.0),
    },
    why: "GRBL's defaults are seek 500, feed 25, pull-off 1; the start seeks slower and never faster than the slowest axis.",
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup_units::Number;

    fn ordered<T: Number>(t: Triple<T>) -> bool {
        let (s, ty, c) = (t.start.number(), t.typical.number(), t.cap.number());
        s > 0.0 && s <= 0.5 * ty && ty <= c
    }

    #[test]
    fn s1b_c09_every_row_has_start_at_most_half_typical_at_most_cap_and_a_reason() {
        for r in &CLASSES {
            assert!(ordered(r.rate), "{:?} rate", r.class);
            assert!(ordered(r.accel), "{:?} accel", r.class);
            assert!(!r.why.trim().is_empty(), "{:?}", r.class);
        }
        assert!(ordered(JUNCTION));
        assert!(ordered(HOMING.seek) && ordered(HOMING.feed) && ordered(HOMING.pull_off));
        for why in [JUNCTION_WHY, HOMING.why] {
            assert_ne!(why.trim(), "");
        }
    }

    #[test]
    fn s1b_c09_every_class_has_exactly_one_row_and_lower_classes_never_exceed_higher_ones() {
        for r in &CLASSES {
            assert_eq!(CLASSES.iter().filter(|o| o.class == r.class).count(), 1);
            assert_eq!(row(r.class).class, r.class);
        }
        let classes: Vec<_> = CLASSES.iter().map(|r| r.class).collect();
        let mut sorted = classes.clone();
        sorted.sort();
        assert_eq!(classes, sorted, "the table is in class order");
        for pair in CLASSES.windows(2) {
            let same_family = matches!(
                (pair[0].class, pair[1].class),
                (
                    Class::LaserMovingBed | Class::LaserLeadScrew,
                    Class::LaserLeadScrew | Class::LaserBelt
                ) | (
                    Class::MillXyLight | Class::MillXyMedium,
                    Class::MillXyMedium | Class::MillXyRigid
                ) | (Class::MillZLight, Class::MillZRigid)
            );
            if same_family {
                assert!(pair[0].rate.cap <= pair[1].rate.cap, "{:?}", pair[0].class);
                assert!(
                    pair[0].accel.cap <= pair[1].accel.cap,
                    "{:?}",
                    pair[0].class
                );
            }
        }
    }

    #[test]
    fn s1b_c09_the_seek_never_exceeds_the_lowest_start_rate() {
        let lowest = CLASSES
            .iter()
            .map(|r| r.rate.start.get())
            .fold(f64::MAX, f64::min);
        assert!(HOMING.seek.start.get() <= lowest);
    }
}
