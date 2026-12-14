//! The levels of a test run: the class's start value stepped up by a quarter to the class cap.
//!
//! S4b-C1 and C2 of `specs/3q0n-machine-setup-and-jog` (ADR k08s decision 1). Pure; the same
//! class and values always give the same levels.

use crate::machine_shape::{Axis, MachineShape};
use crate::setup_assistant::{CurrentValues, Kind, Target, axis_numbers};
use crate::setup_units::{AccelMmS2, RateMmMin, TOLERANCE, Triple};

/// The step from one level to the next (S4b-C1, a **(Proposal)**).
const STEP: f64 = 1.25;

/// One level: the rows it writes, a rate and an acceleration per axis of the pattern.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    /// 1 for the start value.
    pub n: u8,
    /// The rows, in target order.
    pub values: Vec<(Target, f64)>,
}

/// The rate and the acceleration numbers of one axis.
pub type AxisNumbers = (Axis, Triple<RateMmMin>, Triple<AccelMmS2>);

/// The next value: a quarter more, rounded down to the controller's step of 1, never above `cap`
/// and always at least one more while below it.
fn next(value: f64, cap: f64) -> f64 {
    ((value * STEP).floor().max(value + 1.0)).min(cap)
}

/// The levels of `numbers` (one entry per axis of the pattern). Level 1 is each row's start
/// value; a row the maker holds above its cap is left out of every level (never stepped up).
/// The sequence ends at the first level where every row stands at its cap.
#[must_use]
pub fn levels_of(numbers: &[AxisNumbers], current: &CurrentValues) -> Vec<Level> {
    let mut rows: Vec<(Target, f64, f64)> = Vec::new();
    for (axis, rate, accel) in numbers {
        for (target, t) in [
            (Target::MaxRate(*axis), rate.map(|r| r.0)),
            (Target::Acceleration(*axis), accel.map(|a| a.0)),
        ] {
            if current.get(target).is_some_and(|v| v > t.cap + TOLERANCE) {
                continue;
            }
            rows.push((target, t.start, t.cap));
        }
    }
    rows.sort_by_key(|(target, ..)| *target);
    let mut out = Vec::new();
    let mut values: Vec<f64> = rows.iter().map(|r| r.1).collect();
    for n in 1..=u8::MAX {
        if rows.is_empty() {
            break;
        }
        out.push(Level {
            n,
            values: rows.iter().zip(&values).map(|(r, v)| (r.0, *v)).collect(),
        });
        if rows
            .iter()
            .zip(&values)
            .all(|(r, v)| (r.2 - v).abs() <= TOLERANCE)
        {
            break;
        }
        for (r, v) in rows.iter().zip(values.iter_mut()) {
            *v = next(*v, r.2);
        }
    }
    out
}

fn numbers_of(kind: Kind, shape: MachineShape, axes: &[Axis]) -> Vec<AxisNumbers> {
    axes.iter()
        .map(|&a| {
            let (rate, accel) = axis_numbers(kind, shape, a);
            (a, rate, accel)
        })
        .collect()
}

/// The levels for the pattern's `axes` of a machine of `kind` with these answers (S4b-C1, C2).
#[must_use]
pub fn levels(
    kind: Kind,
    shape: MachineShape,
    current: &CurrentValues,
    axes: &[Axis],
) -> Vec<Level> {
    levels_of(&numbers_of(kind, shape, axes), current)
}

/// Whether the maker holds a value above the cap on a row of `axes`: no Faster is offered then.
#[must_use]
pub fn held_above_cap(
    kind: Kind,
    shape: MachineShape,
    current: &CurrentValues,
    axes: &[Axis],
) -> bool {
    numbers_of(kind, shape, axes)
        .iter()
        .any(|(axis, rate, accel)| {
            [
                (Target::MaxRate(*axis), rate.cap.0),
                (Target::Acceleration(*axis), accel.cap.0),
            ]
            .into_iter()
            .any(|(t, cap)| current.get(t).is_some_and(|v| v > cap + TOLERANCE))
        })
}
