//! The setup assistant's pure rule: the answers and the values read become proposed start values.
//!
//! S1 to S5 of `specs/3q0n-machine-setup-and-jog` (ADR s0nm). No proposal exceeds its cap; there
//! is no [`Target`] for steps per mm, travel, direction, homing on, laser mode or power (S4, by
//! type); the same answers always give the same rows.

use std::collections::BTreeMap;

use crate::machine_shape::{Answer, Axis, Drive, Kinematics, MachineShape, Rigidity};
use crate::setup_classes::{Class, HOMING, JUNCTION, row};
use crate::setup_units::{AccelMmS2, Number, RateMmMin, TOLERANCE, Triple};

/// What kind of profile the answers are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A laser: X and Y.
    Laser,
    /// A mill: X, Y and Z.
    Mill,
}

/// One of the three homing feeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HomingFeed {
    /// The fast search, `$25`.
    Seek,
    /// The slow locate, `$24`.
    Feed,
    /// The pull-off, `$27`.
    PullOff,
}

/// What a proposal sets; nothing else is ever proposed (S4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    /// Max rate of an axis, `$110` to `$112`.
    MaxRate(Axis),
    /// Acceleration of an axis, `$120` to `$122`.
    Acceleration(Axis),
    /// Junction deviation, `$11`.
    JunctionDeviation,
    /// A homing feed; only after "yes" to limit switches.
    HomingFeeds(HomingFeed),
}

/// How a proposal relates to the value the maker has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// An ordinary changed row (lower than the value, or nothing was read).
    Plain,
    /// Higher than the value the controller has (S3): shown marked, never applied by itself.
    Raise,
    /// The value is above the cap (S2): left as it is, shown as "your value".
    YourValue,
}

/// One proposed row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Proposal {
    /// What it sets.
    pub target: Target,
    /// The start value, or the maker's own value for [`Mark::YourValue`].
    pub value: f64,
    /// What a well built machine of the class does.
    pub typical: f64,
    /// The highest value the assistant ever steps to.
    pub cap: f64,
    /// How it relates to the current value.
    pub mark: Mark,
}

/// The values the maker has now (the controller's, or typed over them), by target.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurrentValues(BTreeMap<Target, f64>);

impl CurrentValues {
    /// Records that `target` is `value` now.
    pub fn insert(&mut self, target: Target, value: f64) {
        self.0.insert(target, value);
    }

    /// The value of `target`, `None` when the controller has none.
    #[must_use]
    pub fn get(&self, target: Target) -> Option<f64> {
        self.0.get(&target).copied()
    }
}

/// What [`propose`] returns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proposed {
    /// The rows that differ from the current values, in target order.
    pub proposals: Vec<Proposal>,
    /// Sentences to show above the rows.
    pub notes: Vec<&'static str>,
    /// "Safe values for a light belt-driven gantry".
    pub class_line: String,
}

/// The note when `CoreXY` is chosen (S1b-C8): plain GRBL has no `CoreXY` mode, `grblHAL` has one as a
/// build option, and the pane cannot tell which firmware it talks to.
pub const COREXY_NOTE: &str = "CoreXY needs CoreXY firmware on the controller; plain GRBL has none. Set that up there, the choice stays yours.";

fn known<T: Copy>(a: Option<Answer<T>>) -> Option<T> {
    match a {
        Some(Answer::Known(v)) => Some(v),
        _ => None,
    }
}

fn drive_of(shape: MachineShape, axis: Axis) -> Option<Drive> {
    known(match axis {
        Axis::X => shape.drive_x,
        Axis::Y => shape.drive_y,
        Axis::Z => shape.drive_z,
    })
}

fn laser_class(shape: MachineShape, axis: Axis) -> Class {
    let drive = match drive_of(shape, axis) {
        Some(Drive::Belt | Drive::Rack) => Class::LaserBelt,
        Some(Drive::LeadScrew | Drive::BallScrew) => Class::LaserLeadScrew,
        None => Class::LaserMovingBed,
    };
    let carried = match known(shape.kinematics) {
        Some(Kinematics::Gantry | Kinematics::CoreXy) => Class::LaserBelt,
        Some(Kinematics::MovingBed(bed)) if bed != axis => Class::LaserBelt,
        _ => Class::LaserMovingBed,
    };
    drive.min(carried)
}

fn mill_class(shape: MachineShape, axis: Axis) -> Class {
    let rigid = known(shape.rigidity);
    if axis == Axis::Z {
        let ball = drive_of(shape, axis) == Some(Drive::BallScrew);
        return if ball && rigid == Some(Rigidity::Rigid) {
            Class::MillZRigid
        } else {
            Class::MillZLight
        };
    }
    let by_drive = match drive_of(shape, axis) {
        Some(Drive::LeadScrew) => Class::MillXyMedium,
        Some(Drive::BallScrew | Drive::Rack) => Class::MillXyRigid,
        Some(Drive::Belt) | None => Class::MillXyLight,
    };
    let by_frame = match rigid {
        Some(Rigidity::Medium) => Class::MillXyMedium,
        Some(Rigidity::Rigid) => Class::MillXyRigid,
        _ => Class::MillXyLight,
    };
    by_drive.min(by_frame)
}

