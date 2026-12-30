//! The controller of a GP-GL cutter on USB (`specs/0159` criterion 98, adrs PL31): it asks the
//! cutter's status with ESC ENQ before the first byte and between chunks and writes only while
//! the cutter is ready or moving; the fourth [`Controller`]. Pure: bytes and the time in;
//! events, bytes and notices out.
//!
//! The status replies, from the sources of criterion 70 (`plan.md`, slice 9): a digit ended by
//! ETX, `0` ready, `1` moving, `2` the tray is empty ("unloaded").

use std::sync::Arc;
use std::time::Duration;

use curvyo_connector_core::{ControllerCommand, ControllerInfo, Dialect, ErrorCode, Event, Job};

use crate::controller::{Advance, Controller};

/// The longest chunk handed to the link.
pub const CHUNK: usize = 64;
/// ETX: ends every GP-GL command and every status reply.
pub const ETX: u8 = 0x03;
/// ESC ENQ: the status request.
pub const STATUS_REQUEST: &[u8] = b"\x1b\x05";
/// What Stop writes: ETX ends a command cut off midway, `M0,0` moves to the origin with the
/// tool up (the end of every job our writer builds).
pub const STOP_TAIL: &[u8] = b"\x03M0,0\x03";
/// How long a status reply may take before the cutter counts as lost.
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a not-ready cutter waits before the next status request.
pub const NOT_READY_POLL: Duration = Duration::from_millis(500);
/// The line of a lost cutter (criterion 100).
pub const DISCONNECTED: &str = "Cutter disconnected";
/// The terminal's line after a Stop (criterion 97 for GP-GL).
pub const STOPPED_NOTICE: &str = "Stopped. The cutter finishes what it has already received.";

/// A status reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// `0`: takes bytes.
    Ready,
    /// `1`: cutting, takes bytes.
    Moving,
    /// Any other reply, with the source's word (`2`: "unloaded") or the raw reply.
    NotReady(String),
}

/// What a controller without stored positions answers a points command.
const NO_POINTS: &str = "This controller has no stored points.";

impl Status {
    /// The status of a reply without its ETX.
    #[must_use]
    pub fn of(reply: &[u8]) -> Self {
        match reply {
            b"0" => Self::Ready,
            b"1" => Self::Moving,
            b"2" => Self::NotReady("unloaded".to_owned()),
            other => Self::NotReady(String::from_utf8_lossy(other).into_owned()),
        }
    }
}

/// What a Pause has reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hold {
    None,
    Asked,
    Held,
}

/// The job being written.
#[derive(Debug, Clone)]
struct Run {
    text: Arc<str>,
    sent: usize,
    done: u32,
    started: Duration,
    hold: Hold,
}

impl Run {
    fn at_command_end(&self) -> bool {
        self.sent == 0 || self.text.as_bytes()[self.sent - 1] == ETX
    }

    /// The end of the next chunk: up to [`CHUNK`] bytes cut after its last ETX where one fits;
    /// while a Pause is asked, at the end of the current command.
    fn next_end(&self) -> usize {
        let rest = &self.text.as_bytes()[self.sent..];
        let window = &rest[..rest.len().min(CHUNK)];
        let cut = if self.hold == Hold::Asked {
            window.iter().position(|&b| b == ETX)
        } else if window.len() < rest.len() {
            window.iter().rposition(|&b| b == ETX)
        } else {
            None
        };
        self.sent + cut.map_or(window.len(), |at| at + 1)
    }

    fn written(&self) -> bool {
        self.sent == self.text.len()
    }
}

/// A GP-GL cutter (Silhouette, Graphtec).
#[derive(Debug, Clone)]
pub struct GpglController {
    device: String,
    run: Option<Run>,
    /// A status request is out since this time.
    asked: Option<Duration>,
    /// The next status request is not before this time.
    next_poll: Duration,
    /// The reply bytes so far.
    reply: Vec<u8>,
    /// The not-ready word shown, if any.
    word: Option<String>,
    stopping: bool,
    greeted: bool,
}

