//! The budget of `specs/0161-cnc-output` criterion 105 (b): the hold at a tool change's `M0` adds
//! at most 1 ms of thread CPU time per held line to the stream. A job of 100 changes runs on the
//! in-memory bench (controller, job machine and simulator), resumed at each hold, against the
//! same job with each `M0` a comment; the difference per hold is asserted in release builds,
//! printed in debug.
#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

mod common;
mod cpu_time;

use std::fmt::Write as _;
use std::time::Duration;

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{JobResult, Message, State};

const TIMED: bool = !cfg!(debug_assertions);
const HOLDS: u32 = 100;

/// A job of `HOLDS` tool changes; with `hold` false each `M0` is a comment line.
fn job(hold: bool) -> String {
    let change = if hold { "M0" } else { "(M0)" };
    let mut text = String::from("G21 G90 G17 G94\n");
    for n in 0..HOLDS {
        let _ = write!(
            text,
            "G0 Z5\nG0 X{n} Y10\nG1 Z-1 F300\nG1 X{n} Y20 F800\nG0 Z30\n(Tool change: T{n})\n{change}\n"
        );
    }
    text
}

/// The thread CPU time of the whole run of `text`, resumed at each hold, and the holds seen.
fn run(text: &str) -> (Duration, u32) {
    let mut bench = Bench::connected(SimConfig::default());
    let (holds, spent) = cpu_time::cpu_time_of(|| {
        bench.start(text);
        let mut holds = 0;
        loop {
            let done = |b: &Bench| matches!(b.state(), State::Paused | State::Done { .. });
            assert!(bench.run_until(done, 100_000));
            if bench.state() != State::Paused {
                break;
            }
            holds += 1;
            bench.app(Message::Resume { skip_addons: false });
        }
        holds
    });
    assert_eq!(
        bench.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    (spent, holds)
}

#[test]
fn c105_b_the_hold_adds_at_most_1_ms_per_held_line() {
    let (plain, none) = run(&job(false));
    assert_eq!(none, 0);
    let (held, holds) = run(&job(true));
    assert_eq!(holds, HOLDS);
    let per_hold = held.saturating_sub(plain) / HOLDS;
    eprintln!(
        "0161 105 b: {per_hold:?} per hold ({held:?} with, {plain:?} without; thread CPU, budget 1 ms)"
    );
    if TIMED {
        assert!(per_hold <= Duration::from_millis(1), "{per_hold:?}");
    }
}
