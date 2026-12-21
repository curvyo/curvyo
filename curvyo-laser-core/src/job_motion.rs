//! The time a list of straight moves takes under the machine's acceleration (`specs/0174` J2).
//!
//! GRBL's planner, simplified: the junction speed between two moves follows from the junction
//! deviation, a backward and a forward pass give every move its entry and exit speed, and each
//! move is a trapezoid (or a triangle) between them. Only `+ - × ÷` and `sqrt` are used, so every
//! target gives the same bits.

// µm and mm values here stay far below 2^52; report numbers are never fed back into a job.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use crate::job_input::PointUm;
use crate::machine_profile::{Acceleration, FeedRate};

/// GRBL's default junction deviation (`$11`) in mm; a constant, not a profile field.
const JUNCTION_DEVIATION_MM: f64 = 0.01;
/// The slowest junction speed in mm/s (GRBL's `MINIMUM_JUNCTION_SPEED`).
const MIN_JUNCTION_MM_S: f64 = 0.0;

/// The machine's limits per axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Acceleration along X.
    pub accel_x: Acceleration,
    /// Acceleration along Y.
    pub accel_y: Acceleration,
    /// Rapid rate along X.
    pub rapid_x: FeedRate,
    /// Rapid rate along Y.
    pub rapid_y: FeedRate,
}

impl Limits {
    /// The same `rapid` on both axes and the same `accel` on both.
    #[must_use]
    pub const fn uniform(accel: Acceleration, rapid: FeedRate) -> Self {
        Self {
            accel_x: accel,
            accel_y: accel,
            rapid_x: rapid,
            rapid_y: rapid,
        }
    }
}

impl Limits {
    /// The limits of a profile: Rapid and Acceleration where set, else the max feed and 2,000
    /// mm/s² (`specs/0174` J17).
    #[must_use]
    pub fn of_profile(values: &crate::machine_profile::ProfileValues) -> Self {
        Self {
            accel_x: values.acceleration_x_or_default(),
            accel_y: values.acceleration_y_or_default(),
            rapid_x: values.rapid_x_or_max(),
            rapid_y: values.rapid_y_or_max(),
        }
    }

    /// The rapid speed in mm/min along the move `dx`, `dy` (any unit): the lower of what each
    /// axis allows for its share of the move.
    #[must_use]
    pub fn rapid_along(&self, dx: f64, dy: f64) -> f64 {
        let length = (dx * dx + dy * dy).sqrt();
        if length <= 0.0 {
            return f64::from(self.rapid_x.get().min(self.rapid_y.get()));
        }
        component(f64::from(self.rapid_x.get()), dx / length)
            .min(component(f64::from(self.rapid_y.get()), dy / length))
    }
}

/// One straight move of the planner: its length and unit direction, and the speed it asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Leg {
    length_mm: f64,
    ux: f64,
    uy: f64,
    nominal: f64,
    accel: f64,
    /// The head comes to rest before this move.
    stop: bool,
}

/// One move as the planner takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stroke {
    /// Where it starts.
    pub from: PointUm,
    /// Where it ends.
    pub to: PointUm,
    /// A rapid move, which runs at the rapid rate instead of `feed`.
    pub rapid: bool,
    /// The programmed feed.
    pub feed: FeedRate,
    /// The head stops before it (a Z move, an S change with laser mode off, M5).
    pub stop: bool,
}

fn component(limit: f64, unit: f64) -> f64 {
    if unit.abs() < 1e-12 {
        f64::INFINITY
    } else {
        limit / unit.abs()
    }
}