impl GpglController {
    /// A cutter at `device` (`0b4d:1137`).
    #[must_use]
    pub fn new(device: &str) -> Self {
        Self {
            device: device.to_owned(),
            run: None,
            asked: None,
            next_poll: Duration::ZERO,
            reply: Vec::new(),
            word: None,
            stopping: false,
            greeted: false,
        }
    }

    fn elapsed(run: &Run, at: Duration) -> u64 {
        u64::try_from(at.saturating_sub(run.started).as_millis()).unwrap_or(u64::MAX)
    }

    /// The status replies complete in `read`.
    fn replies(&mut self, read: &[u8]) -> Vec<Status> {
        let mut out = Vec::new();
        for &byte in read {
            if byte == ETX {
                out.push(Status::of(&self.reply));
                self.reply.clear();
            } else if self.reply.len() < 16 {
                self.reply.push(byte);
            }
        }
        out
    }

    fn ask(&mut self, at: Duration, advance: &mut Advance) {
        advance.write.extend_from_slice(STATUS_REQUEST);
        self.asked = Some(at);
    }

    /// The cutter answered `status` while a job runs.
    fn on_status(&mut self, status: Status, at: Duration, advance: &mut Advance) {
        let Some(run) = self.run.as_mut() else {
            return;
        };
        let ready = match status {
            Status::NotReady(word) => {
                let line = format!("Cutter not ready: {word}.");
                if self.word.as_deref() != Some(line.as_str()) {
                    advance
                        .events
                        .push(Event::ControllerWord(Some(line.clone())));
                    self.word = Some(line);
                }
                self.next_poll = at + NOT_READY_POLL;
                return;
            }
            Status::Ready => true,
            Status::Moving => false,
        };
        if self.word.take().is_some() {
            advance.events.push(Event::ControllerWord(None));
        }
        if run.written() {
            if ready {
                advance.events.push(Event::JobFinished {
                    elapsed_ms: Self::elapsed(run, at),
                });
                self.run = None;
            } else {
                self.next_poll = at + NOT_READY_POLL;
            }
            return;
        }
        if run.hold == Hold::Held {
            return;
        }
        let end = run.next_end();
        let chunk = &run.text.as_bytes()[run.sent..end];
        advance.write.extend_from_slice(chunk);
        run.sent = end;
        // A chunk is at most 64 bytes: no crate for counting them.
        #[allow(clippy::naive_bytecount)]
        let ended = chunk.iter().filter(|&&b| b == ETX).count();
        let mut done = run.done + u32::try_from(ended).unwrap_or(u32::MAX);
        if run.written() {
            done = Dialect::Gpgl.command_count(&run.text);
        }
        if done != run.done {
            run.done = done;
            advance.events.push(Event::Progress {
                line: done,
                elapsed_ms: Self::elapsed(run, at),
            });
        }
        if run.hold == Hold::Asked && run.at_command_end() {
            run.hold = Hold::Held;
            advance.events.push(Event::Held);
        }
    }
}

impl Controller for GpglController {
    fn info(&self) -> Option<ControllerInfo> {
        Some(ControllerInfo {
            dialect_keys: None,
            name: "GP-GL cutter".to_owned(),
            firmware: format!("USB {}", self.device),
            dialect: Dialect::Gpgl,
            mode: None,
            port: None,
            baud: None,
            settings: None,
        })
    }

