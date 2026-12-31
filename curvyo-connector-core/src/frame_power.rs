//! The one check of a frame's power that the job machine and the GRBL driver share (`specs/0140`
//! criterion 2, ADR zc4t decision 4): the cap the controller allows and the frame's words under it.

use crate::frame_text::{FrameMoves, NotAFrame, check_spindle, check_with};
use crate::message::JobMode;

/// The highest frame power, per mille of the controller's maximum `S` (`$30`): 5 % (Frage pj7n
/// default A). The app's value can never raise it.
pub const FRAME_POWER_CAP_PERMILLE: u16 = 50;

/// The highest `S` a frame may set on a controller: `floor($30 × cap / 1000)`, only with laser
/// mode known on (`$32=1`) and `$30` known; `None` otherwise, so only laser-off frames pass.
#[must_use]
pub fn frame_s_cap(laser_mode: Option<bool>, s_max: Option<u32>) -> Option<u32> {
    match (laser_mode, s_max) {
        (Some(true), Some(s_max)) => {
            let cap = u64::from(s_max) * u64::from(FRAME_POWER_CAP_PERMILLE) / 1_000;
            Some(u32::try_from(cap).unwrap_or(u32::MAX))
        }
        _ => None,
    }
}

/// A frame that passed: its moves, and whether any of its moves sets `S` above 0.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedFrame {
    /// The moves, for the travel check.
    pub moves: FrameMoves,
    /// The frame holds an `M4` (lit, or at `S0` with the enable asserted): it runs only under a
    /// lease.
    pub powered: bool,
}

/// Why a frame is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRefusal {
    /// A word outside the list, or no move at all (`NotAFrame`).
    Words(NotAFrame),
    /// The frame sets `S` above the cap, or above 0 where no power is allowed (`FramePower`).
    Power,
}

/// Checks a frame for a controller of `mode` whose highest frame `S` is `cap` (see
/// [`frame_s_cap`]). A spindle frame keeps its own list and never takes power; at a cap of
/// `None` or 0 a laser frame passes exactly when [`crate::check_frame`] passes it, and one that
/// only the powered list takes (any `M4`) is [`FrameRefusal::Power`].
///
/// # Errors
/// [`FrameRefusal::Words`] for a word outside the list or a frame without a move,
/// [`FrameRefusal::Power`] for an `S` above the cap, or an `M4` where no power is allowed.
pub fn check_frame_power(
    text: &str,
    mode: Option<JobMode>,
    cap: Option<u32>,
) -> Result<CheckedFrame, FrameRefusal> {
    if mode == Some(JobMode::Spindle) {
        let moves = check_spindle(text).map_err(FrameRefusal::Words)?;
        return no_move_or(moves, false);
    }
    let Some(allowed) = cap.filter(|c| *c > 0) else {
        // No power allowed: the built list decides, and a frame that only the powered list
        // takes (an `M4`, even at `S0`) is refused for its power.
        return match check_with(text, false) {
            Ok((moves, _)) => no_move_or(moves, false),
            Err(_) if check_with(text, true).is_ok() => Err(FrameRefusal::Power),
            Err(words) => Err(FrameRefusal::Words(words)),
        };
    };
    let (moves, fired) = check_with(text, true).map_err(FrameRefusal::Words)?;
    if fired.is_some_and(|highest| highest > f64::from(allowed)) {
        return Err(FrameRefusal::Power);
    }
    // Every frame with an `M4` runs under the lease, at `S0` too: the `M4` asserts the enable.
    no_move_or(moves, fired.is_some())
}

