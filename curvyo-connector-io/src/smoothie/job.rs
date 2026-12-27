//! One job running on a Smoothieware board (`specs/bkdk` S3j-C3 to C5, ADR fmbs).
//!
//! Pure: it takes the replies the link read and the time since the server's start, and gives the
//! bytes to write and the events for the job machine. One line is in flight: the next goes out
//! with the `ok` of the last, and `ok` only means the board queued it. So Done, Pause and a tool
//! change wait for the board's own report: `?` is asked only while no job line is in flight, and
//! the end stands on `Idle`, never on the last `ok` alone. Smoothieware V1 has no feed hold, so a
//! Pause holds the stream and the job shows Paused once the board is `Idle`.
//!
//! **Unverified against a real board** (the double speaks what the ADR cites): that `ok` is sent
//! when a line is queued, that `?` answers `<Idle|...>` once the queue ran empty, that `!!` and
//! `ALARM` mark a halt and that Ctrl-X then `M999` clears one.

use std::time::Duration;

use curvyo_connector_core::{Event, Millimetres};

use super::stream::{Item, Stream};

/// How often the run asks `?` while it waits for `Idle`.
const POLL: Duration = Duration::from_millis(250);
/// How long the status before a start may take.
const GATE_TIMEOUT: Duration = Duration::from_secs(3);
/// How long a line may stay unanswered: a full queue of slow moves answers late.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(120);
/// How long the `M5` of a Stop of a paused job may take.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the board's answers are ignored after a halting Stop (its `M999` and what was in flight).
pub(super) const QUIET: Duration = Duration::from_millis(500);

/// The words of a start on a halted board.
pub(super) const HALTED_START: &str = "Smoothieware is halted (!!)";
/// The words of a link lost during a run.
pub(super) const LINK_LOST: &str = "Lost the link to Smoothieware";
/// The sentence of a halt, after "Failed at line n: ".
const HALTED: &str = "Smoothieware halted";
/// Ctrl-X: the board's own halt.
const CTRL_X: u8 = 0x18;

/// What the board said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Reply {
    /// The line was queued.
    Ok,
    /// The line was refused; the text after `error`.
    Error(String),
    /// `!!` or `ALARM`: the board halted.
    Halt,
    /// A `?` report; its state word (`Idle`, `Run`, `Hold`, `Alarm`).
    Status(String),
    /// Anything else.
    Other,
}

impl Reply {
    /// Reads one line the board printed.
    pub(super) fn parse(line: &str) -> Self {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        if lower == "ok" {
            Self::Ok
        } else if lower.starts_with("error") {
            let text = line["error".len()..].trim_start_matches(':').trim();
            Self::Error(text.chars().take(120).collect())
        } else if line.starts_with("!!") || lower.starts_with("alarm") {
            Self::Halt
        } else if let Some(report) = line.strip_prefix('<') {
            let word = report.split(['|', '>']).next().unwrap_or_default();
            Self::Status(word.to_owned())
        } else {
            Self::Other
        }
    }
}

/// The machine and work position of a `?` report (`<Idle|MPos:x,y,z|WPos:x,y,z|...>`, or the
/// comma-separated form of Smoothieware V1, unverified), `None` when it has no both.
pub(super) fn position_of(line: &str) -> Option<([Millimetres; 3], [Millimetres; 3])> {
    let report = line.trim().strip_prefix('<')?;
    let tokens: Vec<&str> = report.trim_end_matches('>').split(['|', ',']).collect();
    let triple = |name: &str| -> Option<[Millimetres; 3]> {
        let at = tokens.iter().position(|t| t.starts_with(name))?;
        let x = tokens[at].strip_prefix(name)?.parse().ok()?;
        let y = tokens.get(at + 1)?.parse().ok()?;
        let z = tokens.get(at + 2)?.parse().ok()?;
        Some([Millimetres(x), Millimetres(y), Millimetres(z)])
    };
    Some((triple("MPos:")?, triple("WPos:")?))
}

