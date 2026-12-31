//! Nudging while this page's frame runs (`specs/0140` slice 4, criteria 5 and 6, adrs P6):
//! Alt+Arrow moves the selection 1 mm, Ctrl+Alt+Arrow 0.1 mm, only while the frame runs, one undo
//! step per press and one for a held key.

use curvyo_laser_core::job::FrameShape;

use super::{cut, laser_with_square};
use crate::session::keys::{KeyInput, KeyOutcome};
use crate::session::{Session, Tool};

fn arrow(s: &mut Session, key: &str, ctrl: bool, alt: bool, repeat: bool, at: f64) -> KeyOutcome {
    s.key_down(KeyInput {
        key,
        ctrl,
        alt,
        repeat,
        time_ms: at,
        ..KeyInput::default()
    })
}

/// A laser page with a framed cut square, selected, the Select tool active.
fn page() -> Session {
    let (mut s, square) = laser_with_square();
    cut(&mut s, &[square]);
    s.set_tool(Tool::Select);
    s.selection.set(&[square]);
    s
}

fn text(s: &Session) -> String {
    String::from_utf8(s.frame_bytes(FrameShape::Rectangle).unwrap()).unwrap()
}

#[test]
fn alt_arrow_moves_one_millimetre_while_the_frame_runs() {
    let mut s = page();
    s.set_frame_running(true);
    let before = text(&s);
    let steps = s.undo_len();
    assert_eq!(
        arrow(&mut s, "ArrowRight", false, true, false, 0.0),
        KeyOutcome::Nudged { new_run: true }
    );
    assert_eq!(s.undo_len(), steps + 1, "one undo step per press");
    assert_ne!(
        text(&s),
        before,
        "the next frame text follows the item (the loop's replacement)"
    );
    assert_eq!(s.nudge_readout().unwrap().text, "Δ 1.0, 0.0 mm");
}

#[test]
fn ctrl_alt_arrow_moves_a_tenth_of_a_millimetre() {
    let mut s = page();
    s.set_frame_running(true);
    assert_eq!(
        arrow(&mut s, "ArrowDown", true, true, false, 0.0),
        KeyOutcome::Nudged { new_run: true }
    );
    assert_eq!(s.nudge_readout().unwrap().text, "Δ 0.0, 0.1 mm");
}

#[test]
fn held_keys_within_the_window_are_one_step_and_a_new_press_is_a_new_one() {
    let mut s = page();
    s.set_frame_running(true);
    let steps = s.undo_len();
    arrow(&mut s, "ArrowRight", false, true, false, 0.0);
    assert_eq!(
        arrow(&mut s, "ArrowRight", false, true, true, 500.0),
        KeyOutcome::Nudged { new_run: false }
    );
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(s.nudge_readout().unwrap().text, "Δ 2.0, 0.0 mm");
    // A held key past 600 ms, or the other step size, opens a new step.
    assert_eq!(
        arrow(&mut s, "ArrowRight", false, true, true, 1200.0),
        KeyOutcome::Nudged { new_run: true }
    );
    assert_eq!(
        arrow(&mut s, "ArrowRight", true, true, true, 1300.0),
        KeyOutcome::Nudged { new_run: true }
    );
    assert_eq!(s.undo_len(), steps + 3);
}

#[test]
fn without_a_running_frame_the_chords_do_nothing_and_are_not_consumed() {
    let mut s = page();
    let steps = s.undo_len();
    let before = text(&s);
    for (ctrl, key) in [
        (false, "ArrowLeft"),
        (true, "ArrowUp"),
        (false, "ArrowDown"),
    ] {
        assert_eq!(
            arrow(&mut s, key, ctrl, true, false, 0.0),
            KeyOutcome::Ignored
        );
    }
    assert_eq!(s.undo_len(), steps);
    assert_eq!(text(&s), before);
    // The flag cleared again is the same.
    s.set_frame_running(true);
    s.set_frame_running(false);
    assert_eq!(
        arrow(&mut s, "ArrowLeft", false, true, false, 0.0),
        KeyOutcome::Ignored
    );
}

#[test]
fn a_running_frame_leaves_the_plain_arrows_and_other_pages_alone() {
    let mut s = page();
    s.set_frame_running(true);
    // Plain and Shift arrows keep the steps of 0044.
    arrow(&mut s, "ArrowRight", false, false, false, 0.0);
    assert_eq!(s.nudge_readout().unwrap().text, "Δ 1.0, 0.0 mm");
    s.key_down(KeyInput {
        key: "ArrowRight",
        shift: true,
        time_ms: 5000.0,
        ..KeyInput::default()
    });
    assert_eq!(s.nudge_readout().unwrap().text, "Δ 10.0, 0.0 mm");
    // Ctrl+Arrow without Alt is not ours, and Shift+Alt+Arrow is not either.
    assert_eq!(
        arrow(&mut s, "ArrowRight", true, false, false, 9000.0),
        KeyOutcome::Ignored
    );
    let shift_alt = s.key_down(KeyInput {
        key: "ArrowRight",
        shift: true,
        alt: true,
        ..KeyInput::default()
    });
    assert_eq!(shift_alt, KeyOutcome::Ignored);
    // A page that is not a laser page ignores the flag.
    let mut other = Session::new(5);
    other.set_frame_running(true);
    assert_eq!(
        arrow(&mut other, "ArrowRight", false, true, false, 0.0),
        KeyOutcome::Ignored
    );
}
