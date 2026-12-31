//! `specs/0140` slice 3a against the GRBL simulator (ADR zc4t decision 5; criteria 1 to 4 at
//! frame power 0 %): a looped frame appends each lap when the last line is written, so GRBL
//! never stands `Idle` between laps; no line of a looped stream lights the laser; a replacement
//! runs from the next lap; a lap outside the travel repeats the last good one; Stop, a late
//! keep-alive and the release leave `M5` as the last spindle word. Time is stepped.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use std::time::Duration;

use common::grbl_bench::Bench;
use common::grbl_sim::{SimConfig, Spindle};
use curvyo_connector_core::{Event, Message, State};

const FRAME: &str = "; Curvyo frame: a\nG21\nG90\nG17\nM5\nM9\nG1 X-20.000 Y-20.000 F3000 S0\nG1 X-60.000 Y-20.000 F3000 S0\nG1 X-60.000 Y-40.000 F3000 S0\nG1 X-20.000 Y-40.000 F3000 S0\nG1 X-20.000 Y-20.000 F3000 S0\n";
const MOVED: &str = "; Curvyo frame: a\nG21\nG90\nG17\nM5\nM9\nG1 X-21.000 Y-20.000 F3000 S0\nG1 X-61.000 Y-20.000 F3000 S0\nG1 X-61.000 Y-40.000 F3000 S0\nG1 X-21.000 Y-40.000 F3000 S0\nG1 X-21.000 Y-20.000 F3000 S0\n";

/// Motions slower than the parsing of a lap's five header lines, as a real GRBL plans the next
/// lap's moves long before the last move ends (the simulator parses one line a step).
fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        steps_per_motion: 30,
        ..SimConfig::default()
    }
}

fn homed() -> Bench {
    let mut bench = Bench::connected(SimConfig {
        homing_lock: true,
        homing_steps: 20,
        travel: [400.0, 300.0],
        ..config()
    });
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.run_for(Duration::from_millis(300));
    bench
}

/// Steps `n` times with a keep-alive and a clock every step, asserting at every step that the
/// laser is dark and that GRBL, once it moved, never stood `Idle` while the loop runs.
fn keep_looping(bench: &mut Bench, id: uuid::Uuid, n: usize) {
    let mut moved = false;
    for _ in 0..n {
        bench.step();
        let at = bench.at;
        bench.apply(Event::Clock(at));
        bench.app(Message::FrameKeep { job_id: id });
        assert!(
            !bench.sim.laser_lit(),
            "the laser lit during a looped frame"
        );
        let word = bench.sim.state_word_for_test();
        moved |= word == "Run";
        if moved && bench.state() == State::Framing {
            assert_ne!(word, "Idle", "a pause between laps");
        }
    }
}

fn moves(lines: &[String]) -> Vec<&String> {
    lines.iter().filter(|l| l.starts_with("G1X")).collect()
}

/// No line can light the laser: no `M3`, no `M4`, every `S` is `S0` (criterion 2 at 0 %).
fn assert_dark(lines: &[String]) {
    for line in lines {
        let upper = line.to_ascii_uppercase();
        assert!(!upper.contains("M3") && !upper.contains("M4"), "{line}");
        if let Some(at) = upper.find('S') {
            let value: String = upper[at + 1..]
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            assert!(value.parse::<f64>().unwrap_or(0.0) == 0.0, "{line}");
        }
    }
}

/// One way to end a running loop.
type End = &'static dyn Fn(&mut Bench, uuid::Uuid);

fn last_spindle_word(lines: &[String]) -> Option<String> {
    lines
        .iter()
        .rev()
        .find(|l| l.contains("M3") || l.contains("M4") || l.contains("M5"))
        .cloned()
}

#[test]
fn c1_c2_a_looped_frame_runs_lap_after_lap_without_idle_and_every_line_dark() {
    let mut bench = Bench::connected(config());
    let mark = bench.sim.lines.len();
    let id = bench.frame_with(FRAME, true, None);
    assert_eq!(bench.state(), State::Framing);
    let pushed = bench.pushed.len();
    // Every step: the job machine stays Framing (no `JobFinished` between laps), and GRBL,
    // once it runs, never reports Idle.
    let mut ran = false;
    for step in 0..3_000 {
        bench.step();
        let at = bench.at;
        bench.apply(Event::Clock(at));
        bench.app(Message::FrameKeep { job_id: id });
        assert_eq!(bench.state(), State::Framing, "step {step}: the loop ended");
        let word = bench.sim.state_word_for_test();
        ran |= word == "Run";
        assert!(
            !ran || word != "Idle",
            "step {step}: GRBL idle between laps"
        );
    }
    assert!(ran, "GRBL ran the frame");
    assert!(
        bench.pushed[pushed..].iter().all(|p| matches!(
            &p.status,
            Message::Status {
                state: State::Framing,
                ..
            }
        )),
        "every status of the loop is Framing"
    );
    let lines = &bench.sim.lines[mark..];
    assert!(
        moves(lines).len() >= 15,
        "three laps at least: {}",
        moves(lines).len()
    );
    assert_dark(lines);
    assert_eq!(bench.sim.faults, Vec::<String>::new());
}