    fn command(
        &mut self,
        command: &ControllerCommand,
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event> {
        match command {
            ControllerCommand::Start { .. } => {
                let Some(job) = job else {
                    return vec![Event::JobFailedWith {
                        elapsed_ms: 0,
                        detail: "No job is held".to_owned(),
                    }];
                };
                self.run = Some(Run {
                    text: Arc::clone(&job.text),
                    sent: 0,
                    done: 0,
                    started: at,
                    hold: Hold::None,
                });
                self.next_poll = at;
                Vec::new()
            }
            ControllerCommand::Pause => match self.run.as_mut() {
                Some(run) if run.at_command_end() => {
                    run.hold = Hold::Held;
                    vec![Event::Held]
                }
                Some(run) => {
                    run.hold = Hold::Asked;
                    Vec::new()
                }
                None => Vec::new(),
            },
            ControllerCommand::Resume => match self.run.as_mut() {
                Some(run) if run.hold != Hold::None => {
                    run.hold = Hold::None;
                    vec![Event::Resumed]
                }
                _ => Vec::new(),
            },
            ControllerCommand::Stop => {
                if self.run.take().is_some() {
                    self.stopping = true;
                }
                Vec::new()
            }
            ControllerCommand::Home => vec![Event::HomingFailed {
                detail: "A cutter has no homing cycle".to_owned(),
            }],
            ControllerCommand::Jog { .. }
            | ControllerCommand::JogHold { .. }
            | ControllerCommand::GoTo { .. } => vec![Event::JogFailed {
                detail: "A cutter does not jog".to_owned(),
            }],
            ControllerCommand::Pulse { .. } => vec![Event::PulseSkipped],
            ControllerCommand::Probe { .. } => vec![Event::ProbeEnded(
                curvyo_connector_core::ProbeResult::Refused {
                    detail: "This controller cannot probe.".to_owned(),
                },
            )],
            ControllerCommand::Fire { .. } => vec![Event::FireRefused {
                detail: "This controller cannot fire a test.".to_owned(),
            }],
            ControllerCommand::ReadSettings => vec![Event::SettingsNotAvailable],
            ControllerCommand::WriteSettings { .. } => vec![Event::SettingsWriteFailed {
                code: ErrorCode::NotAvailable,
                text: "This controller has no settings to write.".to_owned(),
            }],
            ControllerCommand::ReadPoints => vec![Event::PointsNotRead(NO_POINTS.to_owned())],
            ControllerCommand::SetPoint { .. } => vec![Event::PointsDone {
                outcome: curvyo_connector_core::WriteOutcome::Refused {
                    text: NO_POINTS.to_owned(),
                },
                line: String::new(),
                points: curvyo_connector_core::PointsTable::default(),
            }],
            ControllerCommand::MovePath { .. } => vec![Event::JogFailed {
                detail: NO_POINTS.to_owned(),
            }],
            ControllerCommand::StartAt { .. }
            | ControllerCommand::Frame { .. }
            | ControllerCommand::FrameLap { .. }
            | ControllerCommand::Unlock
            | ControllerCommand::JogCancel
            | ControllerCommand::ChangeRanges(_)
            | ControllerCommand::ChangeLine(_)
            | ControllerCommand::ChangeOffsets
            | ControllerCommand::ChangeReplay { .. }
            | ControllerCommand::ResumePlanned { .. }
            | ControllerCommand::SetZero { .. } => Vec::new(),
            ControllerCommand::SetPin { line } => crate::controller::pin_refused(line, "A cutter"),
        }
    }

    fn advance(&mut self, read: &[u8], at: Duration) -> Advance {
        let mut advance = Advance::default();
        if !self.greeted {
            self.greeted = true;
            advance.events.push(Event::ControllerConnected);
        }
        let replies = self.replies(read);
        if !replies.is_empty() {
            self.asked = None;
        }
        if self.stopping {
            self.stopping = false;
            advance.write.extend_from_slice(STOP_TAIL);
            advance.events.push(Event::Stopped);
            advance.notices.push(STOPPED_NOTICE.to_owned());
            return advance;
        }
        for status in replies {
            self.on_status(status, at, &mut advance);
        }
        if self.run.is_none() {
            return advance;
        }
        match self.asked {
            Some(since) if at.saturating_sub(since) > REPLY_TIMEOUT => {
                self.run = None;
                advance.close = Some(DISCONNECTED.to_owned());
            }
            None if at >= self.next_poll
                && self.run.as_ref().is_some_and(|r| r.hold != Hold::Held) =>
            {
                self.ask(at, &mut advance);
            }
            _ => {}
        }
        advance
    }
}

#[cfg(test)]
#[allow(clippy::format_collect)]
mod tests {
    use super::*;
    use curvyo_connector_core::{JobKind, Uuid};

    /// A GP-GL device answering status requests from a script, the rest of its bytes recorded.
    struct Device {
        script: Vec<&'static [u8]>,
        received: Vec<u8>,
    }

