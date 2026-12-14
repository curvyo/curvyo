//! The `$J=` lines and the jog cancel of GRBL, from the press to Idle (`specs/0118` adrs J6):
//! the laser is guaranteed off before the first move, a step is one clamped line, a hold is a
//! row of short increments that never queue more than a quarter of a second of motion, and the
//! cancel (`0x85`) is repeated until GRBL stands with nothing left in its buffer. A state outside
//! the jog, or an Idle short of the answered motion (a feed hold from elsewhere), ends it at once
//! (`specs/3q0n` S4-C7).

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

impl GrblController {
    /// The jog commands of the job machine; events that follow at once are queued.
    pub(super) fn jog_command(&mut self, command: &ControllerCommand, at: Duration) {
        match *command {
            ControllerCommand::Jog {
                axis,
                direction,
                distance,
                feed,
                homed,
            } => self.jog_step(axis, direction, distance.0, (feed.0, homed), at),
            ControllerCommand::JogHold {
                axis,
                direction,
                feed,
                homed,
            } => self.jog_hold(axis, direction, (feed.0, homed), at),
            ControllerCommand::JogCancel => self.jog_cancel(at),
            _ => {}
        }
    }

    /// Whether another motion or a stop owns the link, so no jog may be written.
    pub(super) fn jog_blocked(&self) -> bool {
        self.stream_owns_link()
            || self.stop.is_some()
            || self.home_in_flight()
            || self.alarmed
            || self.pulse.is_some()
            || self.write.is_some()
    }

    pub(super) fn capped(&self, axis: JogAxis, feed: f64) -> f64 {
        let cap = self.settings.max_rate(axis).unwrap_or(f64::INFINITY);
        feed.min(cap).round().max(1.0)
    }

    fn jog_step(
        &mut self,
        axis: JogAxis,
        direction: JogDirection,
        distance: f64,
        (feed, homed): (f64, bool),
        at: Duration,
    ) {
        if self.jog_blocked() {
            self.events.push(Event::JogEnded);
            return;
        }
        let feed = self.capped(axis, feed);
        let start = self.sampled;
        let run = self.jog.get_or_insert_with(|| Jog::new(homed, start));
        if run.cancelling.is_some() {
            // The machine takes no press while its own cancel runs, so this one came after a
            // jog the controller ended itself: nothing moves.
            self.events.push(Event::JogEnded);
            return;
        }
        run.homed = homed;
        let written = self.write_jog(axis, direction, distance, feed, at);
        if !written && self.nothing_to_wait_for() {
            self.jog = None;
            self.events.push(Event::JogEnded);
        }
    }

    fn jog_hold(
        &mut self,
        axis: JogAxis,
        direction: JogDirection,
        (feed, homed): (f64, bool),
        at: Duration,
    ) {
        if self.jog_blocked() || self.jog.is_some() {
            self.events.push(Event::JogEnded);
            return;
        }
        let feed = self.capped(axis, feed);
        let mut run = Jog::new(homed, self.sampled);
        run.hold = Some(Held {
            axis,
            direction,
            feed,
        });
        self.jog = Some(run);
        self.pump_hold(at);
    }

    /// No line is owed and none ran: the jog has nothing left to end.
    fn nothing_to_wait_for(&self) -> bool {
        let owed = self.owed.iter().any(|o| matches!(o, Owed::Jog(_)));
        self.jog
            .as_ref()
            .is_some_and(|j| j.hold.is_none() && j.answered_at.is_none() && !owed)
    }

    fn jog_cancel(&mut self, at: Duration) {
        match self.jog.as_ref() {
            None => self.events.push(Event::JogEnded),
            Some(run) if run.cancelling.is_none() => self.start_cancel(at),
            Some(_) => {}
        }
    }

