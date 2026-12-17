//! Where a restart from a line begins: its line, the position proof, the lines that take a
//! stopped machine there with the laser off (`specs/0118` 2e, adrs R3, R4, R6).

use crate::gcode_words::{strip, words};
use crate::job_list::StopPoint;
use crate::jog::JogStep;
use crate::millimetres::Millimetres;
use crate::modal::{Modal, Spindle};

/// GRBL's planner blocks until `$I` names them (`[OPT:V,15,128]` names 15).
pub const PLANNER_BLOCKS: u32 = 16;

/// Two work offsets within this distance per axis are the same (mm).
const SAME: f64 = 0.01;

/// Whether a line moves an axis: a word X, Y or Z (an arc counts one).
fn moves(line: &str) -> bool {
    let stripped = strip(line);
    words(&stripped).is_some_and(|w| w.iter().any(|(l, _)| matches!(l, 'X' | 'Y' | 'Z')))
}

/// The line a restart begins at: from the acknowledged line `acked` back over `blocks` motion
/// lines (GRBL's planner may hold them unburned), never before `run_from`; so a few segments may
/// burn twice and none is skipped.
#[must_use]
pub fn restart_line(text: &str, acked: u32, run_from: u32, blocks: u32) -> u32 {
    let floor = run_from.max(1);
    if acked < floor || blocks == 0 {
        return floor;
    }
    let lines: Vec<&str> = text
        .lines()
        .take(usize::try_from(acked).unwrap_or(usize::MAX))
        .collect();
    let mut counted = 0;
    let mut line = acked;
    while line >= floor {
        let at = usize::try_from(line - 1).unwrap_or(usize::MAX);
        if lines.get(at).is_some_and(|l| moves(l)) {
            counted += 1;
            if counted == blocks {
                return line;
            }
        }
        line -= 1;
    }
    floor
}

/// What the connector knows of the machine now, for the position proof.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Now {
    /// Homed since the connector identified the controller.
    pub(crate) homed: bool,
    /// The machine position the controller last reported.
    pub(crate) machine: Option<[Millimetres; 3]>,
    /// The work offset the controller last reported.
    pub(crate) offset: Option<[Millimetres; 3]>,
    /// No break of trust since a Stop interrupted the job (Frage 390 C): GRBL kept its count.
    pub(crate) unbroken: bool,
}

/// Rule a of `specs/0132` criterion 12: the position is trusted. The work offset must be the
/// stored one also after a Home (Curvyo writes no `G10`/`G92`), then the machine is homed, or
/// nothing broke since a Stop and the head stands where it stopped.
pub(crate) fn position(stop: Option<&StopPoint>, now: &Now) -> Result<(), &'static str> {
    let stored = stop.and_then(|s| s.work_offset);
    let (Some(stored), Some(offset), Some(_)) = (stored, now.offset, now.machine) else {
        return Err("No position from the machine");
    };
    if stored
        .iter()
        .zip(offset)
        .any(|(a, b)| (a.0 - b.0).abs() > SAME)
    {
        return Err("Work offset changed");
    }
    let same = |a: Option<[Millimetres; 3]>, b: Option<[Millimetres; 3]>| {
        a.zip(b)
            .is_some_and(|(a, b)| a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() <= SAME))
    };
    let stood = stop.and_then(|s| s.machine_position);
    if now.homed || (now.unbroken && same(stood, now.machine)) {
        Ok(())
    } else {
        Err("Not homed")
    }
}

/// A coordinate with three decimals, never `-0.000`.
fn coordinate(value: f64) -> String {
    let text = format!("{value:.3}");
    if text == "-0.000" {
        "0.000".to_owned()
    } else {
        text
    }
}

