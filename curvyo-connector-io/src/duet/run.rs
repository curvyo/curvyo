//! One job running on a Duet (`specs/bkdk` S3j-C11 to C13, ADR fmbs decisions 4 to 7 and 13).
//!
//! Pure: it hands the requests it wants (`next`), takes the answers (`answer`, `failed`) and the
//! time since the server's start, and gives events for the job machine. The steps: the board is
//! idle, the file is uploaded and read back, `M32` starts it, then `state.status`, `job` and
//! `rr_reply` are polled. Done only when the status is back to `idle` after `processing`, the
//! board names the file as the last one, neither aborted nor cancelled, and no `Error:` reply came.
//!
//! **Unverified against a board:** every word of the object model and of the `M`-codes (the
//! virtual Duet speaks what the wiki's pages say); that `M0` after `M25` ends a paused file; that
//! `M226` pauses the file at the line before it; that `job.filePosition` is the reader's byte.
//! A job shorter than the poll interval may finish between two polls: it is then "did not start"
//! unless the board names a different last file than before (the gate reads it).

mod end;

use std::collections::VecDeque;
use std::time::Duration;

use curvyo_connector_core::Event;

use super::http::{Req, Response};
use super::response::{self, Fail, JobFacts};

/// The file a whole job is uploaded as.
pub(super) const JOB_FILE: &str = "0:/gcodes/curvyo-job.g";
/// The file of a Continue (the entry, then the job from its line).
pub(super) const CONTINUE_FILE: &str = "0:/gcodes/curvyo-continue.g";

/// How often the next poll goes out.
const POLL: Duration = Duration::from_millis(100);
/// How long the board may take to show `processing` after `M32`.
const START_WAIT: Duration = Duration::from_secs(5);
/// How long a run goes on without an answer of the object model.
const LOST: Duration = Duration::from_secs(10);
/// How long a Stop may take.
const STOP_WAIT: Duration = Duration::from_secs(20);

/// The polls of a running job: the reply twice, as the board drops it after a short time.
const RUNNING: [Req; 6] = [
    Req::Model("state.status"),
    Req::Reply,
    Req::Model("job"),
    Req::Reply,
    Req::Model("move.axes"),
    Req::Reply,
];

#[derive(Debug, Clone, PartialEq, Eq)]
enum Then {
    Stopped,
    Interrupted(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    Gate,
    Upload,
    Verify,
    Start,
    Starting(Duration),
    Running,
    /// `idle` after `processing`: the last file and the last reply decide.
    Ending(Option<JobFacts>, bool),
    Stopping(bool, Duration, Then),
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    No,
    Pause,
    Change(u32),
}

/// A job in progress.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)] // independent switches of one run
pub(super) struct Run {
    file: &'static str,
    upload: Vec<u8>,
    /// The byte each file line starts at.
    starts: Vec<usize>,
    /// The file lines that are `M226`.
    changes: Vec<bool>,
    entry_lines: u32,
    from_line: u32,
    queue: VecDeque<Req>,
    phase: Phase,
    gate_idle: bool,
    baseline: Option<JobFacts>,
    idle_seen: bool,
    next_poll: Duration,
    rotation: usize,
    last_model: Duration,
    running_seen: bool,
    file_lines: u32,
    told: u32,
    reached: bool,
    held: Held,
    pause_asked: bool,
    /// Pause was asked before the file ran: `M25` goes out as it starts.
    pause_early: bool,
    deciding: bool,
    error: Option<String>,
    started: Duration,
    paused: Duration,
    paused_since: Option<Duration>,
}

fn m226(line: &str) -> bool {
    curvyo_connector_core::gcode_line::strip(line.trim_end())
        .trim()
        .eq_ignore_ascii_case("M226")
}

impl Run {
    /// A run of `text` begun at `at`: whole (`from` `None`), or the `entry` lines and then the
    /// job from its line, in the file of a Continue.
    pub(super) fn begin(text: &str, from: Option<(u32, &[String])>, at: Duration) -> Self {
        let (file, body, entry_lines, from_line) = match from {
            None => (JOB_FILE, text.to_owned(), 0, 1),
            Some((line, entry)) => {
                let (body, n) = crate::entry_file::entry_text(text, line, entry);
                (CONTINUE_FILE, body, n, line.max(1))
            }
        };
        let mut starts = Vec::new();
        let mut changes = Vec::new();
        let mut at_byte = 0;
        for line in body.split_inclusive('\n') {
            starts.push(at_byte);
            changes.push(m226(line));
            at_byte += line.len();
        }
        let mut queue = VecDeque::new();
        queue.push_back(Req::Model("state.status"));
        queue.push_back(Req::Model("job"));
        Self {
            file,
            upload: body.into_bytes(),
            starts,
            changes,
            entry_lines,
            from_line,
            queue,
            phase: Phase::Gate,
            gate_idle: false,
            baseline: None,
            idle_seen: false,
            next_poll: at,
            rotation: 0,
            last_model: at,
            running_seen: false,
            file_lines: 0,
            told: 0,
            reached: false,
            held: Held::No,
            pause_asked: false,
            pause_early: false,
            deciding: false,
            error: None,
            started: at,
            paused: Duration::ZERO,
            paused_since: None,
        }
    }

