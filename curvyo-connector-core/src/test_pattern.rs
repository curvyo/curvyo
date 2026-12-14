//! The test run's movement pattern as legs in machine coordinates (`specs/3q0n` S4b-C3, ADR k08s
//! decision 3).
//!
//! Pure: the caller passes the start, the size, the travel and the feeds. The legs carry no
//! spindle word; the connector's path writes `M5` and `M9` before the first `$J=` line.

use crate::jog::{Feed, TravelBox};
use crate::millimetres::Millimetres;
use crate::move_path::Leg;

/// How many times the pattern is driven.
const ROUNDS: usize = 3;
/// A side shorter than this has no room worth a test (mm).
const MIN_SIDE_MM: f64 = 1.0;

/// The axes a test run moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternAxes {
    /// X and Y: back and forth per axis, the diagonal, a square with sharp corners.
    Xy,
    /// Z only: back and forth down from the start (a mill).
    Z,
}

/// The displacement from `at` along one axis for a side of `size` inside `[low, high]`: towards
/// the end with room for the whole side (the positive one first), else the larger room.
fn reach(at: f64, size: f64, range: Option<(f64, f64)>) -> f64 {
    let Some((low, high)) = range else {
        return size;
    };
    let (up, down) = ((high - at).max(0.0), (at - low).max(0.0));
    if up + 1e-9 >= size {
        size
    } else if down + 1e-9 >= size {
        -size
    } else if up >= down {
        up
    } else {
        -down
    }
}

fn leg(x: Option<f64>, y: Option<f64>, z: Option<f64>, feed: f64) -> Leg {
    Leg {
        x: x.map(Millimetres),
        y: y.map(Millimetres),
        z: z.map(Millimetres),
        feed: Feed(feed),
    }
}