/// A feed or power: whole numbers without decimals, others with up to three.
fn short(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// `M5`, `M9` and the fixed modes (`G21 G90 G17 G94`, and a work system other than `G54`).
fn head(modal: &Modal) -> Vec<String> {
    let modes = if modal.work == 54 {
        "G21 G90 G17 G94".to_owned()
    } else {
        format!("G21 G90 G17 G94 G{}", modal.work)
    };
    vec!["M5".to_owned(), "M9".to_owned(), modes]
}

/// The travel to X and Y of line n at the 10 mm jog feed, `S0`.
fn travel(modal: &Modal) -> String {
    let [x, y, _] = modal.position;
    format!(
        "G1 X{} Y{} F{} S0",
        coordinate(x.unwrap_or_default()),
        coordinate(y.unwrap_or_default()),
        short(JogStep::Ten.feed().0)
    )
}

/// The rebuilt state: units, distance, arc mode, plane, feed mode; then the motion word with `F`
/// (an arc mode as `G1`: line n names its own).
fn state(modal: &Modal) -> [String; 2] {
    let mut words = vec![
        if modal.inches { "G20" } else { "G21" },
        if modal.incremental { "G91" } else { "G90" },
    ];
    if modal.arc_incremental {
        words.push("G91.1");
    }
    words.push(match modal.plane {
        18 => "G18",
        19 => "G19",
        _ => "G17",
    });
    words.push(if modal.inverse_time { "G93" } else { "G94" });
    let motion = match modal.motion {
        2 | 3 => "G1".to_owned(),
        other => format!("G{other}"),
    };
    let motion = match modal.feed {
        Some(f) => format!("{motion} F{}", short(f)),
        None => motion,
    };
    [words.join(" "), motion]
}

/// `M7`, `M8` as the state has them.
fn coolant(modal: &Modal) -> impl Iterator<Item = String> {
    [(modal.mist, "M7"), (modal.flood, "M8")]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, word)| word.to_owned())
}

/// `S` with `M3`/`M4` as the state has the spindle (just `S` while it is off).
fn spindle(modal: &Modal) -> String {
    let power = format!("S{}", short(modal.power));
    match modal.spindle {
        Spindle::Constant => format!("{power} M3"),
        Spindle::Dynamic => format!("{power} M4"),
        Spindle::Off => power,
    }
}

/// The lines that take a stopped machine to the position and state before the restart line,
/// laser off until the last one: `M5`, `M9`; `G21 G90 G17 G94` (and a work system other than
/// `G54`); the travel `G1 … S0` at the 10 mm jog feed (Z first when it goes up from `z_now`, the
/// work Z now); the rebuilt state (an arc mode as `G1`, line n names its own); `S` with `M3`/`M4` when the laser was on.
pub(crate) fn entry(modal: &Modal, z_now: Option<f64>) -> Vec<String> {
    let mut lines = head(modal);
    let travel = travel(modal);
    let lift = modal.position[2]
        .map(|z| format!("G1 Z{} F{} S0", coordinate(z), short(JogStep::Ten.feed().0)));
    let up = matches!((modal.position[2], z_now), (Some(z), Some(now)) if z > now);
    match lift {
        Some(lift) if up => lines.extend([lift, travel]),
        Some(lift) => lines.extend([travel, lift]),
        None => lines.push(travel),
    }
    lines.extend(state(modal));
    lines.extend(coolant(modal));
    lines.push(spindle(modal));
    lines
}

/// The seconds a spindle gets to run up when the job's own text names none (Proposal): the
/// spin-up the CNC writer's tool-change blocks use by default (`G4 P3`).
pub(crate) const SPIN_UP_SECONDS: f64 = 3.0;

/// The descent to the line's Z, in millimetres a minute: the job's own feed (converted from
/// inches when the job is in them), else the jog feed.
fn descent_feed(modal: &Modal) -> f64 {
    let scale = if modal.inches { 25.4 } else { 1.0 };
    modal
        .feed
        .filter(|f| f.is_finite() && *f > 0.0)
        .map_or(JogStep::Ten.feed().0, |f| f * scale)
}