fn leg(stroke: &Stroke, limits: &Limits) -> Option<Leg> {
    let dx = (stroke.to.x - stroke.from.x) as f64 / 1000.0;
    let dy = (stroke.to.y - stroke.from.y) as f64 / 1000.0;
    let length_mm = (dx * dx + dy * dy).sqrt();
    if length_mm <= 0.0 {
        return None;
    }
    let (ux, uy) = (dx / length_mm, dy / length_mm);
    let accel = component(f64::from(limits.accel_x.get()), ux)
        .min(component(f64::from(limits.accel_y.get()), uy));
    let top = if stroke.rapid {
        component(f64::from(limits.rapid_x.get()), ux)
            .min(component(f64::from(limits.rapid_y.get()), uy))
    } else {
        f64::from(stroke.feed.get())
    };
    Some(Leg {
        length_mm,
        ux,
        uy,
        nominal: top / 60.0,
        accel,
        stop: stroke.stop,
    })
}

/// The speed two moves can pass their junction at, in mm/s (GRBL's junction deviation).
fn junction(a: &Leg, b: &Leg) -> f64 {
    let cos = -(a.ux * b.ux + a.uy * b.uy);
    let cap = a.nominal.min(b.nominal);
    if b.stop || cos > 0.999_999 {
        return MIN_JUNCTION_MM_S;
    }
    if cos < -0.999_999 {
        return cap;
    }
    let sin_half = (0.5 * (1.0 - cos)).sqrt();
    let accel = a.accel.min(b.accel);
    let v2 = accel * JUNCTION_DEVIATION_MM * sin_half / (1.0 - sin_half);
    v2.sqrt().max(MIN_JUNCTION_MM_S).min(cap)
}

/// The seconds of one move entering at `vi`, leaving at `vo`, asking for `nominal`.
fn trapezoid(l: &Leg, vi: f64, vo: f64) -> f64 {
    let peak2 =
        (l.nominal * l.nominal).min((2.0 * l.accel * l.length_mm + vi * vi + vo * vo) / 2.0);
    let peak = peak2.sqrt().max(vi).max(vo);
    if peak <= 0.0 {
        return 0.0;
    }
    let ramp = ((peak - vi) + (peak - vo)) / l.accel;
    let covered =
        (peak * peak - vi * vi) / (2.0 * l.accel) + (peak * peak - vo * vo) / (2.0 * l.accel);
    ramp + (l.length_mm - covered).max(0.0) / peak
}

/// The estimated seconds of `strokes` under `limits`: the job starts and ends at rest.
#[must_use]
pub fn planned_seconds(strokes: &[Stroke], limits: &Limits) -> f64 {
    planned_times(strokes, limits).iter().sum()
}

/// The estimated seconds of each of `strokes` under `limits` (0 for one of no length): the job
/// starts and ends at rest.
#[must_use]
pub fn planned_times(strokes: &[Stroke], limits: &Limits) -> Vec<f64> {
    let mut times = vec![0.0; strokes.len()];
    let mut stop_pending = false;
    let mut legs: Vec<(usize, Leg)> = Vec::with_capacity(strokes.len());
    for (index, stroke) in strokes.iter().enumerate() {
        stop_pending |= stroke.stop;
        if let Some(mut leg) = leg(stroke, limits) {
            leg.stop = std::mem::take(&mut stop_pending);
            legs.push((index, leg));
        }
    }
    let n = legs.len();
    // exit[i]: the speed at the end of move i (junction cap, then the two passes).
    let mut exit: Vec<f64> = (0..n)
        .map(|i| {
            legs.get(i + 1)
                .map_or(0.0, |next| junction(&legs[i].1, &next.1))
        })
        .collect();
    for i in (0..n).rev() {
        // The speed at the start of i can be at most what braking over i allows from its exit.
        let l = &legs[i].1;
        let entry_cap = (exit[i] * exit[i] + 2.0 * l.accel * l.length_mm).sqrt();
        if i > 0 && exit[i - 1] > entry_cap {
            exit[i - 1] = entry_cap;
        }
    }
    let mut entry = 0.0_f64;
    for (i, (index, l)) in legs.iter().enumerate() {
        let reach = (entry * entry + 2.0 * l.accel * l.length_mm).sqrt();
        let out = exit[i].min(reach);
        times[*index] = trapezoid(l, entry, out);
        entry = out;
    }
    times
}

