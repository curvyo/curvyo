//! Whether a controller that stands has run all the jog motion it accepted (`specs/3q0n` S4-C7).
//!
//! GRBL 1.1 answers a feed hold (`!`) during a jog with the jog cancel: it stops, flushes every
//! jog block it had planned and stands `Idle`. A block is planned before its line is answered
//! `ok`, and a planned block either runs to its end or is flushed, so a controller that stands
//! has moved by exactly the sum of the answered lines unless something cancelled it. The rule
//! uses positions only, never the clock, so it holds whatever time the machine takes to stop.
//! A path is written one leg at a time on the same rule: the next leg goes out only when a
//! report shows the controller standing where the answered legs end (`specs/3q0n` S4b-C9).

use crate::millimetres::Millimetres;

/// What two reports may differ by in a position they both read: three decimals, half a
/// thousandth at each end, with room to spare.
pub const JOG_END_TOLERANCE: Millimetres = Millimetres(0.01);
/// What GRBL's single-precision position may drift by per relative line it adds up: half the
/// float spacing at 1000 mm (`2^-14` mm), rounded up.
pub const JOG_END_DRIFT_PER_LINE: Millimetres = Millimetres(0.000_031);

/// The jog motion of one run, as the connector counts it from GRBL's answers and reports.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JogTally {
    /// The summed, signed motion per axis (X, Y, Z) of the `$J=` lines GRBL answered `ok`, each
    /// as written on the wire.
    pub answered: [Millimetres; 3],
    /// How far the reports moved per axis since the jog began, in the frame they use (`MPos` or
    /// `WPos`, the work offset does not change during a jog).
    pub moved: [Millimetres; 3],
    /// The length of one motor step per axis (`1 / $100` to `$102`), when it is known: GRBL
    /// rounds every target and every reported position to its step grid.
    pub step: [Option<Millimetres>; 3],
    /// How many lines were answered.
    pub lines: u32,
}

/// Whether a controller that reports it stands has stopped short of the motion it answered,
/// on any axis by more than the tolerance: a stop from outside flushed accepted motion.
#[must_use]
pub fn stopped_short(tally: &JogTally) -> bool {
    let drift = JOG_END_DRIFT_PER_LINE.0 * f64::from(tally.lines);
    (0..3).any(|axis| {
        let step = tally.step[axis].map_or(0.0, |s| s.0.abs());
        let allowed = JOG_END_TOLERANCE.0 + step + drift;
        (tally.answered[axis].0 - tally.moved[axis].0).abs() > allowed
    })
}

/// What one status report means for a path written one leg at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegCheck {
    /// The leg still runs, or its answer has not come yet: the next report decides.
    Wait,
    /// The controller stands where the answered legs end: the next leg may be written.
    Reached,
    /// Something outside the path stopped it (a hold, a door, an alarm, a cancel at the
    /// machine): the path ends at once and no further leg is written.
    Ended,
}

