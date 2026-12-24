//! One file run on `LinuxCNC`, from the verify-before-run sequence to the progress it reports
//! (`specs/bkdk` S1-C30 to S1-C32, S1-C42, ADR 3vpj decision 9).
//!
//! Pure: it takes the replies the link read and the time since the server's start, and gives the
//! lines to write and the events for the job machine. An ACK only means "received", so before
//! `set run` the sequence drains `get error` to `ERROR OK`, opens the file, requires `ERROR OK` and
//! `get program` equal to its own path; at the end IDLE alone is never Done.

use std::time::Duration;

use curvyo_connector_core::Event;

use super::rsh::Reply;

mod end;
mod open;
#[cfg(test)]
mod tests;

/// How long a step of the start waits for its answer.
const STEP_TIMEOUT: Duration = Duration::from_secs(5);
/// How often the run asks for its progress.
pub(super) const RUN_POLL: Duration = Duration::from_millis(250);
/// An IDLE read sooner than this after `set run`, with no RUNNING read before it, is not believed:
/// the program may not have begun.
const MIN_RUN: Duration = Duration::from_secs(2);
/// After `set run` the first `get program_line` may still be the last line of the previous program
/// (seen on the simulator: 13 where the new file began at 4); no line is believed before this.
const LINE_SETTLE: Duration = Duration::from_millis(400);
/// How long the pin must stand TRUE before the job shows a wait: the stock simulator's HAL loop
/// answers a change within about 0.4 s (seen in S1-C31's run), a wait for an operator is longer.
const WAIT_SETTLE: Duration = Duration::from_secs(1);
/// How many errors a drain reads before it gives up.
const DRAIN_MAX: u8 = 8;

/// The words of a start on a machine that is off or in E-stop (S1-C42).
pub(super) const OFF: &str = "LinuxCNC is off";
/// The words of a `NAK` while the machine is on: another session took control (S1-C42).
pub(super) const NO_CONTROL: &str = "No control of LinuxCNC";
/// The words of a `set run` the controller did not answer.
pub(super) const NO_RUN_ANSWER: &str = "LinuxCNC did not answer after the program was started";
/// The words of a run whose end could not be read.
pub(super) const END_UNKNOWN: &str = "LinuxCNC did not report how the program ended";
/// The words of a link lost before or during a run.
pub(super) const LINK_LOST: &str = "Lost the link to LinuxCNC";

/// Where the job's lines stand in the file that runs: an entry file has the entry's lines first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LineMap {
    /// The lines the connector wrote before the job's own.
    pub(super) entry_lines: u32,
    /// The job line the file's line after the entry is (1 for a whole job).
    pub(super) from_line: u32,
}

impl LineMap {
    /// The job's 1-based line that file line `file` is; `None` while the entry runs.
    fn job_line(self, file: u32) -> Option<u32> {
        (file > self.entry_lines).then(|| self.from_line + (file - self.entry_lines) - 1)
    }
}

/// `PROGRAM_STATUS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Idle,
    Running,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    /// `get estop` and `get machine` are asked: nothing is set on a machine that is off.
    Gate,
    /// `set mode auto` is sent.
    Mode,
    /// `get error` is read until `ERROR OK`; the count of errors read.
    Drain(u8),
    /// `set open` is sent.
    Open,
    /// `get error` after the open: it must be `ERROR OK`.
    OpenError,
    /// `get program` after the open: it must name the file.
    OpenProgram,
    /// `get program_line` after the open: the line the last program left behind, which is read
    /// until the new program moves it.
    Baseline,
    /// `set run` is sent.
    RunCmd,
    Running,
    /// IDLE was read: `get error`, `get estop` and `get machine` decide how it ended.
    Ending,
    Over,
}

/// What a turn of the run gives.
#[derive(Debug, Default)]
pub(super) struct Out {
    /// Lines for the link, without their line end.
    pub(super) write: Vec<String>,
    /// Events for the job machine, in order.
    pub(super) events: Vec<Event>,
    /// The run ended with this alarm word ("E-stop", "Machine off").
    pub(super) alarm: Option<&'static str>,
}

/// A file run in progress.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)] // independent facts of one run, not a state machine
pub(super) struct Run {
    phase: Phase,
    path: String,
    map: LineMap,
    /// The step's deadline.
    deadline: Duration,
    /// When `set run` was acknowledged.
    started: Duration,
    next_poll: Duration,
    status: Option<Status>,
    /// A line read before the status that says it still counts.
    pending_line: Option<u32>,
    /// The last file line sampled while the program ran.
    sampled: u32,
    /// No line is believed before this time.
    line_from: Duration,
    /// The line the previous program left in `get program_line`; not this program's until it moves.
    stale: Option<u32>,
    reached: bool,
    running_seen: bool,
    stopping: bool,
    errors: Vec<String>,
    gate: (Option<bool>, Option<bool>),
    ending: Ending,
    /// Since when `halcmd` has read the tool-change pin TRUE without a break.
    pin_since: Option<Duration>,
    /// The pin stood TRUE for `WAIT_SETTLE`: a change that waits, not one the stock HAL loop answers.
    pin_confirmed: bool,
    waiting: bool,
    /// The job lines (1-based) that hold an `M6`, ascending: where a wait is shown.
    m6_lines: Vec<u32>,
}

