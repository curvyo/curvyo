//! The controller of an HPGL cutter on a serial port (`specs/0159` criterion 97, adrs PL30): it
//! hands the link the job in chunks of at most 64 bytes and honours XON/XOFF; the third
//! [`Controller`]. Pure: bytes and the time in; events, bytes and notices out.

use std::sync::Arc;
use std::time::Duration;

use curvyo_connector_core::{
    ControllerCommand, ControllerInfo, Dialect, ErrorCode, Event, FlowControl, Job,
};

use crate::controller::{Advance, Controller};

/// The longest chunk handed to the port.
pub const CHUNK: usize = 64;
/// XOFF: the cutter's buffer is full.
pub const XOFF: u8 = 0x13;
/// XON: the cutter takes bytes again.
pub const XON: u8 = 0x11;
/// What Stop writes after the last chunk: `;` ends a command cut off midway, `PU;` lifts the knife.
pub const STOP_TAIL: &[u8] = b";PU;";
/// The terminal's line after a Stop (criterion 97).
pub const STOPPED_NOTICE: &str = "Stopped. The cutter finishes what it has already received.";

/// What a Pause has reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hold {
    /// Writing.
    None,
    /// Asked: writing goes on to the end of the current command.
    Asked,
    /// Held at a command end.
    Held,
}

/// The job being written.
#[derive(Debug, Clone)]
struct Run {
    text: Arc<str>,
    /// Bytes written.
    sent: usize,
    /// Commands written whole.
    done: u32,
    started: Duration,
    hold: Hold,
    /// The last byte went out; `Done` follows on the next turn, once the link drained it.
    written: bool,
}

/// What a controller without stored positions answers a points command.
const NO_POINTS: &str = "This controller has no stored points.";

impl Run {
    /// Whether the written part ends at a command end (`;` or a line end).
    fn at_command_end(&self) -> bool {
        self.sent == 0 || matches!(self.text.as_bytes()[self.sent - 1], b';' | b'\n')
    }

    /// The end of the next chunk: up to [`CHUNK`] bytes, cut after its last line end where one
    /// fits; while a Pause is asked, at the end of the current command.
    fn next_end(&self) -> usize {
        let rest = &self.text.as_bytes()[self.sent..];
        let window = &rest[..rest.len().min(CHUNK)];
        let cut = if self.hold == Hold::Asked {
            window.iter().position(|&b| b == b';' || b == b'\n')
        } else if window.len() < rest.len() {
            window.iter().rposition(|&b| b == b'\n')
        } else {
            None
        };
        self.sent + cut.map_or(window.len(), |at| at + 1)
    }
}

/// An HPGL cutter.
#[derive(Debug, Clone)]
pub struct HpglController {
    port: String,
    baud: u32,
    flow: FlowControl,
    /// The cutter sent XOFF and no XON since.
    xoff: bool,
    run: Option<Run>,
    /// A Stop waits for the next turn to write [`STOP_TAIL`].
    stopping: bool,
    /// `ControllerConnected` was given.
    greeted: bool,
}

impl HpglController {
    /// A cutter on `port` at `baud` with `flow` control.
    #[must_use]
    pub fn new(port: &str, baud: u32, flow: FlowControl) -> Self {
        Self {
            port: port.to_owned(),
            baud,
            flow,
            xoff: false,
            run: None,
            stopping: false,
            greeted: false,
        }
    }

    fn elapsed(run: &Run, at: Duration) -> u64 {
        u64::try_from(at.saturating_sub(run.started).as_millis()).unwrap_or(u64::MAX)
    }

