//! The virtual Smoothie against S3j-C9: the moves it ran equal the job's moves in order, `!!`,
//! `M999`, `abort`, Ctrl-X, `M600`, the error line and the config console.

use super::*;
use crate::gcode_line::strip;
use crate::virtual_grbl::{Action, Modal, arc_segments, parse_line};

const TWO_PARTS: &str =
    include_str!("../../tests/fixtures/smoothie_jobs/cnc_smoothie_two_parts.gcode");
const TOOL_CHANGE: &str =
    include_str!("../../tests/fixtures/smoothie_jobs/cnc_smoothie_tool_change.gcode");
const CONFIG: &str = "# Smoothie\nalpha_steps_per_mm 80   # X\nplanner_queue_size 32\n";

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// One line in, run until it is answered; the output.
fn ask(s: &mut VirtualSmoothie, line: &str) -> String {
    s.receive(format!("{line}\n").as_bytes());
    let mut out = String::new();
    for _ in 0..100_000 {
        out += &text(&s.advance(0.01));
        if out.contains("ok") || out.contains("error") || out.contains("!!") {
            break;
        }
    }
    out
}

/// The job lines a sender streams: no blank or comment-only line.
fn job_lines(job: &str) -> Vec<String> {
    job.lines().map(strip).filter(|l| !l.is_empty()).collect()
}

/// Streams `lines` one at a time as the Smoothie link does; runs the machine out.
fn stream(s: &mut VirtualSmoothie, lines: &[String]) {
    for line in lines {
        let answer = ask(s, line);
        assert!(answer.contains("ok"), "{line}: {answer}");
    }
    for _ in 0..1_000_000 {
        s.advance(0.05);
        if !s.moving() {
            break;
        }
    }
}

/// The points the job's lines move through, read independently with the virtual GRBL's parse.
fn expected_points(lines: &[String]) -> Vec<[f64; 3]> {
    let mut modal = Modal::default();
    let mut at = [0.0; 3];
    let mut points = Vec::new();
    for line in lines {
        if line.starts_with("G4") || line == "M600" {
            continue;
        }
        let actions = parse_line(&line.to_ascii_uppercase(), &mut modal, at).expect("parses");
        for action in actions {
            let chain = match action {
                Action::Move { target, .. } => vec![target],
                Action::Arc {
                    target,
                    offset,
                    radius,
                    clockwise,
                    ..
                } => arc_segments(at, target, offset, radius, clockwise, 0.002),
                _ => continue,
            };
            for p in chain {
                if (0..3)
                    .map(|i| (p[i] - at[i]) * (p[i] - at[i]))
                    .sum::<f64>()
                    .sqrt()
                    >= 1e-3
                {
                    points.push(p);
                }
                at = p;
            }
        }
    }
    points
}

#[test]
fn s3j_c9_the_moves_it_ran_equal_the_jobs_moves_in_order() {
    let lines = job_lines(TWO_PARTS);
    let mut s = VirtualSmoothie::new(CONFIG);
    stream(&mut s, &lines);
    let ran: Vec<[f64; 3]> = s.executed.iter().map(|e| e.target).collect();
    let want = expected_points(&lines);
    assert!(want.len() > 10);
    assert_eq!(ran.len(), want.len());
    for (got, want) in ran.iter().zip(&want) {
        assert!(
            (0..3).all(|i| (got[i] - want[i]).abs() < 1e-9),
            "{got:?} {want:?}"
        );
    }
    assert!(s.executed.windows(2).all(|w| w[0].at <= w[1].at));
    assert!(s.executed.iter().any(|e| e.spindle_on));
}

#[test]
fn s3j_c9_the_queue_takes_32_blocks_and_answers_ok_once_queued() {
    let mut s = VirtualSmoothie::new(CONFIG);
    for i in 1..=40 {
        s.receive(format!("G1 X{i} F60\n").as_bytes());
    }
    let out = text(&s.advance(0.0));
    assert_eq!(out.matches("ok").count(), PLANNER_BLOCKS, "{out}");
    let out = text(&s.advance(5.0));
    assert!(out.matches("ok").count() >= 4, "{out}");
}

#[test]
fn s3j_c9_status_reports_idle_run_and_the_position() {
    let mut s = VirtualSmoothie::new(CONFIG);
    s.receive(b"?");
    assert!(text(&s.take_output()).starts_with("<Idle|MPos:0.0000,0.0000,0.0000|"));
    s.receive(b"G1 X50 F300\n");
    s.advance(0.1);
    s.receive(b"?");
    assert!(text(&s.take_output()).starts_with("<Run|"));
}