#[derive(Debug, Default)]
struct Ending {
    error_done: bool,
    reads: u8,
    estop: Option<bool>,
    machine: Option<bool>,
}

impl Run {
    /// A run of the file `path` begun at `at`. The first lines are the gate's reads; `set enable`
    /// goes before the first `set` of every start, as another session may have taken control
    /// without a word.
    pub(super) fn begin(path: String, map: LineMap, at: Duration) -> (Self, Out) {
        let run = Self {
            phase: Phase::Gate,
            path,
            map,
            deadline: at + STEP_TIMEOUT,
            started: at,
            next_poll: at,
            status: None,
            pending_line: None,
            sampled: 0,
            line_from: Duration::ZERO,
            stale: None,
            reached: map.entry_lines == 0,
            running_seen: false,
            stopping: false,
            errors: Vec::new(),
            gate: (None, None),
            ending: Ending::default(),
            pin_since: None,
            pin_confirmed: false,
            waiting: false,
            m6_lines: Vec::new(),
        };
        let out = Out {
            write: vec!["get estop".to_owned(), "get machine".to_owned()],
            ..Out::default()
        };
        (run, out)
    }

    /// The job lines that hold an `M6`: the wait is shown at the first of them at or after the
    /// line the controller reports (it reports the line before the change).
    #[must_use]
    pub(super) fn with_m6_lines(mut self, lines: Vec<u32>) -> Self {
        self.m6_lines = lines;
        self
    }

    /// The program runs: the pin of a tool-change wait is wanted.
    pub(super) fn is_running(&self) -> bool {
        self.phase == Phase::Running
    }

    /// The run has said its last event.
    pub(super) fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    /// Nothing is written to the controller yet but reads: a Stop here ends it unrun.
    fn before_run(&self) -> bool {
        matches!(
            self.phase,
            Phase::Gate
                | Phase::Mode
                | Phase::Drain(_)
                | Phase::Open
                | Phase::OpenError
                | Phase::OpenProgram
                | Phase::Baseline
        )
    }

    fn refuse(&mut self, text: &str) -> Out {
        self.phase = Phase::Over;
        Out {
            events: vec![Event::StartRefused {
                text: text.to_owned(),
            }],
            ..Out::default()
        }
    }

    fn step(&mut self, phase: Phase, at: Duration, line: String) -> Out {
        self.phase = phase;
        self.deadline = at + STEP_TIMEOUT;
        Out {
            write: vec![line],
            ..Out::default()
        }
    }

    fn elapsed_ms(&self, at: Duration) -> u64 {
        u64::try_from(at.saturating_sub(self.started).as_millis()).unwrap_or(u64::MAX)
    }

    /// One reply.
    pub(super) fn take(&mut self, reply: &Reply, at: Duration) -> Out {
        match self.phase.clone() {
            Phase::Gate => self.on_gate(reply, at),
            Phase::Mode => match reply {
                Reply::Ack(w) if w == "MODE" => self.step(Phase::Drain(0), at, "get error".into()),
                Reply::Nak(w) if w == "MODE" => self.no_control(),
                _ => Out::default(),
            },
            Phase::Drain(n) => match error_text(reply) {
                Some("OK") => {
                    let line = format!("set open {}", self.path);
                    self.step(Phase::Open, at, line)
                }
                Some(_) if n + 1 >= DRAIN_MAX => self.refuse("LinuxCNC keeps reporting errors"),
                Some(_) => self.step(Phase::Drain(n + 1), at, "get error".into()),
                None => Out::default(),
            },
            Phase::Open => match reply {
                Reply::Ack(w) if w == "OPEN" => self.step(Phase::OpenError, at, "get error".into()),
                Reply::Nak(w) if w == "OPEN" => self.no_control(),
                _ => Out::default(),
            },
            Phase::OpenError => match error_text(reply) {
                Some("OK") => self.step(Phase::OpenProgram, at, "get program".into()),
                Some(text) => {
                    let text = text.to_owned();
                    self.refuse(&text)
                }
                None => Out::default(),
            },
            Phase::OpenProgram => self.on_open_program(reply, at),
            Phase::Baseline => self.on_baseline(reply, at),
            Phase::RunCmd => self.on_run_command(reply, at),
            Phase::Running => self.on_running(reply, at),
            Phase::Ending => self.on_ending(reply, at),
            Phase::Over => Out::default(),
        }
    }

    fn no_control(&mut self) -> Out {
        self.refuse(NO_CONTROL)
    }

    fn on_running(&mut self, reply: &Reply, at: Duration) -> Out {
        let mut out = Out::default();
        match reply {
            Reply::Value(name, value) => match name.as_str() {
                "PROGRAM_LINE" => self.pending_line = value.parse().ok(),
                "PROGRAM_STATUS" => self.on_status(value, at, &mut out),
                "ERROR" if value != "OK" => self.errors.push(value.clone()),
                _ => {}
            },
            Reply::Nak(w) if matches!(w.as_str(), "PAUSE" | "RESUME" | "ABORT") => {
                if w == "ABORT" {
                    self.phase = Phase::Over;
                    out.events.push(Event::StopUnconfirmed);
                } else {
                    // Pause or Resume did nothing: the cause, no instruction (S1-C42, ux 1.4).
                    out.events.push(Event::CommandRefused {
                        text: NO_CONTROL.to_owned(),
                    });
                }
            }
            _ => {}
        }
        out
    }