#[test]
fn c4_a_replacement_runs_from_the_next_lap_and_the_head_never_stops() {
    let mut bench = Bench::connected(config());
    let id = bench.frame_with(FRAME, true, None);
    keep_looping(&mut bench, id, 200);
    let mark = bench.sim.lines.len();
    bench.frame_with(MOVED, false, Some(id));
    keep_looping(&mut bench, id, 2_000);
    assert_eq!(bench.state(), State::Framing);
    let lines = &bench.sim.lines[mark..];
    assert!(
        lines.iter().any(|l| l.starts_with("G1X-61.000")),
        "{lines:?}"
    );
    // From the first moved line on, only the replacement runs.
    let first = lines.iter().position(|l| l.contains("X-21.000")).unwrap();
    assert!(!lines[first..].iter().any(|l| l.contains("X-60.000")));
    assert_dark(lines);
}

#[test]
fn c4_a_lap_outside_the_travel_repeats_the_last_good_one_and_names_the_miss() {
    let mut bench = homed();
    let id = bench.frame_with(FRAME, true, None);
    keep_looping(&mut bench, id, 100);
    let mark = bench.sim.lines.len();
    bench.frame_with(
        "G21\nG90\nM5\nG1 X-450.000 Y-20.000 F3000 S0\nG1 X-20.000 Y-20.000 F3000 S0\n",
        false,
        Some(id),
    );
    keep_looping(&mut bench, id, 2_000);
    assert_eq!(bench.state(), State::Framing);
    assert_eq!(
        bench.detail().as_deref(),
        Some("Outside the travel by 50 mm")
    );
    let lines = &bench.sim.lines[mark..];
    assert!(!lines.iter().any(|l| l.contains("X-450")), "{lines:?}");
    assert!(
        lines.iter().any(|l| l.contains("X-60.000")),
        "the last good lap"
    );
}

#[test]
fn c3_stop_pause_and_a_late_keep_alive_stop_the_loop_with_m5_as_the_last_spindle_word() {
    let ends: [End; 3] = [
        &|b, _| b.app(Message::Stop),
        &|b, _| b.app(Message::Pause),
        &|b, _| {
            // No keep-alive for longer than the lease: the clock alone stops it.
            for _ in 0..200 {
                b.step();
                let at = b.at;
                b.apply(Event::Clock(at));
            }
        },
    ];
    for end in ends {
        let mut bench = Bench::connected(config());
        let mark = bench.sim.lines.len();
        let id = bench.frame_with(FRAME, true, None);
        keep_looping(&mut bench, id, 400);
        assert_eq!(bench.state(), State::Framing);
        end(&mut bench, id);
        assert!(bench.run_until(|b| b.state() == State::Idle, 3_000));
        assert_eq!(bench.sim.spindle, Spindle::Off);
        let lines = &bench.sim.lines[mark..];
        assert_eq!(last_spindle_word(lines).as_deref(), Some("M5"), "{lines:?}");
        assert!(bench.alarm().is_none());
        assert_dark(lines);
    }
}

#[test]
fn c1_after_the_release_the_lap_is_finished_and_the_frame_ends_where_it_began() {
    let mut bench = Bench::connected(config());
    let id = bench.frame_with(FRAME, true, None);
    keep_looping(&mut bench, id, 300);
    bench.app(Message::FrameLoopEnd { job_id: id });
    assert_eq!(
        bench.state(),
        State::Framing,
        "the lap is finished, not cut"
    );
    assert!(bench.run_until(|b| b.state() == State::Idle, 5_000));
    assert_eq!(bench.sim.rx_pos_for_tests(), [-20.0, -20.0]);
    assert_eq!(bench.sim.spindle, Spindle::Off);
    assert_eq!(bench.detail(), None);
}