    impl Device {
        /// The reply to what the controller wrote.
        fn take(&mut self, written: &[u8]) -> Vec<u8> {
            let mut reply = Vec::new();
            let mut rest = written;
            while let Some(at) = rest.windows(2).position(|w| w == STATUS_REQUEST) {
                self.received.extend_from_slice(&rest[..at]);
                let status = if self.script.is_empty() {
                    b"0" as &[u8]
                } else {
                    self.script.remove(0)
                };
                reply.extend_from_slice(status);
                reply.push(ETX);
                rest = &rest[at + 2..];
            }
            self.received.extend_from_slice(rest);
            reply
        }
    }

    fn job(text: &str) -> Job {
        Job {
            job_id: Uuid::nil(),
            name: "cut.gpgl".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Gpgl,
            mode: None,
            text: Arc::from(text),
        }
    }

    fn text_of(commands: usize) -> String {
        (0..commands).map(|i| format!("D{i},{i}\u{3}")).collect()
    }

    fn run(cutter: &mut GpglController, device: &mut Device, turns: u64) -> Vec<Event> {
        let mut events = Vec::new();
        let mut read = Vec::new();
        for turn in 0..turns {
            let advance = cutter.advance(&read, Duration::from_millis(turn * 100));
            events.extend(advance.events);
            read = device.take(&advance.write);
        }
        events
    }

    fn started(text: &str) -> GpglController {
        let mut cutter = GpglController::new("0b4d:1137");
        let job = job(text);
        let start = ControllerCommand::Start { job_id: job.job_id };
        let _ = cutter.command(&start, Some(&job), Duration::ZERO);
        cutter
    }

    #[test]
    fn the_job_arrives_whole_after_three_not_ready_polls() {
        let text = text_of(60);
        let mut cutter = started(&text);
        let mut device = Device {
            script: vec![b"2", b"2", b"2"],
            received: Vec::new(),
        };
        let events = run(&mut cutter, &mut device, 400);
        assert_eq!(device.received, text.as_bytes());
        assert!(events.contains(&Event::ControllerWord(Some(
            "Cutter not ready: unloaded.".to_owned()
        ))));
        assert!(events.contains(&Event::ControllerWord(None)));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. }))
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Progress { line: 60, .. }))
        );
    }

    #[test]
    fn nothing_is_written_before_the_first_ready_reply() {
        let mut cutter = started(&text_of(3));
        let first = cutter.advance(&[], Duration::ZERO);
        assert_eq!(first.write, STATUS_REQUEST);
        let waiting = cutter.advance(&[], Duration::from_millis(10));
        assert!(waiting.write.is_empty());
        let chunk = cutter.advance(b"0\x03", Duration::from_millis(20));
        // The job, then the status request before the next chunk.
        assert_eq!(
            chunk.write,
            [text_of(3).as_bytes(), STATUS_REQUEST].concat()
        );
    }

    #[test]
    fn done_waits_for_ready_after_the_last_chunk() {
        let mut cutter = started(&text_of(2));
        let mut device = Device {
            script: vec![b"0", b"1", b"1"],
            received: Vec::new(),
        };
        let events = run(&mut cutter, &mut device, 3);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. }))
        );
        let events = run(&mut cutter, &mut device, 40);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. }))
        );
    }

    #[test]
    fn stop_ends_the_command_and_moves_home_with_the_tool_up() {
        let mut cutter = started(&text_of(60));
        let _ = cutter.advance(&[], Duration::ZERO);
        let _ = cutter.advance(b"0\x03", Duration::from_millis(1));
        let _ = cutter.command(&ControllerCommand::Stop, None, Duration::ZERO);
        let stop = cutter.advance(&[], Duration::from_millis(2));
        assert_eq!(stop.write, STOP_TAIL);
        assert!(stop.events.contains(&Event::Stopped));
    }

    #[test]
    fn a_cutter_that_stops_answering_is_lost() {
        let mut cutter = started(&text_of(3));
        let _ = cutter.advance(&[], Duration::ZERO);
        let lost = cutter.advance(&[], REPLY_TIMEOUT + Duration::from_millis(1));
        assert_eq!(lost.close.as_deref(), Some(DISCONNECTED));
    }
}