    fn on_status(&mut self, value: &str, at: Duration, out: &mut Out) {
        let status = match value {
            "RUNNING" => Status::Running,
            "PAUSED" => Status::Paused,
            "IDLE" => Status::Idle,
            _ => return,
        };
        let before = self.status.replace(status);
        // The wait ends before a pause from the controller's screen is told: the pause is then the
        // operator's, not the wait's.
        self.settle_wait(at, out);
        match status {
            Status::Running | Status::Paused => {
                self.running_seen = true;
                if let Some(file) = self.pending_line.take()
                    && at >= self.line_from
                    && file != self.sampled
                    && !self.is_stale(file)
                    && !self.waiting
                {
                    self.sampled = file;
                    self.progress(file, at, out);
                }
                match (before, status) {
                    (Some(Status::Running), Status::Paused) => out.events.push(Event::Held),
                    (Some(Status::Paused), Status::Running) => out.events.push(Event::Resumed),
                    _ => {}
                }
            }
            Status::Idle => {
                self.pending_line = None;
                if self.running_seen || at.saturating_sub(self.started) >= MIN_RUN {
                    self.phase = Phase::Ending;
                    self.deadline = at + STEP_TIMEOUT;
                    self.ending = Ending::default();
                    out.write
                        .extend(["get error", "get estop", "get machine"].map(str::to_owned));
                }
            }
        }
    }

    /// A line equal to the one the last program left behind, before this one moved it.
    fn is_stale(&mut self, file: u32) -> bool {
        match self.stale {
            Some(stale) if stale == file => true,
            Some(_) => {
                self.stale = None;
                false
            }
            None => false,
        }
    }

    fn progress(&mut self, file: u32, at: Duration, out: &mut Out) {
        if let Some(line) = self.map.job_line(file) {
            self.at_job_line(line, at, out);
        }
    }

    /// The run stands at the job's 1-based `line`: the entry is over, the progress says so.
    fn at_job_line(&mut self, line: u32, at: Duration, out: &mut Out) {
        if !self.reached {
            self.reached = true;
            out.events.push(Event::EntryReached);
        }
        out.events.push(Event::Progress {
            line: line.saturating_sub(1),
            elapsed_ms: self.elapsed_ms(at),
        });
    }

    /// The turn at `at`: the polls of a run, the deadline of a step.
    pub(super) fn tick(&mut self, at: Duration) -> Out {
        let mut out = Out::default();
        match self.phase {
            Phase::Running if at >= self.next_poll => {
                self.next_poll = at + RUN_POLL;
                out.write = [
                    "get program_line",
                    "get program_status",
                    "get error",
                    "get abs_act_pos",
                    "get rel_act_pos",
                ]
                .map(str::to_owned)
                .to_vec();
            }
            Phase::Ending if at >= self.deadline => self.finish(at, &mut out),
            // `set run` was sent and not answered: the program may be running, so it is aborted
            // and the job ends interrupted, never "not started".
            Phase::RunCmd if at >= self.deadline => {
                self.phase = Phase::Over;
                out.write.push("set abort".to_owned());
                out.events.push(Event::JobInterrupted {
                    elapsed_ms: self.elapsed_ms(at),
                    detail: NO_RUN_ANSWER.to_owned(),
                });
            }
            Phase::Over | Phase::Running | Phase::Ending => {}
            _ if at >= self.deadline => return self.refuse("LinuxCNC did not answer"),
            _ => {}
        }
        out
    }

    /// Pause: `set pause`.
    pub(super) fn pause(&self) -> Out {
        self.line_when_running("set pause")
    }

    /// Resume: `set resume`.
    pub(super) fn resume(&self) -> Out {
        self.line_when_running("set resume")
    }

    fn line_when_running(&self, line: &str) -> Out {
        Out {
            write: if self.phase == Phase::Running {
                vec![line.to_owned()]
            } else {
                Vec::new()
            },
            ..Out::default()
        }
    }

    /// Stop: `set abort` once the program runs; a start not yet run ends unrun.
    pub(super) fn abort(&mut self) -> Out {
        if self.before_run() {
            self.phase = Phase::Over;
            return Out {
                events: vec![Event::Stopped],
                ..Out::default()
            };
        }
        if matches!(self.phase, Phase::Running | Phase::RunCmd) {
            self.stopping = true;
            return Out {
                write: vec!["set abort".to_owned()],
                ..Out::default()
            };
        }
        Out::default()
    }
}

/// The text of a `get error` answer: `OK` or the error's words; `None` for any other reply.
fn error_text(reply: &Reply) -> Option<&str> {
    match reply {
        Reply::Value(name, text) if name == "ERROR" => Some(text.as_str()),
        _ => None,
    }
}