#[test]
fn s3j_c9_ctrl_x_halts_with_double_bang_and_m999_clears_it_but_the_position_is_lost() {
    let mut s = VirtualSmoothie::new(CONFIG);
    s.receive(b"G1 X100 F600\n");
    s.advance(1.0);
    s.receive(&[0x18]);
    assert!(s.halted() && !s.position_known());
    assert_eq!(ask(&mut s, "G1 X5 F600"), "!!\r\n");
    s.receive(b"?");
    assert!(text(&s.take_output()).starts_with("<Alarm|"));
    assert_eq!(ask(&mut s, "M999"), "ok\r\n");
    assert!(!s.halted() && !s.position_known());
    assert_eq!(ask(&mut s, "G1 X5 F600"), "ok\r\n");
}

#[test]
fn s3j_c9_m112_halts_like_ctrl_x() {
    let mut s = VirtualSmoothie::new(CONFIG);
    assert_eq!(ask(&mut s, "M112"), "ok\r\n");
    assert!(s.halted() && !s.position_known());
    assert_eq!(ask(&mut s, "G0 X1"), "!!\r\n");
}

#[test]
fn s3j_c9_abort_empties_the_queue_and_keeps_the_position() {
    let mut s = VirtualSmoothie::new(CONFIG);
    s.receive(b"G1 X100 F600\nG1 X200 F600\n");
    s.advance(1.0);
    let at = s.position();
    assert!(at[0] > 0.0 && at[0] < 100.0);
    assert_eq!(ask(&mut s, "abort"), "ok\r\n");
    assert!(!s.halted() && s.position_known() && !s.moving());
    assert_eq!(s.position(), at);
    assert_eq!(ask(&mut s, "G1 X10 F600"), "ok\r\n");
}

#[test]
fn s3j_c9_m600_waits_for_the_queue_and_holds_until_m601() {
    let lines = job_lines(TOOL_CHANGE);
    let at = lines.iter().position(|l| l == "M600").expect("M600");
    let mut s = VirtualSmoothie::new(CONFIG);
    stream(&mut s, &lines[..at]);
    let before = s.executed.len();
    s.receive(b"M600\nG0 X-40\n");
    s.advance(0.5);
    assert!(s.suspended());
    s.receive(b"?");
    assert!(text(&s.take_output()).contains("<Hold|"));
    s.advance(5.0);
    assert_eq!(s.executed.len(), before, "nothing runs while suspended");
    s.receive(b"M601\n");
    let mut out = text(&s.advance(0.0));
    for _ in 0..1000 {
        out += &text(&s.advance(1.0));
    }
    assert!(!s.suspended() && out.contains("ok"), "{out}");
    assert!(s.executed.len() > before);
}

#[test]
fn s3j_c9_g4_s_is_seconds_and_g4_p_milliseconds() {
    let mut s = VirtualSmoothie::new(CONFIG);
    assert_eq!(ask(&mut s, "G4 S3"), "ok\r\n");
    s.advance(5.0);
    assert!((s.busy_time().get() - 3.0).abs() < 1e-9);
    ask(&mut s, "G4 P500");
    s.advance(5.0);
    assert!((s.busy_time().get() - 3.5).abs() < 1e-9);
}

#[test]
fn s3j_c9_the_scripted_error_line_answers_error_and_runs_nothing() {
    let mut s = VirtualSmoothie::new(CONFIG);
    s.script_error_at_line(2);
    assert_eq!(ask(&mut s, "G0 X1"), "ok\r\n");
    assert!(ask(&mut s, "G0 X2").starts_with("error"));
    assert_eq!(ask(&mut s, "G0 X3"), "ok\r\n");
    for _ in 0..100 {
        s.advance(1.0);
    }
    let xs: Vec<f64> = s.executed.iter().map(|e| e.target[0]).collect();
    assert_eq!(xs, [1.0, 3.0]);
}

#[test]
fn s3j_c9_the_console_reads_and_writes_the_config() {
    let mut s = VirtualSmoothie::new(CONFIG);
    let cat = ask(&mut s, "cat /sd/config");
    assert!(
        cat.starts_with("# Smoothie\n") && cat.ends_with("ok\r\n"),
        "{cat}"
    );
    assert!(ask(&mut s, "config-get sd alpha_steps_per_mm").contains("is set to 80\r\n"));
    assert!(ask(&mut s, "config-set sd alpha_steps_per_mm 100").ends_with("ok\r\n"));
    assert!(ask(&mut s, "config-get sd alpha_steps_per_mm").contains("is set to 100\r\n"));
    assert!(s.config().contains("alpha_steps_per_mm 100   # X\n"));
    ask(&mut s, "config-set sd new_key 7");
    assert!(s.config().ends_with("new_key 7\n"));
    assert!(ask(&mut s, "cat /sd/other").starts_with("error"));
}