    /// Sends the cancel once: no further line, and the reports asked for before it are noted.
    pub(super) fn start_cancel(&mut self, at: Duration) {
        let asked =
            self.reports + u64::from(self.last_poll.is_some_and(|poll| poll >= self.last_report));
        let Some(run) = self.jog.as_mut() else {
            return;
        };
        run.hold = None;
        run.legs.clear();
        if run.cancelling.is_none() {
            run.cancelling = Some(at);
            run.asked_before_cancel = asked;
            self.out.push(JOG_CANCEL);
        }
    }

    /// The travel box of the controller, when `$130` and `$131` are known: `[-travel, 0]`, or
    /// `[0, travel]` on an axis `$23` homes towards its positive end and that sat at 0 after
    /// homing (a build that forces the origin).
    pub(super) fn travel_box(&self) -> Option<TravelBox> {
        let travel = self.settings.travel()?;
        let mask = self.settings.homing_dir_mask();
        let positive = [0, 1].map(|i| {
            mask & (1 << i) != 0 && self.home_mpos.is_some_and(|home| home[i].abs() <= EDGE)
        });
        let within = TravelBox::new(travel, positive);
        Some(
            self.settings
                .travel_z()
                .map_or(within, |z| within.with_z(z)),
        )
    }

    /// The size of the travel along `axis` (`$130` to `$132`), when it is known.
    fn travel_size(&self, axis: JogAxis) -> Option<f64> {
        match axis {
            JogAxis::X => self.settings.travel().map(|t| t[0]),
            JogAxis::Y => self.settings.travel().map(|t| t[1]),
            JogAxis::Z => self.settings.travel_z(),
        }
    }

    /// The laser guarantee: `M5` and `M9` go out before the first motion line unless they were
    /// the last spindle words the connector wrote (`specs/0118` criterion 9).
    pub(super) fn laser_off_first(&mut self) {
        if !self.spindle_off {
            self.out.extend_from_slice(LASER_OFF);
            self.owed.extend([Owed::Line(3), Owed::Line(3)]);
            self.spindle_off = true;
        }
    }

    /// Writes one `$J=` line for `distance` mm along `axis`, clamped to the travel when homed;
    /// false when nothing was written (at the edge, or no room in GRBL's buffer).
    fn write_jog(
        &mut self,
        axis: JogAxis,
        direction: JogDirection,
        distance: f64,
        feed: f64,
        at: Duration,
    ) -> bool {
        let Some(run) = self.jog.as_ref() else {
            return false;
        };
        let base = run.planned.or(self.mpos);
        let delta = direction.sign() * distance;
        let allowed = match (run.homed, base, self.travel_box()) {
            (true, Some(base), Some(within)) => {
                clamp(base, axis, Millimetres(delta), &within).map(|m| m.0)
            }
            // Not homed: the position is not tied to the travel, so only the size of the move
            // is held to it; GRBL's soft limits (`error:15`) decide the rest (ADR 3yy1 4).
            _ => Some(
                self.travel_size(axis)
                    .map_or(delta, |size| delta.clamp(-size, size)),
            ),
        };
        // The motion is counted as written: three decimals.
        let Some(delta) = allowed.map(|d| (d * 1000.0).round() / 1000.0) else {
            return false;
        };
        let line = format!("$J=G91 G21 {}{delta:.3} F{feed:.0}\n", axis.letter());
        if self.owed_bytes() + LASER_OFF.len() + line.len() > self.rx_size {
            return false;
        }
        self.laser_off_first();
        self.note_moved();
        // A report asked for right before the line shows the machine as the line meets it: a jog
        // a stop from outside ended stands short of the answered motion there (S4-C7).
        self.out.push(b'?');
        self.last_poll = Some(at);
        self.out.extend_from_slice(line.as_bytes());
        self.owed.push_back(Owed::Jog(line.len()));
        let seconds = delta.abs() / (feed / 60.0);
        if let Some(run) = self.jog.as_mut() {
            let mut motion = [0.0; 3];
            motion[axis.index()] = delta;
            run.unanswered.push_back(motion);
            run.planned = base.map(|mut p| {
                p[axis.index()] += delta;
                p
            });
            run.busy_until = run.busy_until.max(at) + Duration::from_secs_f64(seconds);
        }
        true
    }