/// What the run does when the board stands `Idle`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Then {
    /// Pause was asked: the job is held.
    Pause,
    /// The next item is the pause word of a tool change, at this job line.
    Change(u32),
    /// The entry of a restart ran: the job goes on.
    Entry,
    /// Every line was answered: the job is done.
    End,
    /// A line was refused: the job ends interrupted with these words.
    Fail(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    /// `?` is sent: nothing starts on a board that runs something or is halted.
    Gate(Duration),
    /// Lines go out.
    Stream,
    /// Every line sent is answered: the next `?` that says Idle decides.
    Drain {
        then: Then,
        next_poll: Duration,
    },
    /// Paused by Pause, the board Idle.
    Paused,
    /// Held at the tool change's pause word at this job line.
    Change(u32),
    /// The `M5` of a Stop of a held job is sent.
    Stopping(Duration),
    Over,
}

/// What a turn of the run gives.
#[derive(Debug, Default)]
pub(super) struct Out {
    /// Bytes for the link.
    pub(super) write: Vec<u8>,
    /// Events for the job machine, in order.
    pub(super) events: Vec<Event>,
    /// The board halted: it must be asked until it is not any more.
    pub(super) halted: bool,
    /// The run lost what was in flight: its answers are ignored for [`QUIET`].
    pub(super) quiet: bool,
}

impl Out {
    fn line(&mut self, text: &str) {
        self.write.extend_from_slice(text.as_bytes());
        self.write.extend_from_slice(b"\r\n");
    }
}

/// A job in progress.
#[derive(Debug)]
pub(super) struct Run {
    stream: Stream,
    phase: Phase,
    /// The job line in flight (0 in the entry).
    in_flight: Option<u32>,
    /// When the line in flight must be answered.
    deadline: Duration,
    /// The last job line answered.
    answered: u32,
    pause_asked: bool,
    started: Duration,
    /// The time spent paused before the pause in progress.
    paused: Duration,
    paused_since: Option<Duration>,
}

impl Run {
    /// A run of `stream` begun at `at`: the first thing it sends is `?`.
    pub(super) fn begin(stream: Stream, at: Duration) -> (Self, Out) {
        let mut out = Out::default();
        out.write.push(b'?');
        let run = Self {
            stream,
            phase: Phase::Gate(at + GATE_TIMEOUT),
            in_flight: None,
            deadline: at,
            answered: 0,
            pause_asked: false,
            started: at,
            paused: Duration::ZERO,
            paused_since: None,
        };
        (run, out)
    }

    /// Whether the run is over.
    pub(super) fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    /// Milliseconds of running time at `at`, the pauses left out.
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

    /// The job line a failure is named by.
    fn failed_line(&self) -> u32 {
        match self.in_flight {
            Some(n) if n > 0 => n,
            Some(_) => self.stream.first_line(),
            None => self.answered.max(1),
        }
    }

    fn over(&mut self, out: &mut Out, event: Event) {
        self.phase = Phase::Over;
        self.in_flight = None;
        out.events.push(event);
    }

    /// Sends the next line, or waits for the board where the stream calls for it.
    fn send_next(&mut self, at: Duration, out: &mut Out) {
        match self.stream.take() {
            Some(Item::Line { job_line, text }) => {
                out.line(&text);
                self.in_flight = Some(job_line);
                self.deadline = at + ANSWER_TIMEOUT;
            }
            Some(Item::Change { job_line }) => self.drain(Then::Change(job_line), at, out),
            Some(Item::EntryEnd) => self.drain(Then::Entry, at, out),
            None => self.drain(Then::End, at, out),
        }
    }

    fn drain(&mut self, then: Then, at: Duration, out: &mut Out) {
        self.in_flight = None;
        out.write.push(b'?');
        self.phase = Phase::Drain {
            then,
            next_poll: at + POLL,
        };
    }