fn lower<T: Number>(a: Triple<T>, b: Triple<T>) -> Triple<T> {
    if b.start.number() < a.start.number() {
        b
    } else {
        a
    }
}

/// The rate and the acceleration of `axis`: its class, a moving bed's gentler acceleration on a
/// mill, and `CoreXY`'s lower of X and Y.
pub(crate) fn axis_numbers(
    kind: Kind,
    shape: MachineShape,
    axis: Axis,
) -> (Triple<RateMmMin>, Triple<AccelMmS2>) {
    let one = |a: Axis| {
        let class = match kind {
            Kind::Laser => laser_class(shape, a),
            Kind::Mill => mill_class(shape, a),
        };
        let r = row(class);
        let bed = known(shape.kinematics) == Some(Kinematics::MovingBed(a));
        let accel = if kind == Kind::Mill && bed {
            lower(r.accel, row(Class::MillXyLight).accel)
        } else {
            r.accel
        };
        (r.rate, accel)
    };
    if known(shape.kinematics) == Some(Kinematics::CoreXy) && axis != Axis::Z {
        let (x, y) = (one(Axis::X), one(Axis::Y));
        return (lower(x.0, y.0), lower(x.1, y.1));
    }
    one(axis)
}

fn proposal(
    target: Target,
    start: f64,
    typical: f64,
    cap: f64,
    current: &CurrentValues,
) -> Option<Proposal> {
    let mut p = Proposal {
        target,
        value: start,
        typical,
        cap,
        mark: Mark::Plain,
    };
    if let Some(now) = current.get(target) {
        if now > cap + TOLERANCE {
            p.value = now;
            p.mark = Mark::YourValue;
        } else if (now - start).abs() <= TOLERANCE {
            return None;
        } else if start > now {
            p.mark = Mark::Raise;
        }
    }
    Some(p)
}

fn triple_proposal<T: Number>(
    target: Target,
    t: Triple<T>,
    current: &CurrentValues,
) -> Option<Proposal> {
    proposal(
        target,
        t.start.number(),
        t.typical.number(),
        t.cap.number(),
        current,
    )
}

fn class_line(kind: Kind, shape: MachineShape) -> String {
    let frame = match known(shape.rigidity) {
        Some(Rigidity::Light) if kind == Kind::Mill => "light ",
        Some(Rigidity::Medium) if kind == Kind::Mill => "medium ",
        Some(Rigidity::Rigid) if kind == Kind::Mill => "rigid ",
        _ => "",
    };
    let drive = match drive_of(shape, Axis::X) {
        Some(Drive::Belt) => "belt-driven ",
        Some(Drive::LeadScrew) => "lead-screw-driven ",
        Some(Drive::BallScrew) => "ball-screw-driven ",
        Some(Drive::Rack) => "rack-driven ",
        None => "",
    };
    let moving = match known(shape.kinematics) {
        Some(Kinematics::Gantry) => "gantry",
        Some(Kinematics::CoreXy) => "CoreXY machine",
        Some(Kinematics::MovingBed(_)) => "machine with a moving bed",
        None => "machine",
    };
    if frame.is_empty() && drive.is_empty() && known(shape.kinematics).is_none() {
        return "Safe values for the most cautious class".to_owned();
    }
    format!("Safe values for a {frame}{drive}{moving}")
}

/// The rows the answers propose for a profile of `kind` that has `current`. With no question answered nothing is proposed
/// (S1b-C3); a question not answered counts as "I do not know" (the lowest class, S3).
#[must_use]
pub fn propose(kind: Kind, shape: MachineShape, current: &CurrentValues) -> Proposed {
    if shape.is_empty() {
        return Proposed::default();
    }
    let mut out = Proposed {
        class_line: class_line(kind, shape),
        ..Proposed::default()
    };
    if known(shape.kinematics) == Some(Kinematics::CoreXy) {
        out.notes.push(COREXY_NOTE);
    }
    let axes: &[Axis] = match kind {
        Kind::Laser => &[Axis::X, Axis::Y],
        Kind::Mill => &[Axis::X, Axis::Y, Axis::Z],
    };
    let mut rows = Vec::new();
    for &axis in axes {
        let (rate, accel) = axis_numbers(kind, shape, axis);
        rows.push(triple_proposal(Target::MaxRate(axis), rate, current));
        rows.push(triple_proposal(Target::Acceleration(axis), accel, current));
    }
    if current.get(Target::JunctionDeviation).is_some() {
        rows.push(triple_proposal(
            Target::JunctionDeviation,
            JUNCTION,
            current,
        ));
    }
    if known(shape.limit_switches) == Some(true) {
        rows.push(triple_proposal(
            Target::HomingFeeds(HomingFeed::Seek),
            HOMING.seek,
            current,
        ));
        rows.push(triple_proposal(
            Target::HomingFeeds(HomingFeed::Feed),
            HOMING.feed,
            current,
        ));
        rows.push(triple_proposal(
            Target::HomingFeeds(HomingFeed::PullOff),
            HOMING.pull_off,
            current,
        ));
    }
    out.proposals = rows.into_iter().flatten().collect();
    out.proposals.sort_by_key(|p| p.target);
    out
}

#[cfg(test)]
#[path = "setup_assistant_tests.rs"]
mod tests;