    pub(super) fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    fn elapsed_ms(&self, at: Duration) -> u64 {
        let now_paused = self
            .paused_since
            .map_or(Duration::ZERO, |s| at.saturating_sub(s));
        let ran = at
            .saturating_sub(self.started)
            .saturating_sub(self.paused)
            .saturating_sub(now_paused);
        u64::try_from(ran.as_millis()).unwrap_or(u64::MAX)
    }

    /// The job line the reader stands at, for a failure's words.
    fn failed_line(&self) -> u32 {
        if self.file_lines > self.entry_lines {
            self.from_line + (self.file_lines - self.entry_lines) - 1
        } else {
            self.from_line
        }
    }

    fn over(&mut self, events: &mut Vec<Event>, event: Event) {
        self.phase = Phase::Over;
        self.queue.clear();
        events.push(event);
    }

    fn refuse(&mut self, text: &str, events: &mut Vec<Event>) {
        self.over(
            events,
            Event::StartRefused {
                text: text.to_owned(),
            },
        );
    }

    fn interrupted(&mut self, detail: &str, at: Duration, events: &mut Vec<Event>) {
        let detail = format!("Failed at line {}: {detail}", self.failed_line());
        let elapsed_ms = self.elapsed_ms(at);
        self.over(events, Event::JobInterrupted { elapsed_ms, detail });
    }

    /// The next request, when the client is free.
    pub(super) fn next(&mut self, at: Duration) -> Option<Req> {
        if let Some(req) = self.queue.pop_front() {
            return Some(req);
        }
        if at < self.next_poll {
            return None;
        }
        let req = match &self.phase {
            Phase::Starting(_) => [Req::Reply, Req::Model("state.status"), Req::Model("job")]
                [self.rotation % 3]
                .clone(),
            Phase::Running => RUNNING[self.rotation % RUNNING.len()].clone(),
            Phase::Ending(job, reply) => match (job, reply) {
                (_, false) => Req::Reply,
                _ => Req::Model("job"),
            },
            Phase::Stopping(..) => [
                Req::Model("state.status"),
                Req::Reply,
                Req::Model("move.axes"),
            ][self.rotation % 3]
                .clone(),
            _ => return None,
        };
        self.rotation = self.rotation.wrapping_add(1);
        self.next_poll = at + POLL;
        Some(req)
    }

    /// A request could not be answered.
    pub(super) fn failed(&mut self, req: &Req, fail: Fail, at: Duration) -> Vec<Event> {
        let mut events = Vec::new();
        match &self.phase {
            Phase::Start if fail == Fail::Closed => {
                // `M32` may have run: the polls say.
                self.phase = Phase::Starting(at + START_WAIT);
            }
            Phase::Gate | Phase::Upload | Phase::Verify | Phase::Start | Phase::Starting(_) => {
                self.refuse(fail.words(), &mut events);
            }
            Phase::Over => {}
            _ => {
                if !matches!(fail, Fail::Timeout | Fail::Closed) {
                    self.interrupted(fail.words(), at, &mut events);
                } else if matches!(req, Req::Gcode(_)) {
                    // A pause, resume or stop that was lost is asked again.
                    self.queue.push_front(req.clone());
                }
            }
        }
        events
    }