#[test]
fn s3j_c9_an_unknown_word_is_refused_by_name() {
    let mut s = VirtualSmoothie::new(CONFIG);
    assert!(ask(&mut s, "G81 X1").starts_with("error:Unsupported command G81"));
}

// ---- slice 4 (S4-C12): the laser words ----

const LASER_GOLDEN: &str =
    include_str!("../../tests/fixtures/canonical/raster_grey_m4.laser-smoothie.s255.gcode");

/// What the golden asks the beam to do, read from its text alone: each `G1` with an `S` above
/// zero is a burn to its X and Y at that fraction; `G0` and an `S0` stretch are dark.
fn golden_burns(text: &str) -> Vec<([f64; 2], f64)> {
    let word = |line: &str, letter: char| {
        line.split_whitespace()
            .find_map(|w| w.strip_prefix(letter))
            .and_then(|v| v.parse::<f64>().ok())
    };
    let mut power = 0.0;
    let mut burns = Vec::new();
    for line in text.lines().filter(|l| l.starts_with("G1")) {
        power = word(line, 'S').unwrap_or(power);
        if power > 0.0 {
            burns.push(([word(line, 'X').unwrap(), word(line, 'Y').unwrap()], power));
        }
    }
    burns
}

#[test]
fn s4_c12_the_burns_it_ran_equal_the_laser_jobs_burns_in_order() {
    let lines = job_lines(LASER_GOLDEN);
    let want = golden_burns(LASER_GOLDEN);
    assert_eq!(want.len(), 4);
    let mut s = VirtualSmoothie::new(CONFIG);
    stream(&mut s, &lines);
    let ran: Vec<([f64; 2], f64)> = s
        .burns()
        .iter()
        .map(|b| ([b.target[0], b.target[1]], b.power))
        .collect();
    assert_eq!(ran, want);
    assert!(s.executed.iter().all(|e| !e.spindle_on));
    assert_eq!(
        s.burn_log(),
        [
            "burn to X1.000 Y0.000 at S0.500",
            "burn to X2.000 Y0.000 at S0.502",
            "burn to X3.000 Y0.000 at S0.001",
            "burn to X5.000 Y0.000 at S1.000",
        ]
    );
}

#[test]
fn s4_c12_a_power_word_does_not_wait_for_the_queue_but_a_spindle_job_still_does() {
    let mut s = VirtualSmoothie::new(CONFIG);
    s.receive(b"G1 X100 F60 S0.5\nG1 X200 S0.25\n");
    let out = text(&s.advance(0.0));
    assert_eq!(out.matches("ok").count(), 2, "both queued at once: {out}");
    // an `M3` still waits for the moves before it
    s.receive(b"M3 S100\n");
    assert!(!text(&s.advance(0.0)).contains("ok"));
}

#[test]
fn s4_c12_a_spindle_move_is_no_burn_and_a_rapid_with_power_is_dark() {
    let mut s = VirtualSmoothie::new(CONFIG);
    stream(
        &mut s,
        &[
            "M3 S12000".to_owned(),
            "G1 X5 F600".to_owned(),
            "M5".to_owned(),
            "G0 X9 S0.7".to_owned(),
        ],
    );
    assert!(s.burns().is_empty(), "{:?}", s.burns());
}

#[test]
fn s4_c12_an_error_line_in_a_laser_job_runs_nothing_from_it_on() {
    let lines = job_lines(LASER_GOLDEN);
    let mut s = VirtualSmoothie::new(CONFIG);
    // the line of the third burn: G21 G90 G17 G0 G1 G1 G1 -> line 7 is `G1 X3`
    s.script_error_at_line(7);
    for (i, line) in lines.iter().enumerate() {
        let answer = ask(&mut s, line);
        assert_eq!(answer.starts_with("error"), i == 6, "{line}: {answer}");
    }
    for _ in 0..100 {
        s.advance(1.0);
    }
    let xs: Vec<f64> = s.burns().iter().map(|b| b.target[0]).collect();
    assert_eq!(xs, [1.0, 2.0, 5.0]);
}