/// The seconds of a straight move of `length_mm` from rest to rest at a top speed of `top_mm_s`
/// and acceleration `accel` mm/s² (the closed form of the planner for one stroke).
#[must_use]
pub fn rest_to_rest_seconds(length_mm: f64, top_mm_s: f64, accel: f64) -> f64 {
    if length_mm <= 0.0 || top_mm_s <= 0.0 || accel <= 0.0 {
        return 0.0;
    }
    let l = Leg {
        length_mm,
        ux: 1.0,
        uy: 0.0,
        nominal: top_mm_s,
        accel,
        stop: true,
    };
    trapezoid(&l, 0.0, 0.0)
}

/// The acceleration in mm/s² of a move along `dx`, `dy` (any unit): the lower of what each axis
/// allows for its share of the move (`specs/0174` J2).
#[must_use]
pub fn acceleration_along(limits: &Limits, dx: f64, dy: f64) -> f64 {
    let length = (dx * dx + dy * dy).sqrt();
    if length <= 0.0 {
        return f64::from(limits.accel_x.get().min(limits.accel_y.get()));
    }
    component(f64::from(limits.accel_x.get()), dx / length)
        .min(component(f64::from(limits.accel_y.get()), dy / length))
}

/// What the planner of an Engrave block with Optimise ON reads of the machine (`specs/0174` J9):
/// its limits and whether it runs in laser mode (with it off every S change stops the head).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Motion {
    /// Rapid and acceleration per axis.
    pub limits: Limits,
    /// GRBL's laser mode (`$32`).
    pub laser_mode: bool,
}

impl Motion {
    /// The motion values of a profile (Rapid and Acceleration where set, else their defaults).
    #[must_use]
    pub fn of_profile(values: &crate::machine_profile::ProfileValues) -> Self {
        Self {
            limits: Limits::of_profile(values),
            laser_mode: values.laser_mode,
        }
    }
}