/// The legs of one test run from machine position `start`: three rounds of X out and back, Y out
/// and back, the diagonal out and back and a square with sharp corners, all ending at the start;
/// on `Z` three rounds down and up. `size` is the side of the square (the length for Z) and is
/// held to `within` when the travel is known. On a mill `z_top` lifts Z first, and the run ends
/// there. `feed` is the rate of each axis; a leg moving two axes takes the lower of X and Y.
/// Empty when the travel leaves no room.
#[must_use]
pub fn test_pattern(
    start: [f64; 3],
    size: [Millimetres; 2],
    axes: PatternAxes,
    within: Option<&TravelBox>,
    feed: [Feed; 3],
    z_top: Option<Millimetres>,
) -> Vec<Leg> {
    let mut legs = Vec::new();
    let top = z_top.map(|z| z.0);
    if let Some(z) = top {
        legs.push(leg(None, None, Some(z), feed[2].0));
    }
    let [x, y, z] = [start[0], start[1], top.unwrap_or(start[2])];
    match axes {
        PatternAxes::Xy => {
            let reach_of = |n: usize, range: Option<(f64, f64)>| {
                let span = range.map_or(f64::MAX, |(low, high)| high - low);
                reach([x, y][n], size[n].0.abs().min(span), range)
            };
            let dx = reach_of(0, within.map(|w| (w.min[0], w.max[0])));
            let dy = reach_of(1, within.map(|w| (w.min[1], w.max[1])));
            if dx.abs() < MIN_SIDE_MM || dy.abs() < MIN_SIDE_MM {
                return Vec::new();
            }
            let both = feed[0].0.min(feed[1].0);
            let (fx, fy) = (feed[0].0, feed[1].0);
            let (x1, y1) = (x + dx, y + dy);
            for _ in 0..ROUNDS {
                legs.extend([
                    leg(Some(x1), None, None, fx),
                    leg(Some(x), None, None, fx),
                    leg(None, Some(y1), None, fy),
                    leg(None, Some(y), None, fy),
                    leg(Some(x1), Some(y1), None, both),
                    leg(Some(x), Some(y), None, both),
                    leg(Some(x1), Some(y), None, both),
                    leg(Some(x1), Some(y1), None, both),
                    leg(Some(x), Some(y1), None, both),
                    leg(Some(x), Some(y), None, both),
                ]);
            }
        }
        PatternAxes::Z => {
            let low = within.and_then(|w| w.z).map_or(f64::MIN, |[low, _]| low);
            let down = (z - size[0].0.abs()).max(low);
            if (z - down) < MIN_SIDE_MM {
                return Vec::new();
            }
            for _ in 0..ROUNDS {
                legs.extend([
                    leg(None, None, Some(down), feed[2].0),
                    leg(None, None, Some(z), feed[2].0),
                ]);
            }
        }
    }
    legs
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;
    use crate::move_path::{MAX_LEGS, check_path};

    fn mm(v: f64) -> Millimetres {
        Millimetres(v)
    }

    const FEED: [Feed; 3] = [Feed(3000.0), Feed(2400.0), Feed(600.0)];

    fn listing(legs: &[Leg]) -> String {
        let mut text = String::new();
        for l in legs {
            for (letter, v) in [('X', l.x), ('Y', l.y), ('Z', l.z)] {
                if let Some(v) = v {
                    let _ = write!(text, "{letter}{:.3} ", v.0);
                }
            }
            let _ = writeln!(text, "F{:.0}", l.feed.0);
        }
        text
    }

    fn end(legs: &[Leg], start: [f64; 3]) -> [f64; 3] {
        legs.iter().fold(start, |at, l| l.target(at))
    }

    #[test]
    fn s4b_c03_the_laser_pattern_is_a_golden_and_ends_at_the_start() {
        let start = [-100.0, -50.0, 0.0];
        let legs = test_pattern(start, [mm(50.0); 2], PatternAxes::Xy, None, FEED, None);
        assert_eq!(
            listing(&legs),
            include_str!("../tests/fixtures/test_pattern/laser_xy.txt")
        );
        assert_eq!(end(&legs, start), start);
        assert_eq!(legs.len(), 30);
        assert!(legs.len() <= MAX_LEGS);
    }

    #[test]
    fn s4b_c03_the_mill_pattern_lifts_z_first_and_ends_at_the_start_below_the_top() {
        let start = [-100.0, -50.0, -30.0];
        let within = TravelBox::new([300.0, 180.0], [false, false]).with_z(45.0);
        let legs = test_pattern(
            start,
            [mm(50.0); 2],
            PatternAxes::Xy,
            Some(&within),
            FEED,
            Some(mm(-1.0)),
        );
        assert_eq!(
            listing(&legs),
            include_str!("../tests/fixtures/test_pattern/mill_xy.txt")
        );
        assert_eq!(end(&legs, start), [-100.0, -50.0, -1.0]);
        assert_eq!(
            check_path(&legs, start, Some(&within), true, Some(true)),
            Ok(())
        );
    }

    #[test]
    fn s4b_c03_the_z_pattern_goes_down_and_up_three_times_from_the_top() {
        let start = [-100.0, -50.0, -30.0];
        let within = TravelBox::new([300.0, 180.0], [false, false]).with_z(45.0);
        let legs = test_pattern(
            start,
            [mm(20.0); 2],
            PatternAxes::Z,
            Some(&within),
            FEED,
            Some(mm(-1.0)),
        );
        assert_eq!(
            listing(&legs),
            include_str!("../tests/fixtures/test_pattern/mill_z.txt")
        );
        assert!(legs.iter().all(|l| l.x.is_none() && l.y.is_none()));
        assert_eq!(end(&legs, start)[2], -1.0);
    }

    #[test]
    fn s4b_c03_the_size_is_clamped_to_the_travel_and_turns_to_the_side_with_room() {
        // 120 mm of X travel and 50 mm of Y: a 200 mm side shrinks to the travel.
        let within = TravelBox::new([120.0, 50.0], [false, false]);
        let start = [-10.0, -5.0, 0.0];
        let legs = test_pattern(
            start,
            [mm(200.0); 2],
            PatternAxes::Xy,
            Some(&within),
            FEED,
            None,
        );
        // The head stands near the positive end: the pattern goes towards the negative one.
        assert_eq!(legs[0].x, Some(mm(-120.0)));
        assert_eq!(legs[2].y, Some(mm(-50.0)));
        assert_eq!(
            check_path(&legs, start, Some(&within), true, None),
            Ok(()),
            "every target is inside the travel"
        );
        assert_eq!(end(&legs, start), start);
    }

    #[test]
    fn s4b_c03_no_room_gives_no_legs() {
        let within = TravelBox::new([0.5, 50.0], [false, false]);
        let legs = test_pattern(
            [-0.2, -5.0, 0.0],
            [mm(50.0); 2],
            PatternAxes::Xy,
            Some(&within),
            FEED,
            None,
        );
        assert_eq!(legs, []);
    }

    #[test]
    fn s4b_c03_there_is_no_spindle_word_and_no_cutting_move_in_a_leg() {
        // A leg has only axes and a feed: the type has nowhere to put an `S` or an `M`.
        let legs = test_pattern([0.0; 3], [mm(50.0); 2], PatternAxes::Xy, None, FEED, None);
        assert!(legs.iter().all(|l| l.z.is_none()));
    }
}
