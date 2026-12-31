//! A controller that streams a job's lines at a steady pace and touches nothing (no laser, no
//! serial port); one of the two [`Controller`]s. Pure: the caller passes the time since the
//! server's start with every call.

use std::time::Duration;

use curvyo_connector_core::{
    ControllerCommand, ControllerInfo, ErrorCode, Event, Feed, Job, Millimetres, check_frame,
};

use crate::controller::{Advance, Controller};
use crate::fake_jog::FakeHead;

/// How long the fake controller's homing cycle takes (`specs/0118` M6).
pub const FAKE_HOMING: Duration = Duration::from_secs(2);

/// The feed the fake traces a frame at, in mm/min (the frame text's own, `specs/0118` 25).
const FRAME_FEED: f64 = 3_000.0;

/// The text of the alarm the fake controller raises.
#[must_use]
pub fn alarm_text(line: u32) -> String {
    format!("Fake alarm at line {line}")
}

#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)] // independent flags of one run, each read on its own
struct Run {
    total: u32,
    /// Milliseconds the job has run, pauses not counted.
    ran_ms: u64,
    last: Duration,
    paused: bool,
    reported: u32,
    /// A frame: it moves the head and never raises the fake alarm.
    frame: bool,
    /// A restart from a line: the lines before it, counted as done.
    from: u32,
    /// The restart's travel to its line, in milliseconds of the run.
    travel_ms: u64,
    /// The travel is over (`EntryReached` was given).
    reached: bool,
    /// A looped frame: each lap's end raises `LapWritten` (ADR zc4t decision 5).
    looped: bool,
    /// `LapWritten` was raised and no `FrameLap` followed: the loop ends with this lap.
    lap_raised: bool,
}

/// The fake controller.
#[derive(Debug, Clone)]
pub struct FakeController {
    lines_per_second: u32,
    alarm_at_line: Option<u32>,
    run: Option<Run>,
    /// When the homing cycle ends; `None` while not homing.
    homing_until: Option<Duration>,
    /// The head, moved by jogs.
    head: FakeHead,
    /// When the go to point's pulse ends; `None` while none fires.
    pulse_until: Option<Duration>,
    /// A probing leg was asked for: the fake has no probe and refuses it at the next step.
    probe_asked: bool,
    /// The machine entry's `spindle` key: it stands for a mill, not a laser.
    spindle: bool,
}

impl FakeController {
    /// A controller that runs `lines_per_second` lines a second and, if asked, raises an alarm
    /// when the job reaches `alarm_at_line`.
    #[must_use]
    pub fn new(lines_per_second: u32, alarm_at_line: Option<u32>) -> Self {
        Self {
            lines_per_second,
            alarm_at_line,
            run: None,
            homing_until: None,
            head: FakeHead::default(),
            pulse_until: None,
            probe_asked: false,
            spindle: false,
        }
    }

    /// The fake of a mill: it reports the spindle mode.
    #[must_use]
    pub fn with_spindle(mut self, spindle: bool) -> Self {
        self.spindle = spindle;
        self
    }

    fn catch_up(run: &mut Run, at: Duration) {
        if !run.paused {
            let ran = at.saturating_sub(run.last);
            run.ran_ms += u64::try_from(ran.as_millis()).unwrap_or(u64::MAX);
        }
        run.last = at;
    }