    /// A hold writes increments of a tenth of a second while less than `HOLD_AHEAD` is queued:
    /// at its start and then only right after a status report was read, so a GRBL that ended the
    /// jog by itself is seen standing before a new line could start it again (S4-C7).
    pub(super) fn pump_hold(&mut self, at: Duration) {
        loop {
            let Some(run) = self.jog.as_ref() else {
                return;
            };
            let (Some(held), None) = (run.hold, run.cancelling) else {
                return;
            };
            if run.busy_until > at + HOLD_AHEAD.saturating_sub(HOLD_SLICE) {
                return;
            }
            let increment = held.feed * HOLD_SLICE.as_secs_f64() / 60.0;
            if !self.write_jog(held.axis, held.direction, increment, held.feed, at) {
                return;
            }
        }
    }

    /// Whether a hold runs: the status is asked for every `HOLD_SLICE`.
    pub(super) fn holding(&self) -> bool {
        self.jog
            .as_ref()
            .is_some_and(|run| run.hold.is_some() && run.cancelling.is_none())
    }

    /// A status report while jogging: the cancel is repeated while GRBL could still run a line,
    /// and the jog ends at the first `Idle` after its last answer with nothing owed. A state
    /// outside the jog or an early `Idle` ends it at once (S4-C7).
    pub(super) fn jog_report(&mut self, report: &Report, at: Duration) {
        let reports = self.reports;
        let owed = self.owed.iter().any(|o| matches!(o, Owed::Jog(_)));
        let Some(run) = self.jog.as_ref() else {
            return;
        };
        if report.state == "Alarm" {
            return;
        }
        if run.leg_end.is_some() && run.cancelling.is_none() {
            self.path_report(report, at);
            return;
        }
        let later = run.answered_at.is_none_or(|n| reports > n);
        if !matches!(report.state.as_str(), "Jog" | "Idle") {
            self.jog_interrupted(&report.state, at);
            return;
        }
        if report.state == "Idle" && run.cancelling.is_none() && self.stood_short() {
            // A feed hold or a cancel from elsewhere: GRBL 1.1 ends the jog, flushes the lines it
            // had answered and stands Idle; the lines still in its buffer would start it again.
            self.jog_interrupted("Idle", at);
            if self.jog.is_none() {
                return;
            }
        }
        let Some(run) = self.jog.as_ref() else {
            return;
        };
        let stands = report.state == "Idle" && !owed;
        let has_legs = !run.legs.is_empty();
        let (cancelling, holding, answered) = (
            run.cancelling.is_some(),
            run.hold.is_some(),
            run.answered_at.is_some(),
        );
        let fresh = reports > run.asked_before_cancel;
        if cancelling {
            if owed || (report.state == "Jog" && fresh) {
                // GRBL ignores `0x85` outside a jog, so a `$J=` still in its buffer would run.
                self.out.push(JOG_CANCEL);
            } else if stands && later {
                self.finish_jog();
            }
        } else if stands && later && !holding && answered && !has_legs {
            self.finish_jog();
        }
    }

    /// GRBL left the jog by itself (`state`): no further line, the cancel at once, and the job
    /// machine is told now with the cause. In a state that refuses `$J=` (anything but `Idle`,
    /// `Home` and `Run`) the lines left in GRBL's buffer cannot move, so the jog is over; else
    /// the cancel is repeated until GRBL stands with nothing owed.
    pub(super) fn jog_interrupted(&mut self, state: &str, at: Duration) {
        self.start_cancel(at);
        let Some(run) = self.jog.as_mut() else {
            return;
        };
        if !run.told {
            run.told = true;
            let detail = run.failure.take().unwrap_or_else(|| {
                if state == "Idle" {
                    texts::JOG_STOPPED_ELSEWHERE.to_owned()
                } else {
                    format!("Jog stopped: controller state {state}.")
                }
            });
            self.events.push(Event::JogFailed { detail });
        }
        // A state from elsewhere is no cancel that hangs: the stop of G12 does not follow it.
        // After an early `Idle` it stays the backstop for a line GRBL still runs.
        run.escalated |= state != "Idle";
        if !matches!(state, "Idle" | "Home" | "Run") {
            self.jog = None;
        }
    }