    /// The answer to `req`.
    pub(super) fn answer(&mut self, req: &Req, response: &Response, at: Duration) -> Vec<Event> {
        let mut events = Vec::new();
        if matches!(req, Req::Model(_)) {
            self.last_model = at;
        }
        match (&self.phase, req) {
            (Phase::Gate, Req::Model("state.status")) => match response::status(response) {
                Ok(word) if word == "idle" => self.gate_idle = true,
                Ok(word) => {
                    let text = if word == "halted" {
                        "Duet is halted".to_owned()
                    } else {
                        format!("The Duet is busy: {word}")
                    };
                    self.refuse(&text, &mut events);
                }
                Err(f) => self.refuse(f.words(), &mut events),
            },
            (Phase::Gate, Req::Model("job")) => match response::job(response) {
                Ok(facts) => self.baseline = Some(facts),
                Err(f) => self.refuse(f.words(), &mut events),
            },
            (Phase::Upload, Req::Upload { .. }) => {
                if response::upload_took(response) {
                    self.phase = Phase::Verify;
                    self.queue.push_back(Req::Download(self.file.to_owned()));
                } else {
                    let words = response::upload_refusal(response);
                    self.refuse(&words, &mut events);
                }
            }
            (Phase::Verify, Req::Download(_)) => {
                if response.code != 200 {
                    self.refuse("The Duet did not give the file back", &mut events);
                } else if response.body != self.upload {
                    self.refuse("The file read back differs from the job", &mut events);
                } else {
                    self.phase = Phase::Start;
                    self.queue
                        .push_back(Req::Gcode(format!("M32 \"{}\"", self.file)));
                }
            }
            (Phase::Start, Req::Gcode(_)) => self.phase = Phase::Starting(at + START_WAIT),
            (Phase::Starting(_), _) => self.starting(req, response, at, &mut events),
            (Phase::Running, _) => self.running(req, response, at, &mut events),
            (Phase::Ending(..), _) => self.ending(req, response, at, &mut events),
            (Phase::Stopping(..), _) => self.stopping(req, response, at, &mut events),
            _ => {}
        }
        if self.phase == Phase::Gate && self.gate_idle && self.baseline.is_some() {
            self.phase = Phase::Upload;
            self.queue.push_back(Req::Upload {
                name: self.file.to_owned(),
                body: self.upload.clone(),
            });
        }
        events
    }

    fn starting(&mut self, req: &Req, response: &Response, at: Duration, events: &mut Vec<Event>) {
        match req {
            Req::Reply => {
                if let Some(text) = response::error_in(&response.body) {
                    // `M32` failed, or a line of the file did: the status says which.
                    if self.idle_seen {
                        self.refuse(&text, events);
                    } else {
                        self.error.get_or_insert(text);
                    }
                }
            }
            Req::Model("state.status") => match response::status(response) {
                Ok(word) if word == "idle" => {
                    self.idle_seen = true;
                    if let Some(text) = self.error.take() {
                        self.refuse(&text, events);
                    }
                }
                Ok(_) => {
                    self.phase = Phase::Running;
                    if self.pause_early {
                        self.pause_early = false;
                        self.pause_asked = true;
                        self.queue.push_back(Req::Gcode("M25".to_owned()));
                    }
                    self.running(req, response, at, events);
                    if let Some(text) = self.error.take() {
                        self.on_error(&text, at, events);
                    }
                }
                Err(f) => self.refuse(f.words(), events),
            },
            Req::Model("job") => {
                let Ok(facts) = response::job(response) else {
                    return;
                };
                let ran = self.idle_seen
                    && facts.last_name.as_deref() == Some(self.file)
                    && self.baseline.as_ref() != Some(&facts);
                if ran {
                    self.running_seen = true;
                    self.phase = Phase::Ending(Some(facts), true);
                    self.conclude(at, events);
                }
            }
            _ => {}
        }
    }