    /// A line the board printed.
    pub(super) fn take(&mut self, reply: &Reply, at: Duration) -> Out {
        let mut out = Out::default();
        match (&self.phase, reply) {
            (Phase::Over, _) => {}
            (Phase::Stopping(_), Reply::Ok) => {
                self.over(&mut out, Event::Stopped);
            }
            (Phase::Gate(_), Reply::Status(word)) if word.eq_ignore_ascii_case("idle") => {
                self.phase = Phase::Stream;
                self.send_next(at, &mut out);
            }
            (Phase::Gate(_), Reply::Halt) => self.refused(HALTED_START, &mut out),
            (Phase::Gate(_), Reply::Status(word)) if word.eq_ignore_ascii_case("alarm") => {
                self.refused(HALTED_START, &mut out);
            }
            (Phase::Gate(_), Reply::Status(word)) => {
                self.refused(&format!("Controller state: {word}"), &mut out);
            }
            (_, Reply::Halt) => self.halted(at, &mut out),
            (_, Reply::Status(word)) if word.eq_ignore_ascii_case("alarm") => {
                self.halted(at, &mut out);
            }
            (Phase::Stream, Reply::Ok) => {
                if let Some(line) = self.in_flight.take() {
                    if line > 0 {
                        self.answered = line;
                        out.events.push(Event::Progress {
                            line,
                            elapsed_ms: self.elapsed_ms(at),
                        });
                    }
                    if std::mem::take(&mut self.pause_asked) {
                        self.drain(Then::Pause, at, &mut out);
                    } else {
                        self.send_next(at, &mut out);
                    }
                }
            }
            (Phase::Stream, Reply::Error(text)) => {
                if self.in_flight.is_some() {
                    let detail = format!("Failed at line {}: {text}", self.failed_line());
                    self.drain(Then::Fail(detail), at, &mut out);
                }
            }
            (Phase::Drain { .. }, Reply::Status(word)) if word.eq_ignore_ascii_case("idle") => {
                self.idle(at, &mut out);
            }
            _ => {}
        }
        out
    }

    fn refused(&mut self, text: &str, out: &mut Out) {
        self.over(
            out,
            Event::StartRefused {
                text: text.to_owned(),
            },
        );
    }

    /// The board stands Idle after every line was answered.
    fn idle(&mut self, at: Duration, out: &mut Out) {
        let Phase::Drain { then, .. } = std::mem::replace(&mut self.phase, Phase::Stream) else {
            return;
        };
        let elapsed_ms = self.elapsed_ms(at);
        match then {
            Then::Pause => {
                self.paused_since = Some(at);
                self.phase = Phase::Paused;
                out.events.push(Event::Held);
            }
            Then::Change(job_line) => {
                self.paused_since = Some(at);
                self.phase = Phase::Change(job_line);
                out.events.push(Event::Progress {
                    line: job_line - 1,
                    elapsed_ms,
                });
                out.events.push(Event::ChangeHeld);
            }
            Then::Entry => {
                out.events.push(Event::EntryReached);
                if std::mem::take(&mut self.pause_asked) {
                    self.drain(Then::Pause, at, out);
                } else {
                    self.send_next(at, out);
                }
            }
            Then::End => self.over(out, Event::JobFinished { elapsed_ms }),
            Then::Fail(detail) => self.over(out, Event::JobInterrupted { elapsed_ms, detail }),
        }
    }

    /// `!!` or an alarm: the job ends at once, interrupted, the position lost.
    fn halted(&mut self, at: Duration, out: &mut Out) {
        let detail = format!("Failed at line {}: {HALTED}", self.failed_line());
        let elapsed_ms = self.elapsed_ms(at);
        self.over(out, Event::JobInterrupted { elapsed_ms, detail });
        out.events.push(Event::Alarm {
            text: "Halted".to_owned(),
        });
        out.events.push(Event::ControllerReset);
        out.halted = true;
    }