/// The seconds of `strokes` at constant feed with no acceleration (rapids at their rate).
#[must_use]
pub fn constant_seconds(strokes: &[Stroke], limits: &Limits) -> f64 {
    strokes
        .iter()
        .filter_map(|s| leg(s, limits))
        .map(|l| l.length_mm / l.nominal)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Criterion 25: the Ortur read (20040 and 2000/1800) and a GRBL 1.1 read (other values)
    /// each give their own limits and their own 100 mm rapid.
    #[test]
    fn the_limits_follow_the_profile_values_read_from_the_machine() {
        use crate::machine_profile::MachineProfile;
        use crate::machine_profile_read::{ReadValues, take_from_machine};
        let mut p = MachineProfile::generic_laser();
        let ortur = ReadValues {
            rapid_x: Some(20040.0),
            rapid_y: Some(20040.0),
            acceleration_x: Some(2000.0),
            acceleration_y: Some(1800.0),
            ..ReadValues::default()
        };
        take_from_machine(&mut p, &ortur);
        let l = Limits::of_profile(&p.values);
        assert_eq!((l.rapid_x.get(), l.accel_y.get()), (20040, 1800));
        let t = planned_seconds(&[stroke(0, 0, 100_000, 0, true, 1_000)], &l);
        assert!((t - 0.466).abs() < 0.005, "{t}");
        let grbl11 = ReadValues {
            rapid_x: Some(6000.0),
            rapid_y: Some(6000.0),
            acceleration_x: Some(500.0),
            acceleration_y: Some(400.0),
            ..ReadValues::default()
        };
        take_from_machine(&mut p, &grbl11);
        let l = Limits::of_profile(&p.values);
        assert_eq!((l.rapid_y.get(), l.accel_x.get()), (6000, 500));
        let t = planned_seconds(&[stroke(0, 0, 100_000, 0, true, 1_000)], &l);
        assert!(t > 1.0, "a slower machine takes longer: {t}");
        // Without a read: the max feed and 2,000.
        let l = Limits::of_profile(&MachineProfile::generic_laser().values);
        assert_eq!((l.rapid_x.get(), l.accel_x.get()), (6000, 2000));
    }

    fn stroke(x0: i64, y0: i64, x1: i64, y1: i64, rapid: bool, feed: u32) -> Stroke {
        Stroke {
            from: PointUm::new(x0, y0),
            to: PointUm::new(x1, y1),
            rapid,
            feed: FeedRate::new(u64::from(feed)).unwrap(),
            stop: false,
        }
    }

    fn limits() -> Limits {
        Limits::uniform(Acceleration::DEFAULT, FeedRate::new(20_040).unwrap())
    }

    /// Criterion 21: a 0.56 mm burn at F20000, rest to rest, a = 2000 mm/s².
    #[test]
    fn a_short_burn_is_a_triangle() {
        let s = [stroke(0, 0, 560, 0, false, 20_000)];
        let t = planned_seconds(&s, &limits());
        assert!((t - 0.0335).abs() < 0.0005, "{t}");
        assert!((constant_seconds(&s, &limits()) - 0.0017).abs() < 0.0001);
    }

    /// Criterion 21: a 100 mm rapid at 20040 mm/min, rest to rest.
    #[test]
    fn a_long_rapid_is_a_trapezoid() {
        let s = [stroke(0, 0, 100_000, 0, true, 1_000)];
        let t = planned_seconds(&s, &limits());
        assert!((t - 0.466).abs() < 0.005, "{t}");
    }

    #[test]
    fn a_straight_continuation_does_not_stop() {
        let one = [stroke(0, 0, 20_000, 0, false, 6_000)];
        let two = [
            stroke(0, 0, 10_000, 0, false, 6_000),
            stroke(10_000, 0, 20_000, 0, false, 6_000),
        ];
        let (a, b) = (
            planned_seconds(&one, &limits()),
            planned_seconds(&two, &limits()),
        );
        assert!((a - b).abs() < 1e-9, "{a} {b}");
    }

    #[test]
    fn a_reversal_is_a_stop() {
        let back = [
            stroke(0, 0, 10_000, 0, false, 6_000),
            stroke(10_000, 0, 0, 0, false, 6_000),
        ];
        let one = [stroke(0, 0, 10_000, 0, false, 6_000)];
        let t = planned_seconds(&back, &limits());
        assert!((t - 2.0 * planned_seconds(&one, &limits())).abs() < 1e-9);
    }

    #[test]
    fn the_times_per_move_add_up_to_the_total_and_a_stop_is_kept_across_a_zero_move() {
        let s = [
            stroke(0, 0, 10_000, 0, false, 6_000),
            stroke(10_000, 0, 10_000, 0, false, 6_000),
            stroke(10_000, 0, 20_000, 0, false, 6_000),
        ];
        let times = planned_times(&s, &limits());
        assert!(times[1].abs() < 1e-12);
        assert!((times.iter().sum::<f64>() - planned_seconds(&s, &limits())).abs() < 1e-12);
        let mut stopped = s;
        stopped[1].stop = true;
        let one = planned_seconds(&[stroke(0, 0, 10_000, 0, false, 6_000)], &limits());
        assert!((planned_seconds(&stopped, &limits()) - 2.0 * one).abs() < 1e-9);
        assert!((rest_to_rest_seconds(10.0, 100.0, 2_000.0) - one).abs() < 1e-9);
    }

    #[test]
    fn the_diagonal_uses_the_lower_acceleration() {
        let l = Limits {
            accel_x: Acceleration::new(2_000).unwrap(),
            accel_y: Acceleration::new(1_000).unwrap(),
            rapid_x: FeedRate::new(20_000).unwrap(),
            rapid_y: FeedRate::new(20_000).unwrap(),
        };
        let x = planned_seconds(&[stroke(0, 0, 1_000, 0, false, 20_000)], &l);
        let y = planned_seconds(&[stroke(0, 0, 0, 1_000, false, 20_000)], &l);
        assert!(y > x);
    }
}
