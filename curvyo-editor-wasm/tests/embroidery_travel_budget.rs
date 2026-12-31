//! The condition of `specs/0160-embroidery` criterion 117 (`adrs.md` EM43, plan P2): the travel
//! fill of a 100 x 100 mm Tatami with ten round holes of 8 mm, the port's Travel-on entry alone,
//! in thread CPU time, median of 20 runs. Asserted at 20 ms in release builds (`--release`),
//! printed in debug.
#![allow(clippy::unwrap_used, clippy::cast_precision_loss, missing_docs)]

mod cpu_time;

use std::f64::consts::TAU;
use std::time::Duration;

use curvyo_inkstitch_core::{Angle, Mm, Tatami, TravelEnds, tatami_fill_travel};
use kurbo::Point;

const TIMED: bool = !cfg!(debug_assertions);

fn gon(c: Point, r: f64, n: usize) -> Vec<Point> {
    (0..n)
        .rev()
        .map(|k| {
            let a = k as f64 * TAU / n as f64;
            Point::new(c.x + r * libm::cos(a), c.y + r * libm::sin(a))
        })
        .collect()
}

#[test]
fn a_100_mm_tatami_with_ten_holes_travels_within_20_ms() {
    let mut rings = vec![vec![
        Point::new(0.0, 0.0),
        Point::new(100.0, 0.0),
        Point::new(100.0, 100.0),
        Point::new(0.0, 100.0),
    ]];
    for y in [30.0, 70.0] {
        for x in [15.0, 32.5, 50.0, 67.5, 85.0] {
            rings.push(gon(Point::new(x, y), 4.0, 64));
        }
    }
    let t = Tatami {
        angle: Angle::from_degrees(0.0).unwrap(),
        row_spacing: Mm::new(0.25).unwrap(),
        end_row_spacing: None,
        max_stitch: Mm::new(3.0).unwrap(),
        staggers: 4,
    };
    let mut times: Vec<Duration> = (0..20)
        .map(|_| {
            let (runs, took) =
                cpu_time::cpu_time_of(|| tatami_fill_travel(&rings, &t, TravelEnds::default()));
            assert_eq!(runs.len(), 1, "one block");
            took
        })
        .collect();
    times.sort();
    let median = times[10];
    let budget = Duration::from_millis(20);
    eprintln!("travel fill: {median:?} (thread CPU, median of 20, budget {budget:?})");
    if TIMED {
        assert!(median <= budget, "{median:?} > {budget:?}");
    }
}