    /// The time passes: `?` while the run waits for `Idle`, and the deadlines.
    pub(super) fn tick(&mut self, at: Duration) -> Out {
        let mut out = Out::default();
        match &mut self.phase {
            Phase::Gate(deadline) if at > *deadline => {
                self.refused("Smoothieware did not answer", &mut out);
            }
            Phase::Drain { next_poll, .. } if at >= *next_poll => {
                *next_poll = at + POLL;
                out.write.push(b'?');
            }
            Phase::Stopping(deadline) if at > *deadline => {
                self.over(&mut out, Event::StopUnconfirmed);
            }
            Phase::Stream if self.in_flight.is_some() && at > self.deadline => {
                let detail = format!(
                    "Failed at line {}: Smoothieware did not answer",
                    self.failed_line()
                );
                let elapsed_ms = self.elapsed_ms(at);
                self.over(&mut out, Event::JobInterrupted { elapsed_ms, detail });
            }
            _ => {}
        }
        out
    }

    /// Pause: the stream stops after the line in flight, and the job is Paused once the board is
    /// Idle (there is no feed hold to ask for).
    pub(super) fn pause(&mut self) -> Out {
        let mut out = Out::default();
        if matches!(
            self.phase,
            Phase::Stream | Phase::Gate(_) | Phase::Drain { .. }
        ) {
            self.pause_asked = true;
            out.events.push(Event::PauseDraining);
        }
        out
    }

    /// Resume: a paused job goes on; a pause not yet reached is dropped.
    pub(super) fn resume(&mut self, at: Duration) -> Out {
        let mut out = Out::default();
        match self.phase {
            Phase::Paused => {
                self.back(at);
                out.events.push(Event::Resumed);
                self.send_next(at, &mut out);
            }
            Phase::Change(job_line) => {
                self.back(at);
                out.events.push(Event::Progress {
                    line: job_line,
                    elapsed_ms: self.elapsed_ms(at),
                });
                out.events.push(Event::Resumed);
                self.answered = job_line;
                self.send_next(at, &mut out);
            }
            _ => self.pause_asked = false,
        }
        out
    }

    fn back(&mut self, at: Duration) {
        if let Some(since) = self.paused_since.take() {
            self.paused += at.saturating_sub(since);
        }
        self.phase = Phase::Stream;
    }

    /// Stop. A held job (Paused, or at the tool change) gets `M5` and keeps its position; a job
    /// that may be moving gets Ctrl-X then `M999`, which lose it, so the reset follows.
    pub(super) fn stop(&mut self, at: Duration) -> Out {
        let mut out = Out::default();
        match self.phase {
            Phase::Over | Phase::Stopping(_) => {}
            Phase::Gate(_) => self.over(&mut out, Event::Stopped),
            Phase::Paused | Phase::Change(_) => {
                out.line("M5");
                self.phase = Phase::Stopping(at + STOP_TIMEOUT);
            }
            Phase::Stream | Phase::Drain { .. } => {
                out.write.push(CTRL_X);
                out.line("M999");
                self.over(&mut out, Event::Stopped);
                out.events.push(Event::ControllerReset);
                out.quiet = true;
            }
        }
        out
    }

    /// The link was lost: nothing more is known of the job.
    pub(super) fn lost(&mut self, at: Duration) -> Out {
        let mut out = Out::default();
        let elapsed_ms = self.elapsed_ms(at);
        let event = match self.phase {
            Phase::Over => return out,
            Phase::Gate(_) => Event::StartRefused {
                text: LINK_LOST.to_owned(),
            },
            Phase::Stopping(_) => Event::StopUnconfirmed,
            _ => Event::JobInterrupted {
                elapsed_ms,
                detail: format!("Failed at line {}: {LINK_LOST}", self.failed_line()),
            },
        };
        self.over(&mut out, event);
        out
    }
}
