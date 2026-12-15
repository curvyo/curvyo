//! The `$J=` lines and the jog cancel of GRBL, from the press to Idle (`specs/0118` adrs J6):
//! the laser is guaranteed off before the first move, a step is one clamped line, a hold is a
//! row of short increments that never queue more than a quarter of a second of motion, and the
//! cancel (`0x85`) is repeated until GRBL stands with nothing left in its buffer. A state outside
//! the jog, or an Idle short of the answered motion (a feed hold from elsewhere), ends it at once
//! (`specs/3q0n` S4-C7).

mod answer;
mod write;

use std::collections::VecDeque;
use std::time::Duration;

use curvyo_connector_core::{
    ControllerCommand, EDGE, Event, JogAxis, JogDirection, JogTally, Millimetres, TravelBox, clamp,
    stopped_short,
};

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::reply::Report;
use crate::grbl::texts;

/// GRBL's real-time jog cancel.
pub const JOG_CANCEL: u8 = 0x85;
/// How long a cancel may take before the stop of G12 ends the jog.
pub const CANCEL_LIMIT: Duration = Duration::from_secs(2);
/// The most motion a hold has queued: a connector that dies stops the head within it.
pub const HOLD_AHEAD: Duration = Duration::from_millis(250);
/// The motion of one hold increment.
pub const HOLD_SLICE: Duration = Duration::from_millis(100);
/// How far from its target a go to point may end and still count as there.
const GO_TO_REACHED_MM: f64 = 0.05;
/// What the laser guarantee writes before the first move.
const LASER_OFF: &[u8] = b"M5\nM9\n";

/// The axis, way and feed of a held jog.
#[derive(Debug, Clone, Copy)]
struct Held {
    axis: JogAxis,
    direction: JogDirection,
    feed: f64,
}

/// The jog GRBL runs for the job machine.
#[derive(Debug, Clone)]
pub struct Jog {
    hold: Option<Held>,
    /// Where the last written line ends, machine X, Y and Z, when the position is known.
    pub(super) planned: Option<[f64; 3]>,
    /// When the motion written so far ends, by the nominal feed.
    pub(super) busy_until: Duration,
    /// When the cancel went out.
    cancelling: Option<Duration>,
    /// The stop of G12 was started because the cancel did not settle.
    escalated: bool,
    /// The sentence of a line GRBL refused; reported when the head stands.
    failure: Option<String>,
    /// The report count when GRBL last answered a `$J=` line: the end needs a later report.
    answered_at: Option<u64>,
    /// The controller has been homed since it was identified, as the machine said.
    homed: bool,
    /// The motion per axis of each written line GRBL has not answered yet, in order.
    pub(super) unanswered: VecDeque<[f64; 3]>,
    /// Where the reports put the head when the jog began, in their frame.
    start: Option<[f64; 3]>,
    /// The summed motion per axis of the lines GRBL answered `ok`, as written.
    answered_move: [f64; 3],
    /// How many lines GRBL answered `ok`.
    answered_lines: u32,
    /// The job machine was told the jog ended; the cancel goes on until GRBL stands.
    told: bool,
    /// The last report count asked for before the cancel went out: a `Jog` up to it is no
    /// reason to repeat the cancel.
    asked_before_cancel: u64,
    /// The go to point's target in work coordinates: an end away from it is a failure, so no
    /// pulse fires where the head stopped (S4-C7).
    target: Option<[f64; 2]>,
    /// The legs of a path that are not written yet, in order (`specs/3q0n` slice 4c).
    pub(super) legs: VecDeque<curvyo_connector_core::Leg>,
    /// The machine target of a path's last written leg and the axes it moves; `Some` makes the
    /// run a path, one leg at a time, each after a report shows the last one ended.
    pub(super) leg_end: Option<([f64; 3], [bool; 3])>,
}

impl Jog {
    /// Whether no cancel has been given.
    pub(super) fn cancelling_is_none(&self) -> bool {
        self.cancelling.is_none()
    }

    pub(super) fn new(homed: bool, start: Option<[f64; 3]>) -> Self {
        Self {
            hold: None,
            planned: None,
            busy_until: Duration::ZERO,
            cancelling: None,
            escalated: false,
            failure: None,
            answered_at: None,
            homed,
            unanswered: VecDeque::new(),
            start,
            answered_move: [0.0; 3],
            answered_lines: 0,
            told: false,
            asked_before_cancel: 0,
            target: None,
            legs: VecDeque::new(),
            leg_end: None,
        }
    }

    /// Whether the cancel was sent and the job machine was not told yet.
    pub(super) fn told(&self) -> bool {
        self.told
    }

    /// Whether a report counted as `reports` was read after GRBL's last answer to a line.
    pub(super) fn answered_before(&self, reports: u64) -> bool {
        self.answered_at.is_some_and(|n| reports > n)
    }

    /// The answered motion against the reports' motion since the run began, with the head now
    /// at `now` in the reports' frame and `step` the motor step lengths.
    pub(super) fn tally(&self, now: Option<[f64; 3]>, step: [Option<f64>; 3]) -> Option<JogTally> {
        let (start, now) = (self.start?, now?);
        Some(JogTally {
            answered: self.answered_move.map(Millimetres),
            moved: [0, 1, 2].map(|i| Millimetres(now[i] - start[i])),
            step: step.map(|s| s.map(Millimetres)),
            lines: self.answered_lines,
        })
    }
}