    /// Takes a command of the job machine; `job_lines` is the number of lines of the held job.
    pub fn take(&mut self, command: &ControllerCommand, job_lines: u32, at: Duration) {
        match command {
            ControllerCommand::Start { .. } => {
                self.run = Some(Run {
                    total: job_lines,
                    ran_ms: 0,
                    last: at,
                    paused: false,
                    reported: 0,
                    frame: false,
                    from: 0,
                    travel_ms: 0,
                    reached: true,
                    looped: false,
                    lap_raised: false,
                });
            }
            ControllerCommand::StartAt {
                from_line, target, ..
            } => {
                let head = self.head.position();
                let to = [target[0].0, target[1].0];
                let distance = libm::hypot(to[0] - head[0], to[1] - head[1]);
                self.head.trace(&[to], FRAME_FEED, at);
                let from = from_line.saturating_sub(1);
                self.run = Some(Run {
                    total: job_lines,
                    ran_ms: 0,
                    last: at,
                    paused: false,
                    reported: from,
                    frame: false,
                    from,
                    travel_ms: u64::try_from(
                        Duration::from_secs_f64(distance / FRAME_FEED * 60.0).as_millis(),
                    )
                    .unwrap_or(u64::MAX),
                    reached: false,
                    looped: false,
                    lap_raised: false,
                });
            }
            ControllerCommand::Pause => {
                if let Some(run) = self.run.as_mut() {
                    Self::catch_up(run, at);
                    run.paused = true;
                }
            }
            ControllerCommand::Resume => {
                if let Some(run) = self.run.as_mut() {
                    Self::catch_up(run, at);
                    run.paused = false;
                }
            }
            ControllerCommand::Stop => {
                self.run = None;
                self.homing_until = None;
                self.pulse_until = None;
                self.head.cancel(at);
            }
            // A frame needs its text for the moves (`take_frame`), a go to point answers with its
            // target (`go_to`); the fake has no work offset to set (`specs/0161` 97).
            ControllerCommand::Unlock
            | ControllerCommand::Frame { .. }
            | ControllerCommand::FrameLap { .. }
            | ControllerCommand::GoTo { .. }
            | ControllerCommand::ChangeRanges(_)
            | ControllerCommand::ChangeLine(_)
            | ControllerCommand::ChangeOffsets
            | ControllerCommand::ChangeReplay { .. }
            | ControllerCommand::ResumePlanned { .. }
            | ControllerCommand::SetZero { .. }
            | ControllerCommand::SetPin { .. }
            | ControllerCommand::ReadSettings
            | ControllerCommand::ReadPoints
            | ControllerCommand::SetPoint { .. }
            | ControllerCommand::MovePath { .. }
            | ControllerCommand::WriteSettings { .. } => {}
            ControllerCommand::Pulse { length, .. } => {
                self.pulse_until = Some(at + length.duration());
            }
            ControllerCommand::Fire { dwell_ms, .. } => {
                self.pulse_until = Some(at + Duration::from_millis(u64::from(*dwell_ms)));
            }
            ControllerCommand::Probe { .. } => self.probe_asked = true,
            ControllerCommand::Home => self.homing_until = Some(at + FAKE_HOMING),
            ControllerCommand::Jog {
                axis,
                direction,
                distance,
                feed,
                ..
            } => self.head.step((*axis, *direction), distance.0, feed.0, at),
            ControllerCommand::JogHold {
                axis,
                direction,
                feed,
                ..
            } => self.head.hold((*axis, *direction), feed.0, at),
            ControllerCommand::JogCancel => self.head.cancel(at),
        }
    }

    /// A frame: the lines run at the pace of a job and the head traces their moves in the
    /// fake's own coordinates (machine origin at its homed corner, work offset 0).
    pub fn take_frame(&mut self, job: &Job, at: Duration) {
        let lines = u32::try_from(job.text.lines().count()).unwrap_or(u32::MAX);
        self.run = Some(Run {
            total: lines,
            ran_ms: 0,
            last: at,
            paused: false,
            reported: 0,
            frame: true,
            from: 0,
            travel_ms: 0,
            reached: true,
            looped: false,
            lap_raised: false,
        });
        if let Ok(moves) = check_frame(&job.text) {
            let head = self.head.position();
            let zero = [Millimetres(0.0); 2];
            let points: Vec<[f64; 2]> = moves
                .points([Millimetres(head[0]), Millimetres(head[1])], zero)
                .iter()
                .map(|p| [p[0].0, p[1].0])
                .collect();
            self.head.trace(&points, FRAME_FEED, at);
        }
    }

    /// The next lap of a looped frame: the run starts again with `job`'s lines, still looped.
    pub fn take_lap(&mut self, job: &Job, at: Duration) {
        if !self
            .run
            .is_some_and(|run| run.frame && run.looped && run.lap_raised)
        {
            return;
        }
        self.take_frame(job, at);
        if let Some(run) = self.run.as_mut() {
            run.looped = true;
        }
    }

    /// A go to point: the head moves straight along X, then Y, to `target` (the fake's own
    /// coordinates, no travel to clamp to); `JogEnded` at once when it is there already.
    pub fn go_to(&mut self, target: [Millimetres; 2], feed: Feed, at: Duration) -> Vec<Event> {
        self.head.trace(&[[target[0].0, target[1].0]], feed.0, at);
        let mut events = vec![Event::GoToTarget { target }];
        if !self.head.moving() {
            events.push(Event::JogEnded);
        }
        events
    }