/// The lines of a spindle restart: the tool leaves the material straight up first. `M5`, `M9`,
/// the fixed modes; `G53 G0 Z<safe_z>` alone in its block (machine coordinates); the travel in X
/// and Y at that height; the coolant; `S` with `M3`/`M4`; `G4 P<spin-up>`; the descent to the
/// line's Z at the job's feed (`G1`, never rapid); then the rebuilt state. The spindle is
/// switched on above the material and the cut starts only after the dwell (`specs/0118` 38,
/// Frage zgx8 A). Not yet tried on a machine.
pub(crate) fn mill_entry(modal: &Modal, safe_z: Millimetres) -> Vec<String> {
    let mut lines = head(modal);
    lines.push(format!("G53 G0 Z{}", coordinate(safe_z.0)));
    lines.push(travel(modal));
    lines.extend(coolant(modal));
    lines.push(spindle(modal));
    if modal.spindle != Spindle::Off {
        let seconds = modal.spin_up.unwrap_or(SPIN_UP_SECONDS);
        lines.push(format!("G4 P{}", short(seconds)));
    }
    if let Some(z) = modal.position[2] {
        lines.push(format!(
            "G1 Z{} F{}",
            coordinate(z),
            short(descent_feed(modal))
        ));
    }
    lines.extend(state(modal));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modal::{Unrebuildable, before};
    use std::fmt::Write as _;

    fn moves_text(n: u32) -> String {
        (0..n).fold("G21\nG90\nM4 S0\n".to_owned(), |mut text, i| {
            let _ = writeln!(text, "G1 X{i} Y0 F600 S500");
            text
        })
    }

    #[test]
    fn restart_line_table() {
        // Lines 1 to 3 hold no motion; 4 to 43 are 40 moves.
        let text = moves_text(40);
        // (acked, run_from, blocks) -> line
        let table = [
            (43, 1, 15, 29),
            (43, 1, 16, 28),
            (20, 1, 15, 6),
            (18, 1, 15, 4),
            (17, 1, 15, 1),
            (10, 1, 16, 1),
            (0, 1, 16, 1),
            (43, 35, 16, 35),
            (43, 30, 15, 30),
            (43, 29, 15, 29),
            (20, 25, 16, 25),
            (43, 1, 1, 43),
        ];
        for (acked, run_from, blocks, line) in table {
            assert_eq!(
                restart_line(&text, acked, run_from, blocks),
                line,
                "{acked} {run_from} {blocks}"
            );
        }
    }

    #[test]
    fn an_arc_counts_one_and_lines_without_axes_count_none() {
        let text = "G0 X0 Y0\nG2 X10 Y0 I5 J0 F600\nS200\n; note\nM8\nG1 Y5\nG1 X1\n";
        assert_eq!(restart_line(text, 7, 1, 2), 6);
        assert_eq!(restart_line(text, 7, 1, 3), 2);
        assert_eq!(restart_line(text, 7, 1, 4), 1);
        assert_eq!(
            restart_line(text, 5, 1, 1),
            2,
            "S, comment and M8 are no moves"
        );
    }

    #[allow(clippy::unnecessary_wraps)] // the table's cells are options
    fn mm(v: [f64; 3]) -> Option<[Millimetres; 3]> {
        Some(v.map(Millimetres))
    }

    fn stop(offset: Option<[Millimetres; 3]>) -> StopPoint {
        StopPoint {
            machine_position: mm([-100.0, -100.0, 0.0]),
            work_offset: offset,
            run_from: 1,
            exact: true,
        }
    }

    #[test]
    fn position_table() {
        let zero = mm([0.0; 3]);
        let now = |homed, machine, offset| Now {
            homed,
            machine,
            offset,
            unbroken: false,
        };
        let here = mm([-50.0, -50.0, 0.0]);
        let table = [
            (Some(stop(zero)), now(true, here, zero), Ok(())),
            (Some(stop(zero)), now(false, here, zero), Err("Not homed")),
            (
                Some(stop(zero)),
                now(true, here, mm([0.005, -0.01, 0.0])),
                Ok(()),
            ),
            (
                Some(stop(zero)),
                now(true, here, mm([0.02, 0.0, 0.0])),
                Err("Work offset changed"),
            ),
            (
                Some(stop(zero)),
                now(false, here, mm([5.0, 0.0, 0.0])),
                Err("Work offset changed"),
            ),
            (
                Some(stop(zero)),
                now(true, None, zero),
                Err("No position from the machine"),
            ),
            (
                Some(stop(zero)),
                now(true, here, None),
                Err("No position from the machine"),
            ),
            (
                Some(stop(None)),
                now(true, here, zero),
                Err("No position from the machine"),
            ),
            (
                None,
                now(true, here, zero),
                Err("No position from the machine"),
            ),
        ];
        for (i, (stop, now, expected)) in table.into_iter().enumerate() {
            assert_eq!(position(stop.as_ref(), &now), expected, "row {i}");
        }
        // Frage 390 C: no break since a Stop and the head where it stopped also prove it.
        let stopped = Now {
            homed: false,
            machine: mm([-100.0, -100.005, 0.0]),
            offset: zero,
            unbroken: true,
        };
        assert_eq!(position(Some(&stop(zero)), &stopped), Ok(()));
        let moved = Now {
            machine: here,
            ..stopped
        };
        assert_eq!(position(Some(&stop(zero)), &moved), Err("Not homed"));
        let broken = Now {
            unbroken: false,
            ..stopped
        };
        assert_eq!(position(Some(&stop(zero)), &broken), Err("Not homed"));
    }

    #[test]
    fn numbers_are_written_plainly() {
        assert_eq!(coordinate(-0.0001), "0.000");
        assert_eq!(coordinate(12.3456), "12.346");
        assert_eq!(short(3000.0), "3000");
        assert_eq!(short(12.5), "12.5");
        assert_eq!(short(0.0), "0");
    }

    /// (case, restart line, work Z now)
    const GOLDEN: [(&str, u32, Option<f64>); 8] = [
        ("curvyo_m4", 10, Some(0.0)),
        ("curvyo_m3_air", 14, Some(0.0)),
        ("feed_and_s_change", 9, Some(0.0)),
        ("inch_g20", 7, Some(0.0)),
        ("z_up", 8, Some(-3.0)),
        ("z_down", 8, Some(0.0)),
        ("arc_g2", 7, Some(0.0)),
        ("home_first_line", 11, Some(0.0)),
    ];

    fn fixture(name: &str) -> String {
        let path = format!(
            "{}/tests/fixtures/restart/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    #[test]
    fn every_entry_matches_its_golden_file() {
        for (case, line, z_now) in GOLDEN {
            let text = fixture(&format!("{case}.gcode"));
            let modal = before(&text, line).unwrap_or_else(|e| panic!("{case}: {e:?}"));
            let entry = entry(&modal, z_now);
            let golden = fixture(&format!("{case}.entry"));
            assert_eq!(entry.join("\n") + "\n", golden, "{case}");
            // The laser stays off until the last line.
            for l in &entry[..entry.len() - 1] {
                assert!(!l.contains("M3") && !l.contains("M4"), "{case}: {l}");
                assert!(
                    l.split(' ').all(|w| !w.starts_with('S') || w == "S0"),
                    "{case}: {l}"
                );
            }
            assert_eq!(entry[..2], ["M5", "M9"], "{case}");
        }
    }

    #[test]
    fn refused_jobs_name_their_cause() {
        let table = [
            ("head_position_g91", 10, Unrebuildable::HeadPosition),
            ("unknown_g28", 8, Unrebuildable::Word("G28".into())),
            ("program_end_m2", 9, Unrebuildable::Word("M2".into())),
        ];
        for (case, line, cause) in table {
            let text = fixture(&format!("{case}.gcode"));
            assert_eq!(before(&text, line), Err(cause), "{case}");
        }
    }

    fn mill_modal(text: &str, line: u32) -> Modal {
        before(text, line).unwrap()
    }

    const MILL: &str =
        "G21\nG90\nM3 S12000\nG4 P2\nG0 X10 Y5 Z5\nG1 Z-2 F300\nG1 X20 Y5 F800\nG1 X30\n";

    /// The value of a word in an entry line.
    fn word(line: &str, letter: char) -> Option<f64> {
        line.split(' ')
            .find_map(|w| w.strip_prefix(letter))
            .and_then(|v| v.parse().ok())
    }

    #[test]
    fn a_mill_entry_retracts_first_in_a_block_of_nothing_but_z() {
        let lines = mill_entry(&mill_modal(MILL, 8), Millimetres(-1.5));
        assert_eq!(lines[..3], ["M5", "M9", "G21 G90 G17 G94"]);
        assert_eq!(lines[3], "G53 G0 Z-1.500");
        assert!(
            crate::gcode_line::prepare(&lines.join("\n")).is_ok(),
            "the streamer takes every line"
        );
        assert!(
            lines[3]
                .split(' ')
                .all(|w| !w.starts_with(['X', 'Y', 'S', 'F']))
        );
    }

    #[test]
    fn a_mill_entry_travels_in_x_and_y_only_at_the_safe_height() {
        let lines = mill_entry(&mill_modal(MILL, 8), Millimetres(0.0));
        let retract = lines.iter().position(|l| l.starts_with("G53")).unwrap();
        let descent = lines.iter().position(|l| l.starts_with("G1 Z")).unwrap();
        for (i, l) in lines.iter().enumerate() {
            if l.starts_with("G1 X") {
                assert!(i > retract && i < descent, "{l}");
                assert_eq!(word(l, 'Z'), None, "no Z in the travel: {l}");
            }
        }
        // Nothing between the retract and the descent writes a Z.
        assert!(
            lines[retract + 1..descent]
                .iter()
                .all(|l| word(l, 'Z').is_none())
        );
    }

    #[test]
    fn the_spindle_is_on_before_the_descent_with_the_text_s_dwell_between() {
        let lines = mill_entry(&mill_modal(MILL, 8), Millimetres(0.0));
        let on = lines.iter().position(|l| l == "S12000 M3").unwrap();
        let descent = lines.iter().position(|l| l.starts_with("G1 Z")).unwrap();
        assert_eq!(lines[on + 1], "G4 P2", "the text's own dwell");
        assert_eq!(descent, on + 2);
    }

    #[test]
    fn without_a_dwell_in_the_text_the_default_spin_up_is_used() {
        let text = "G21\nG90\nM4 S9000\nG0 X1 Y1 Z3\nG1 Z-1 F200\nG1 X5\n";
        let lines = mill_entry(&mill_modal(text, 6), Millimetres(0.0));
        assert!(lines.contains(&"S9000 M4".to_owned()));
        assert!(lines.contains(&format!("G4 P{}", short(SPIN_UP_SECONDS))));
    }

    #[test]
    fn the_descent_is_a_feed_move_at_the_jobs_feed_never_rapid() {
        let lines = mill_entry(&mill_modal(MILL, 8), Millimetres(0.0));
        assert!(lines.contains(&"G1 Z-2.000 F800".to_owned()));
        assert!(
            lines
                .iter()
                .all(|l| !l.starts_with("G0") || l.starts_with("G53 G0"))
        );
        let inch = "G20\nM3 S1\nG0 X1 Y1\nG1 Z-0.1 F10\nG1 X2\n";
        let lines = mill_entry(&mill_modal(inch, 5), Millimetres(0.0));
        assert!(lines.contains(&"G1 Z-2.540 F254".to_owned()), "{lines:?}");
        let jog = mill_entry(
            &mill_modal("G0 X1 Y1\nG1 Z-1\nG1 X2\n", 3),
            Millimetres(0.0),
        );
        assert!(jog.contains(&"G1 Z-1.000 F3000".to_owned()), "{jog:?}");
    }

    #[test]
    fn a_spindle_that_was_off_gets_no_dwell() {
        let lines = mill_entry(&mill_modal("M5\nG0 X1 Y1 Z3\nG1 X2\n", 3), Millimetres(0.0));
        assert!(lines.iter().all(|l| !l.starts_with("G4")));
    }
}