fn no_move_or(moves: FrameMoves, powered: bool) -> Result<CheckedFrame, FrameRefusal> {
    if moves.is_empty() {
        return Err(FrameRefusal::Words(NotAFrame { line: 1 }));
    }
    Ok(CheckedFrame { moves, powered })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: &str =
        "G21\nG90\nM5\nM9\nG1 X10.000 Y10.000 F3000 S0\nG1 X60.000 Y10.000 F3000 S0\n";
    const LIT: &str = "G21\nG90\nM5\nM9\nG1 X10.000 Y10.000 F3000 S0\nM4\nG1 X60.000 Y10.000 F3000 S50\nG1 X10.000 Y10.000 F3000 S50\nM5\n";

    fn power(text: &str, cap: Option<u32>) -> Result<bool, FrameRefusal> {
        check_frame_power(text, Some(JobMode::Laser), cap).map(|c| c.powered)
    }

    #[test]
    fn the_cap_is_five_percent_of_s_max_and_only_with_laser_mode_known_on() {
        assert_eq!(frame_s_cap(Some(true), Some(1_000)), Some(50));
        assert_eq!(frame_s_cap(Some(true), Some(255)), Some(12));
        assert_eq!(frame_s_cap(Some(false), Some(1_000)), None);
        assert_eq!(frame_s_cap(None, Some(1_000)), None);
        assert_eq!(frame_s_cap(Some(true), None), None);
    }

    #[test]
    fn a_dark_frame_passes_at_every_cap_and_a_lit_one_only_up_to_it() {
        for cap in [None, Some(0), Some(50)] {
            assert_eq!(power(DARK, cap), Ok(false), "{cap:?}");
        }
        assert_eq!(power(LIT, Some(50)), Ok(true));
        assert_eq!(power(LIT, Some(49)), Err(FrameRefusal::Power));
        assert_eq!(power(LIT, Some(0)), Err(FrameRefusal::Power));
        assert_eq!(power(LIT, None), Err(FrameRefusal::Power));
    }

    #[test]
    fn m4_comes_after_the_approach_m3_never_and_m5_closes_the_frame() {
        let words = |text: &str| matches!(power(text, Some(50)), Err(FrameRefusal::Words(_)));
        // M4 before the first move: the approach would burn.
        assert!(words(
            "G21\nG90\nM5\nM4\nG1 X1 Y1 F3000 S0\nG1 X2 Y1 F3000 S10\nM5\n"
        ));
        // The approach itself lit.
        assert!(words("G21\nG90\nM5\nG1 X1 Y1 F3000 S10\nM4\nM5\n"));
        // M3 is never a frame word.
        assert!(words(
            "G21\nG90\nM5\nG1 X1 Y1 F3000 S0\nM3\nG1 X2 Y1 F3000 S10\nM5\n"
        ));
        // No M5 after the M4.
        assert!(words(
            "G21\nG90\nM5\nG1 X1 Y1 F3000 S0\nM4\nG1 X2 Y1 F3000 S10\n"
        ));
        // A second M4.
        assert!(words(
            "G21\nG90\nM5\nG1 X1 Y1 F3000 S0\nM4\nG1 X2 Y1 F3000 S10\nM5\nM4\nG1 X1 Y1 F3000 S10\nM5\n"
        ));
        // S above 0 after the closing M5.
        assert!(words(
            "G21\nG90\nM5\nG1 X1 Y1 F3000 S0\nM4\nM5\nG1 X2 Y1 F3000 S10\n"
        ));
        // M4 on the line of a move.
        assert!(words(
            "G21\nG90\nM5\nG1 X1 Y1 F3000 S0\nM4 G1 X2 Y1 F3000 S10\nM5\n"
        ));
    }

    /// An `M4` whose moves all keep `S0`: it still asserts the enable (review of 0140,
    /// must-fix 1).
    const M4_DARK: &str = "G21\nG90\nM5\nG1 X1 Y1 F3000 S0\nM4\nG1 X2 Y1 F3000 S0\nM5\n";

    #[test]
    fn the_word_list_without_power_is_the_built_one() {
        assert!(crate::check_frame(LIT).is_err());
        assert!(crate::check_frame(DARK).is_ok());
        // (A text without a move is the one difference: never a frame here.)
        for text in [DARK, LIT, M4_DARK, "G21\nG90\nM3\nG1 X1 Y1 F3000 S0\n"] {
            for cap in [None, Some(0)] {
                assert_eq!(
                    check_frame_power(text, Some(JobMode::Laser), cap).is_ok(),
                    crate::check_frame(text).is_ok(),
                    "{text:?} at {cap:?}"
                );
            }
        }
        assert_eq!(power(M4_DARK, None), Err(FrameRefusal::Power));
        assert_eq!(power(M4_DARK, Some(0)), Err(FrameRefusal::Power));
    }

    #[test]
    fn every_frame_with_m4_is_powered_even_at_s0() {
        assert_eq!(power(M4_DARK, Some(50)), Ok(true));
    }

    #[test]
    fn a_spindle_frame_never_takes_power() {
        let spindle = "G21\nG90\nM5\nG0 Z5\nG1 X1 Y1 F3000\n";
        let checked = check_frame_power(spindle, Some(JobMode::Spindle), Some(50)).unwrap();
        assert!(!checked.powered);
        assert!(check_frame_power(LIT, Some(JobMode::Spindle), Some(50)).is_err());
    }
}