    /// Lets time pass and returns the events that happened: the end of a homing, progress, the
    /// end of the job, or the alarm, after which the stream stops by itself.
    pub fn run_until(&mut self, at: Duration) -> Vec<Event> {
        if std::mem::take(&mut self.probe_asked) {
            return vec![Event::ProbeEnded(
                curvyo_connector_core::ProbeResult::Refused {
                    detail: "The fake controller cannot probe.".to_owned(),
                },
            )];
        }
        if self.pulse_until.is_some_and(|until| at >= until) {
            self.pulse_until = None;
            return vec![Event::PulseEnded];
        }
        if self.homing_until.is_some_and(|until| at >= until) {
            self.homing_until = None;
            let mut events = vec![Event::Homed];
            events.extend(self.head.home());
            return events;
        }
        let mut events = self.head.run_until(at);
        let Some(mut run) = self.run else {
            return events;
        };
        Self::catch_up(&mut run, at);
        if !run.reached && run.ran_ms >= run.travel_ms {
            run.reached = true;
            events.push(Event::EntryReached);
        }
        let moving = run.ran_ms.saturating_sub(run.travel_ms);
        let done = moving.saturating_mul(u64::from(self.lines_per_second)) / 1000;
        let done = u64::from(run.from).saturating_add(done);
        let mut line = u32::try_from(done.min(u64::from(run.total))).unwrap_or(run.total);
        let alarm = self
            .alarm_at_line
            .filter(|n| !run.frame && *n >= 1 && *n <= run.total && line >= *n);
        if let Some(n) = alarm {
            line = n;
        }
        if line != run.reported {
            run.reported = line;
            events.push(Event::Progress {
                line,
                elapsed_ms: run.ran_ms,
            });
        }
        if let Some(n) = alarm {
            events.push(Event::Alarm {
                text: alarm_text(n),
            });
            self.run = None;
        } else if line == run.total && run.looped && !run.lap_raised {
            // The lap's last line: the job machine appends the next lap or lets it end.
            run.lap_raised = true;
            events.push(Event::LapWritten);
            self.run = Some(run);
        } else if line == run.total {
            events.push(Event::JobFinished {
                elapsed_ms: run.ran_ms,
            });
            self.run = None;
        } else {
            self.run = Some(run);
        }
        events
    }
}

/// The fake controller's `$30`: frame power is capped at 50 on it.
pub const FAKE_S_MAX: u32 = 1_000;

impl Controller for FakeController {
    fn info(&self) -> Option<ControllerInfo> {
        use curvyo_connector_core::{Dialect, JobMode};
        Some(ControllerInfo {
            dialect_keys: None,
            name: "Fake controller".to_owned(),
            firmware: "curvyo-fake 0".to_owned(),
            dialect: Dialect::Gcode,
            mode: Some(if self.spindle {
                JobMode::Spindle
            } else {
                JobMode::Laser
            }),
            port: None,
            baud: None,
            settings: None,
        })
    }

    fn loops_frames(&self) -> bool {
        true
    }

    fn attach_events(&self) -> Vec<Event> {
        vec![
            Event::ControllerFacts(curvyo_connector_core::canonical::CanonicalFacts {
                family: curvyo_connector_core::canonical::Family::Grbl,
                s_max: Some(FAKE_S_MAX),
            }),
            Event::LaserModeOff(false),
            Event::LaserModeUnknown(false),
        ]
    }

    fn command(
        &mut self,
        command: &ControllerCommand,
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event> {
        match (command, job) {
            (ControllerCommand::Frame { looped, .. }, Some(job)) => {
                self.take_frame(job, at);
                if let Some(run) = self.run.as_mut() {
                    run.looped = *looped;
                }
                return Vec::new();
            }
            (ControllerCommand::FrameLap { .. }, Some(job)) => {
                self.take_lap(job, at);
                return Vec::new();
            }
            _ => {}
        }
        if let ControllerCommand::SetPin { line } = command {
            return crate::controller::pin_refused(line, "The fake controller");
        }
        if matches!(command, ControllerCommand::ReadSettings) {
            return vec![Event::SettingsNotAvailable];
        }
        if matches!(command, ControllerCommand::SetPoint { .. }) {
            return vec![Event::PointsDone {
                outcome: curvyo_connector_core::WriteOutcome::Refused {
                    text: "This controller has no stored points.".to_owned(),
                },
                line: String::new(),
                points: curvyo_connector_core::PointsTable::default(),
            }];
        }
        if matches!(command, ControllerCommand::ReadPoints) {
            return vec![Event::PointsNotRead(
                "This controller has no stored points.".to_owned(),
            )];
        }
        if matches!(command, ControllerCommand::MovePath { .. }) {
            return vec![Event::JogFailed {
                detail: "This controller has no stored points.".to_owned(),
            }];
        }
        if matches!(command, ControllerCommand::WriteSettings { .. }) {
            return vec![Event::SettingsWriteFailed {
                code: ErrorCode::NotAvailable,
                text: "This controller has no settings to write.".to_owned(),
            }];
        }
        if let ControllerCommand::GoTo { target, feed } = command {
            return self.go_to(*target, *feed, at);
        }
        let lines = job.map_or(0, |j| j.text.lines().count());
        self.take(command, u32::try_from(lines).unwrap_or(u32::MAX), at);
        Vec::new()
    }

    fn advance(&mut self, _read: &[u8], at: Duration) -> Advance {
        Advance {
            events: self.run_until(at),
            ..Advance::default()
        }
    }
}

#[cfg(test)]
mod tests;
