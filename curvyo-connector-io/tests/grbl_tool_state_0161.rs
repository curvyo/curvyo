//! A grblHAL job that reaches its `T<n> M6` stands in grblHAL's `Tool` state until a cycle start
//! (`specs/0161-cnc-output` criterion 99, the connector's tool-change hold on grblHAL): the job
//! machine shows the same hold as at an `M0` (Paused with the change words), Resume sends the
//! cycle start `~` and the job runs on, Stop resets at once. The simulator is the in-memory
//! bench's GRBL with grblHAL's tool state (`SimConfig::tool_state`); the real grblHAL's state
//! was seen through machine-simulations (matrix D1, 2026-12-27).
#![allow(clippy::unwrap_used)]

mod common;

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{JobResult, Message, State};

const JOB: &str = "G21 G90\nG0 Z5\nM5\nT2 M6\nM3 S1000\nG1 X1 F100\nG1 X2\nM5\n";

fn bench() -> Bench {
    Bench::connected(SimConfig {
        tool_state: true,
        ..SimConfig::default()
    })
}

fn tool_change(bench: &Bench) -> Option<String> {
    match bench.status() {
        Message::Status { tool_change, .. } => tool_change,
        _ => None,
    }
}

#[test]
fn the_tool_state_shows_as_the_tool_change_hold() {
    let mut bench = bench();
    bench.start(JOB);
    assert!(bench.run_until(|b| b.state() == State::Paused, 2_000));
    assert_eq!(tool_change(&bench).as_deref(), Some("Tool change: T2"));
    assert_eq!(bench.sim.state_word_for_test(), "Tool");
    bench.run_for(std::time::Duration::from_secs(1));
    assert_eq!(bench.state(), State::Paused, "it stays until Resume");
}

#[test]
fn resume_sends_the_cycle_start_and_the_job_completes() {
    let mut bench = bench();
    bench.start(JOB);
    assert!(bench.run_until(|b| b.state() == State::Paused, 2_000));
    bench.app(Message::Resume { skip_addons: false });
    assert!(bench.run_until(|b| matches!(b.state(), State::Done { .. }), 4_000));
    assert_eq!(
        bench.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    assert!(bench.sim.log.contains(&b'~'), "a cycle start went out");
    assert!(bench.sim.faults.is_empty(), "{:?}", bench.sim.faults);
}

#[test]
fn stop_from_the_tool_state_ends_the_job_at_once() {
    let mut bench = bench();
    bench.start(JOB);
    assert!(bench.run_until(|b| b.state() == State::Paused, 2_000));
    let before = bench.at;
    bench.app(Message::Stop);
    assert!(bench.run_until(|b| matches!(b.state(), State::Done { .. }), 2_000));
    assert_eq!(
        bench.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );
    assert!(
        bench.at.saturating_sub(before) < std::time::Duration::from_secs(1),
        "no wait for a Hold:0 that grblHAL never reports in this state"
    );
}