    fn running(&mut self, req: &Req, response: &Response, at: Duration, events: &mut Vec<Event>) {
        match req {
            Req::Model("state.status") => match response::status(response) {
                Ok(word) => self.on_status(&word, at, events),
                Err(f) => self.interrupted(f.words(), at, events),
            },
            Req::Model("job") => match response::job(response) {
                Ok(facts) => self.on_position(&facts, at, events),
                Err(f) => self.interrupted(f.words(), at, events),
            },
            Req::Reply => {
                if let Some(text) = response::error_in(&response.body) {
                    self.on_error(&text, at, events);
                }
            }
            Req::Gcode(line) if line.starts_with("M24") => self.on_resumed(at, events),
            _ => {}
        }
    }

    fn on_error(&mut self, text: &str, at: Duration, events: &mut Vec<Event>) {
        if self.error.is_some() {
            return;
        }
        self.error = Some(text.to_owned());
        let detail = format!("Failed at line {}: {text}", self.failed_line());
        let _ = events;
        self.stop_with(Then::Interrupted(detail), at);
    }

    /// Starts the Stop: `M25` now, `M0` once the board is paused.
    fn stop_with(&mut self, then: Then, at: Duration) {
        // A held job is paused already: `M0` at once.
        let paused = self.held != Held::No;
        self.phase = Phase::Stopping(paused, at + STOP_WAIT, then);
        self.queue.clear();
        let word = if paused { "M0" } else { "M25" };
        self.queue.push_back(Req::Gcode(word.to_owned()));
    }

    fn on_status(&mut self, word: &str, at: Duration, events: &mut Vec<Event>) {
        match word {
            "processing" | "resuming" | "busy" | "pausing" => self.running_seen = true,
            "paused" => {
                self.running_seen = true;
                if self.held == Held::No && !self.deciding {
                    // Which pause it is, the file's position says.
                    self.deciding = true;
                    self.queue.push_front(Req::Model("job"));
                }
            }
            "idle" if self.running_seen => {
                self.phase = Phase::Ending(None, false);
                self.queue.clear();
            }
            "idle" => {}
            "halted" => {
                self.interrupted("Duet halted", at, events);
                events.push(Event::Alarm {
                    text: "Halted".to_owned(),
                });
                events.push(Event::ControllerReset);
            }
            other => {
                let words = if other == "cancelling" {
                    "Cancelled at the Duet".to_owned()
                } else {
                    format!("Duet reported {other}")
                };
                self.interrupted(&words, at, events);
            }
        }
    }

    /// The reader's place: progress, the end of the entry, and which pause this is.
    fn on_position(&mut self, facts: &JobFacts, at: Duration, events: &mut Vec<Event>) {
        let begun = self
            .starts
            .iter()
            .filter(|s| **s < facts.file_position)
            .count();
        self.file_lines = u32::try_from(begun).unwrap_or(u32::MAX);
        if self.file_lines > self.entry_lines && !self.reached {
            self.reached = true;
            events.push(Event::EntryReached);
        }
        if self.deciding {
            self.deciding = false;
            let at_change = begun > 0 && self.changes.get(begun - 1) == Some(&true);
            self.paused_since = Some(at);
            if at_change && self.file_lines > self.entry_lines {
                let job_line = self.failed_line();
                self.held = Held::Change(job_line);
                self.told = self.told.max(job_line - 1);
                events.push(Event::Progress {
                    line: job_line - 1,
                    elapsed_ms: self.elapsed_ms(at),
                });
                events.push(Event::ChangeHeld);
            } else {
                self.held = Held::Pause;
                events.push(Event::Held);
            }
            self.pause_asked = false;
        }
        if self.file_lines > self.entry_lines {
            let done = self.failed_line() - 1;
            if done > self.told {
                self.told = done;
                events.push(Event::Progress {
                    line: done,
                    elapsed_ms: self.elapsed_ms(at),
                });
            }
        }
    }

    fn on_resumed(&mut self, at: Duration, events: &mut Vec<Event>) {
        let before = std::mem::replace(&mut self.held, Held::No);
        if let Some(since) = self.paused_since.take() {
            self.paused += at.saturating_sub(since);
        }
        if before == Held::No {
            return;
        }
        if let Held::Change(line) = before {
            self.told = self.told.max(line);
            events.push(Event::Progress {
                line,
                elapsed_ms: self.elapsed_ms(at),
            });
        }
        events.push(Event::Resumed);
    }
}