    /// Writes the next chunk of `run`; its events.
    fn write_chunk(run: &mut Run, at: Duration, advance: &mut Advance) {
        let end = run.next_end();
        let chunk = &run.text.as_bytes()[run.sent..end];
        advance.write.extend_from_slice(chunk);
        run.sent = end;
        // A chunk is at most 64 bytes: no crate for counting them.
        #[allow(clippy::naive_bytecount)]
        let lines = chunk.iter().filter(|&&b| b == b'\n').count();
        let mut done = run.done + u32::try_from(lines).unwrap_or(u32::MAX);
        if run.sent == run.text.len() {
            run.written = true;
            done = Dialect::Hpgl.command_count(&run.text);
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

impl Controller for HpglController {
    fn info(&self) -> Option<ControllerInfo> {
        Some(ControllerInfo {
            dialect_keys: None,
            name: "HPGL cutter".to_owned(),
            firmware: format!("flow control {}", self.flow.key()),
            dialect: Dialect::Hpgl,
            mode: None,
            port: Some(self.port.clone()),
            baud: Some(self.baud),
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
                    written: false,
                });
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
            // Refused before they reach a cutter (frames are G-code) or nothing to do.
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
            ControllerCommand::SetPin { line } => crate::controller::pin_refused(line, "A plotter"),
        }
    }

    fn advance(&mut self, read: &[u8], at: Duration) -> Advance {
        let mut advance = Advance::default();
        if !self.greeted {
            self.greeted = true;
            advance.events.push(Event::ControllerConnected);
        }
        if let Some(&last) = read.iter().rev().find(|&&b| b == XOFF || b == XON) {
            self.xoff = last == XOFF;
        }
        if self.stopping {
            self.stopping = false;
            advance.write.extend_from_slice(STOP_TAIL);
            advance.events.push(Event::Stopped);
            advance.notices.push(STOPPED_NOTICE.to_owned());
            return advance;
        }
        let Some(run) = self.run.as_mut() else {
            return advance;
        };
        if run.written {
            // The link wrote and drained the last chunk before this turn.
            advance.events.push(Event::JobFinished {
                elapsed_ms: Self::elapsed(run, at),
            });
            self.run = None;
            return advance;
        }
        if self.xoff || run.hold == Hold::Held {
            return advance;
        }
        Self::write_chunk(run, at, &mut advance);
        advance
    }
}

#[cfg(test)]
#[allow(clippy::format_collect)]
mod tests {
    use super::*;
    use curvyo_connector_core::{JobKind, Uuid};

    fn job(text: &str) -> Job {
        Job {
            job_id: Uuid::nil(),
            name: "cut.plt".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Hpgl,
            mode: None,
            text: Arc::from(text),
        }
    }

    fn started(text: &str) -> HpglController {
        let mut cutter = HpglController::new("/dev/ttyUSB0", 9_600, FlowControl::XonXoff);
        let _ = cutter.advance(&[], Duration::ZERO);
        let job = job(text);
        let start = ControllerCommand::Start { job_id: job.job_id };
        assert!(
            cutter
                .command(&start, Some(&job), Duration::ZERO)
                .is_empty()
        );
        cutter
    }

    fn text_of(lines: usize) -> String {
        (0..lines).map(|i| format!("PD{i},{i};\n")).collect()
    }

    #[test]
    fn chunks_are_at_most_64_bytes_and_cut_at_line_ends() {
        let text = text_of(40);
        let mut cutter = started(&text);
        let mut out = Vec::new();
        let mut finished = false;
        for turn in 0..200 {
            let advance = cutter.advance(&[], Duration::from_millis(turn));
            assert!(advance.write.len() <= CHUNK);
            if !advance.write.is_empty() && out.len() + advance.write.len() < text.len() {
                assert_eq!(advance.write.last(), Some(&b'\n'));
            }
            out.extend_from_slice(&advance.write);
            finished |= advance
                .events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. }));
        }
        assert_eq!(out, text.as_bytes());
        assert!(finished);
    }

    #[test]
    fn a_command_longer_than_a_chunk_is_cut_at_64_bytes() {
        let text = format!("PD{};\n", "1,".repeat(60));
        let mut cutter = started(&text);
        let first = cutter.advance(&[], Duration::ZERO);
        assert_eq!(first.write.len(), CHUNK);
    }

    #[test]
    fn after_xoff_no_new_chunk_starts_until_xon() {
        let text = text_of(40);
        let mut cutter = started(&text);
        assert!(!cutter.advance(&[], Duration::ZERO).write.is_empty());
        // XOFF arrives with the chunk already in flight: nothing more is written.
        for turn in 1..10 {
            let read: &[u8] = if turn == 1 { &[XOFF] } else { &[] };
            assert!(
                cutter
                    .advance(read, Duration::from_millis(turn))
                    .write
                    .is_empty()
            );
        }
        assert!(
            !cutter
                .advance(&[XON], Duration::from_millis(10))
                .write
                .is_empty()
        );
    }

    #[test]
    fn pause_holds_at_the_end_of_the_current_command() {
        let text = format!("PD{};PU0,0;\n", "1,".repeat(40));
        let mut cutter = started(&text);
        let first = cutter.advance(&[], Duration::ZERO);
        assert_eq!(first.write.len(), CHUNK);
        assert!(
            cutter
                .command(&ControllerCommand::Pause, None, Duration::ZERO)
                .is_empty()
        );
        let rest = cutter.advance(&[], Duration::from_millis(1));
        assert_eq!(rest.write.last(), Some(&b';'));
        assert!(rest.events.contains(&Event::Held));
        assert!(
            cutter
                .advance(&[], Duration::from_millis(2))
                .write
                .is_empty()
        );
        let resumed = cutter.command(&ControllerCommand::Resume, None, Duration::ZERO);
        assert_eq!(resumed, vec![Event::Resumed]);
        assert!(
            !cutter
                .advance(&[], Duration::from_millis(3))
                .write
                .is_empty()
        );
    }

    #[test]
    fn stop_drops_the_rest_and_lifts_the_knife() {
        let text = text_of(40);
        let mut cutter = started(&text);
        let _ = cutter.advance(&[], Duration::ZERO);
        let _ = cutter.command(&ControllerCommand::Stop, None, Duration::ZERO);
        let stop = cutter.advance(&[], Duration::from_millis(1));
        assert_eq!(stop.write, STOP_TAIL);
        assert!(stop.events.contains(&Event::Stopped));
        assert_eq!(stop.notices, vec![STOPPED_NOTICE.to_owned()]);
        assert!(
            cutter
                .advance(&[], Duration::from_millis(2))
                .write
                .is_empty()
        );
    }

    #[test]
    fn progress_counts_commands_and_reports_the_dialect() {
        let text = "IN;\nPU0,0;\nPD10,10;";
        let mut cutter = started(text);
        let advance = cutter.advance(&[], Duration::ZERO);
        assert!(advance.events.contains(&Event::Progress {
            line: 3,
            elapsed_ms: 0
        }));
        let info = cutter.info().unwrap();
        assert_eq!((info.dialect, info.mode), (Dialect::Hpgl, None));
    }
}
