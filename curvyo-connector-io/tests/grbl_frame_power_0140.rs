//! `specs/0140` slice 3b against the GRBL simulator (criteria 2 and 3; ADR zc4t decision 4):
//! a powered frame, once or looped, never sets `S` above `floor($30 × 50 / 1000)`, lights the
//! laser only after the approach move, is refused with laser mode off, and every end (the
//! frame's own, Stop, Pause, a late keep-alive) leaves `M5` as the last spindle word. Time is
//! stepped.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use common::grbl_bench::Bench;
use common::grbl_sim::{SimConfig, Spindle};
use curvyo_connector_core::{Event, Message, RejectReason, State};

/// The approach to (-20, -20) is dark; the box after the `M4` runs at `S50`, 5 % of `$30=1000`.
const LIT: &str = "; Curvyo frame: a\nG21\nG90\nG17\nM5\nM9\nG1 X-20.000 Y-20.000 F3000 S0\nM4\nG1 X-60.000 Y-20.000 F3000 S50\nG1 X-60.000 Y-40.000 F3000 S50\nG1 X-20.000 Y-40.000 F3000 S50\nG1 X-20.000 Y-20.000 F3000 S50\nM5\n";
const HOT: &str = "; Curvyo frame: a\nG21\nG90\nG17\nM5\nM9\nG1 X-20.000 Y-20.000 F3000 S0\nM4\nG1 X-60.000 Y-20.000 F3000 S51\nM5\n";

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        steps_per_motion: 30,
        ..SimConfig::default()
    }
}

/// The highest `S` in `lines`.
fn highest_s(lines: &[String]) -> f64 {
    lines
        .iter()
        .filter_map(|l| {
            let upper = l.to_ascii_uppercase();
            let at = upper.find('S')?;
            upper[at + 1..]
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect::<String>()
                .parse::<f64>()
                .ok()
        })
        .fold(0.0, f64::max)
}

fn last_spindle_word(lines: &[String]) -> Option<String> {
    lines
        .iter()
        .rev()
        .find(|l| l.contains("M3") || l.contains("M4") || l.contains("M5"))
        .cloned()
}

fn rejected(bench: &Bench) -> Option<RejectReason> {
    bench.answers.iter().rev().find_map(|m| match m {
        Message::JobRejected { reason, .. } => Some(*reason),
        _ => None,
    })
}

/// Steps `n` times with a clock and a keep-alive of `id`; the first position the laser lit at.
fn run_kept(bench: &mut Bench, id: uuid::Uuid, n: usize) -> Option<[f64; 2]> {
    let mut first_lit = None;
    for _ in 0..n {
        bench.step();
        let at = bench.at;
        bench.apply(Event::Clock(at));
        bench.app(Message::FrameKeep { job_id: id });
        if bench.sim.laser_lit() && first_lit.is_none() {
            first_lit = Some([bench.sim.pos[0], bench.sim.pos[1]]);
        }
    }
    first_lit
}

#[test]
fn c2_a_powered_frame_lights_only_after_the_approach_and_never_above_the_cap() {
    let mut bench = Bench::connected(config());
    let mark = bench.sim.lines.len();
    let id = bench.frame(LIT);
    assert_eq!(rejected(&bench), None);
    assert_eq!(bench.state(), State::Framing);
    let lit_at = run_kept(&mut bench, id, 400);
    let lit_at = lit_at.unwrap_or_else(|| {
        panic!(
            "the laser lit: {:?} {:?} {:?} {:?}",
            bench.state(),
            bench.detail(),
            bench.sim.spindle,
            &bench.sim.lines[mark..]
        )
    });
    // The approach runs along x = y from (0, 0) to (-20, -20): the laser stays dark on it.
    assert!(
        lit_at[0] <= -19.999 && (lit_at[1] + 20.0).abs() < 0.001,
        "{lit_at:?}"
    );
    assert!(bench.run_until(|b| b.state() == State::Idle, 3_000));
    let lines = &bench.sim.lines[mark..];
    assert!(highest_s(lines) <= 50.0, "{lines:?}");
    assert!(highest_s(lines) > 0.0);
    assert!(!lines.iter().any(|l| l.contains("M3")), "{lines:?}");
    assert_eq!(last_spindle_word(lines).as_deref(), Some("M5"));
    assert_eq!(bench.sim.spindle, Spindle::Off);
}

#[test]
fn c2_above_the_cap_and_with_laser_mode_off_the_frame_is_refused_and_nothing_is_written() {
    let mut bench = Bench::connected(config());
    let mark = bench.sim.lines.len();
    bench.frame(HOT);
    assert_eq!(rejected(&bench), Some(RejectReason::FramePower));
    let mut off = Bench::connected(SimConfig {
        laser_mode: false,
        ..config()
    });
    let off_mark = off.sim.lines.len();
    off.frame(LIT);
    assert_eq!(rejected(&off), Some(RejectReason::FramePower));
    for _ in 0..50 {
        bench.step();
        off.step();
    }
    assert!(!bench.sim.lines[mark..].iter().any(|l| l.starts_with("G1")));
    assert!(
        !off.sim.lines[off_mark..]
            .iter()
            .any(|l| l.starts_with("G1"))
    );
}

#[test]
fn c2_a_looped_powered_frame_stays_under_the_cap_lap_after_lap() {
    let mut bench = Bench::connected(config());
    let mark = bench.sim.lines.len();
    let id = bench.frame_with(LIT, true, None);
    run_kept(&mut bench, id, 2_000);
    assert_eq!(bench.state(), State::Framing);
    let lines = &bench.sim.lines[mark..];
    let m4 = lines.iter().filter(|l| l.contains("M4")).count();
    assert!(m4 >= 2, "two laps at least: {m4}");
    assert!(highest_s(lines) <= 50.0);
    // Each lap's approach is written before its `M4`.
    let first_m4 = lines.iter().position(|l| l.contains("M4")).unwrap();
    assert!(
        lines[..first_m4]
            .iter()
            .any(|l| l.starts_with("G1X-20.000Y-20.000"))
    );
}

#[test]
fn c3_stop_pause_a_late_keep_alive_and_the_close_end_a_powered_frame_with_m5_last() {
    type End = &'static dyn Fn(&mut Bench);
    let ends: [End; 4] = [
        &|b| b.app(Message::Stop),
        &|b| b.app(Message::Pause),
        &|b| {
            for _ in 0..200 {
                b.step();
                let at = b.at;
                b.apply(Event::Clock(at));
            }
        },
        &|b| b.apply(Event::FrameLoopGone),
    ];
    for (n, end) in ends.iter().enumerate() {
        for looped in [false, true] {
            let mut bench = Bench::connected(config());
            let mark = bench.sim.lines.len();
            let id = bench.frame_with(LIT, looped, None);
            run_kept(&mut bench, id, 150);
            assert_eq!(bench.state(), State::Framing, "end {n}, looped {looped}");
            end(&mut bench);
            assert!(
                bench.run_until(|b| b.state() == State::Idle, 3_000),
                "end {n}, looped {looped}"
            );
            for _ in 0..50 {
                bench.step();
                assert!(!bench.sim.laser_lit(), "lit after end {n}, looped {looped}");
            }
            assert_eq!(bench.sim.spindle, Spindle::Off);
            let lines = &bench.sim.lines[mark..];
            assert_eq!(
                last_spindle_word(lines).as_deref(),
                Some("M5"),
                "end {n}, looped {looped}: {lines:?}"
            );
        }
    }
}