    /// Whether GRBL stands short of the relative motion it answered (never a go to point, whose
    /// end is checked against its target): only a stop from outside flushes answered lines.
    fn stood_short(&self) -> bool {
        let Some(run) = self.jog.as_ref().filter(|run| run.target.is_none()) else {
            return false;
        };
        run.tally(self.sampled, self.settings.step_length())
            .is_some_and(|tally| stopped_short(&tally))
    }

    pub(super) fn finish_jog(&mut self) {
        let Some(run) = self.jog.take() else {
            return;
        };
        if run.told {
            return;
        }
        // A cancel the connector sent ends the move short on purpose; only a stand it did not
        // ask for is a failure.
        let asked = run.cancelling.is_some();
        let short = !asked
            && run.target.zip(self.position).is_some_and(|(target, at)| {
                (target[0] - at[0]).hypot(target[1] - at[1]) > GO_TO_REACHED_MM
            });
        let failure = run
            .failure
            .or_else(|| short.then(|| texts::GO_TO_SHORT.to_owned()));
        self.events.push(match failure {
            Some(detail) => Event::JogFailed { detail },
            None => Event::JogEnded,
        });
    }

    /// The cancel that does not settle in `CANCEL_LIMIT` is the stop of G12 (hold, reset, banner).
    pub(super) fn jog_time(&mut self, at: Duration) {
        let late = self.jog.as_mut().is_some_and(|run| {
            let late = !run.escalated
                && run
                    .cancelling
                    .is_some_and(|since| at >= since + CANCEL_LIMIT);
            run.escalated |= late;
            late
        });
        if late {
            self.begin_stop(None, at);
        }
    }

    /// GRBL's answer to a `$J=` line; an error starts the cancel and names itself when it ends.
    pub(super) fn on_jog_answer(&mut self, code: Option<u16>, at: Duration) {
        let reports = self.reports;
        let Some(run) = self.jog.as_mut() else {
            return;
        };
        run.answered_at = Some(reports);
        if let Some(motion) = run.unanswered.pop_front()
            && code.is_none()
        {
            for (sum, d) in run.answered_move.iter_mut().zip(motion) {
                *sum += d;
            }
            run.answered_lines += 1;
        }
        if let Some(code) = code {
            run.failure.get_or_insert_with(|| texts::error_text(code));
            self.start_cancel(at);
        } else {
            self.path_answered(at);
        }
    }

    /// Whether a jog runs or is being cancelled.
    pub(super) fn jogging(&self) -> bool {
        self.jog.is_some()
    }

    /// Writes the go to point's one `line` (an absolute `$J=`) that takes `seconds`, as a jog
    /// GRBL ends at Idle or cancels with `0x85`; false when another motion owns the link or the
    /// line does not fit GRBL's buffer.
    pub(super) fn jog_absolute(
        &mut self,
        line: &str,
        (seconds, target): (f64, [f64; 2]),
        at: Duration,
    ) -> bool {
        if self.jog_blocked() || self.jog.is_some() {
            return false;
        }
        if self.owed_bytes() + LASER_OFF.len() + line.len() > self.rx_size {
            return false;
        }
        self.laser_off_first();
        self.out.extend_from_slice(line.as_bytes());
        self.owed.push_back(Owed::Jog(line.len()));
        let mut run = Jog::new(true, self.sampled);
        run.busy_until = at + Duration::from_secs_f64(seconds.max(0.0));
        run.target = Some(target);
        self.jog = Some(run);
        true
    }

    /// The jog feed `feed` capped at the slower of `$110` and `$111`, whole, at least 1.
    pub(super) fn capped_both(&self, feed: f64) -> f64 {
        self.capped(JogAxis::X, feed)
            .min(self.capped(JogAxis::Y, feed))
    }
}