/// The verdict of a report in `state` on a path whose last written leg and reported position are
/// `tally`; `answered` says that leg was answered `ok` before the report was read (GRBL prints
/// in order, so such a report shows the controller after it planned the leg; an earlier one
/// still shows it standing at the previous leg's end).
/// GRBL 1.1 ends a jog on a feed hold by flushing its planned blocks and standing `Idle`: with
/// one leg in its buffer, an `Idle` short of the answered motion is a stop from outside.
#[must_use]
pub fn leg_check(state: &str, tally: &JogTally, answered: bool) -> LegCheck {
    match state {
        "Jog" => LegCheck::Wait,
        "Idle" if !answered => LegCheck::Wait,
        "Idle" if stopped_short(tally) => LegCheck::Ended,
        "Idle" => LegCheck::Reached,
        _ => LegCheck::Ended,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mm(x: f64, y: f64, z: f64) -> [Millimetres; 3] {
        [Millimetres(x), Millimetres(y), Millimetres(z)]
    }

    fn tally(answered: [Millimetres; 3], moved: [Millimetres; 3], lines: u32) -> JogTally {
        JogTally {
            answered,
            moved,
            step: [None; 3],
            lines,
        }
    }

    #[test]
    fn a_stand_short_of_the_answered_motion_is_a_stop_from_outside() {
        let cases = [
            // (answered, moved, lines, short)
            (mm(-50.0, 0.0, 0.0), mm(-50.0, 0.0, 0.0), 10, false),
            (mm(-50.0, 0.0, 0.0), mm(-49.991, 0.0, 0.0), 10, false),
            (mm(-50.0, 0.0, 0.0), mm(-49.98, 0.0, 0.0), 1, true),
            (mm(-50.0, 0.0, 0.0), mm(-47.5, 0.0, 0.0), 10, true),
            // A slow feed flushes little: 0.02 mm is still seen.
            (mm(0.167, 0.0, 0.0), mm(0.147, 0.0, 0.0), 1, true),
            // Nothing ran at all.
            (mm(0.0, 5.0, 0.0), mm(0.0, 0.0, 0.0), 1, true),
            // A direction change: +5 then -3 ends at +2.
            (mm(2.0, 0.0, 0.0), mm(2.0, 0.0, 0.0), 2, false),
            (mm(2.0, 0.0, 0.0), mm(4.0, 0.0, 0.0), 2, true),
            // A closed step on X and one on Y.
            (mm(-1.0, -1.0, 0.0), mm(-1.0, -1.0, 0.0), 2, false),
            (mm(-1.0, -1.0, 0.0), mm(-1.0, 0.0, 0.0), 2, true),
            // Z.
            (mm(0.0, 0.0, 0.1), mm(0.0, 0.0, 0.1), 1, false),
            // Nothing answered, nothing moved (the first report of a jog).
            (mm(0.0, 0.0, 0.0), mm(0.0, 0.0, 0.0), 0, false),
        ];
        for (answered, moved, lines, short) in cases {
            assert_eq!(
                stopped_short(&tally(answered, moved, lines)),
                short,
                "{answered:?} {moved:?}"
            );
        }
    }

    #[test]
    fn the_step_grid_and_the_float_drift_of_many_lines_are_no_stop() {
        // 5 steps per mm: a target lands up to half a step (0.1 mm) off at each end.
        let coarse = JogTally {
            step: [Some(Millimetres(0.2)); 3],
            ..tally(mm(-10.0, 0.0, 0.0), mm(-9.8, 0.0, 0.0), 1)
        };
        assert!(!stopped_short(&coarse));
        let flushed = JogTally {
            moved: mm(-9.5, 0.0, 0.0),
            ..coarse
        };
        assert!(stopped_short(&flushed));
        // A hold of 2000 lines may drift 0.06 mm in GRBL's float sums.
        assert!(!stopped_short(&tally(
            mm(-300.0, 0.0, 0.0),
            mm(-299.95, 0.0, 0.0),
            2_000
        )));
    }

    #[test]
    fn s4b_c09_a_path_leg_is_reached_only_standing_at_its_end_after_its_answer() {
        let at_end = tally(mm(-10.0, 0.0, 0.0), mm(-10.0, 0.0, 0.0), 3);
        let short = tally(mm(-10.0, 0.0, 0.0), mm(-7.5, 0.0, 0.0), 3);
        let grid = JogTally {
            step: [Some(Millimetres(0.2)); 3],
            ..tally(mm(-10.0, 0.0, 0.0), mm(-9.9, 0.0, 0.0), 3)
        };
        let cases = [
            // (state, tally, answered, verdict)
            ("Idle", at_end, true, LegCheck::Reached),
            ("Idle", grid, true, LegCheck::Reached),
            // Not answered yet: the report shows the head before the leg was planned.
            ("Idle", at_end, false, LegCheck::Wait),
            ("Idle", short, false, LegCheck::Wait),
            // A feed hold flushed the leg: GRBL stands Idle short of it.
            ("Idle", short, true, LegCheck::Ended),
            // Still running, wherever it is.
            ("Jog", short, true, LegCheck::Wait),
            ("Jog", at_end, true, LegCheck::Wait),
            // Every state outside a jog ends the path.
            ("Hold", at_end, true, LegCheck::Ended),
            ("Door", at_end, true, LegCheck::Ended),
            ("Alarm", at_end, true, LegCheck::Ended),
            ("Check", at_end, true, LegCheck::Ended),
            ("Sleep", at_end, true, LegCheck::Ended),
            ("Home", at_end, true, LegCheck::Ended),
            ("Run", at_end, true, LegCheck::Ended),
        ];
        for (state, t, answered, verdict) in cases {
            assert_eq!(leg_check(state, &t, answered), verdict, "{state} {t:?}");
        }
    }
}
