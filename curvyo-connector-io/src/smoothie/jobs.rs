//! How the Smoothieware controller runs a job (`specs/bkdk` slice 3): it starts the run of
//! `job.rs` over the lines of `stream.rs`, feeds it what the board prints, and turns what the run
//! gives into bytes for the link and events for the job machine. While a run is in flight the
//! settings dialogue is refused, and a start is refused while the dialogue is.

use std::time::Duration;

use curvyo_connector_core::canonical::{CanonicalFacts, Family};
use curvyo_connector_core::{ControllerCommand, Event, Job, Millimetres};

use super::console;
use super::job::{self, Reply, Run};
use super::stream::Stream;
use super::{SmoothieController, Step};

/// The words of a settings step asked while a job runs.
pub(super) const BUSY_JOB: &str = "Smoothieware is busy with a job";
/// The words of a start while a settings step is in flight.
const BUSY_SETTINGS: &str = "Smoothieware is busy with its settings";
/// The blocks the planner holds (`planner_queue_size`, "32 - Default optimal size").
const PLANNER_BLOCKS: u32 = 32;
/// How often a halted board is asked whether it is still halted.
const ALARM_POLL: Duration = Duration::from_secs(1);
/// The console's `abort`, for the Stop of a held job.
const ABORT: &str = "abort\r\n";

impl SmoothieController {
    /// Start, Start at a line, Pause and Resume of a job.
    pub(super) fn job_command(
        &mut self,
        command: &ControllerCommand,
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event> {
        match command {
            ControllerCommand::Start { .. } => self.begin(job, None, at),
            ControllerCommand::StartAt {
                from_line, entry, ..
            } => self.begin(job, Some((*from_line, entry.as_slice())), at),
            ControllerCommand::Pause => self.with_run(Run::pause),
            ControllerCommand::Resume => self.with_run(|run| run.resume(at)),
            _ => Vec::new(),
        }
    }

    fn with_run(&mut self, turn: impl FnOnce(&mut Run) -> job::Out) -> Vec<Event> {
        match self.run.as_mut().map(turn) {
            Some(out) => self.take_out(out),
            None => Vec::new(),
        }
    }

    /// A run begins at `at` for `job`, from the whole text or from `from` with the `entry` lines
    /// before it (Continue).
    fn begin(
        &mut self,
        job: Option<&Job>,
        from: Option<(u32, &[String])>,
        at: Duration,
    ) -> Vec<Event> {
        let refuse = |text: &str| {
            vec![Event::StartRefused {
                text: text.to_owned(),
            }]
        };
        if self.run.is_some() {
            return Vec::new();
        }
        let Some(job) = job else {
            return refuse("No job to run");
        };
        if !self.link_up {
            return refuse(job::LINK_LOST);
        }
        if !matches!(self.step, Step::Idle) {
            return refuse(BUSY_SETTINGS);
        }
        if at < self.quiet_until {
            return refuse("Smoothieware is still stopping");
        }
        let (first, entry) = from.unwrap_or((1, &[]));
        match Stream::new(&job.text, entry, first) {
            Err(refused) => vec![Event::JobFailedWith {
                elapsed_ms: 0,
                detail: format!("Failed at line {}: {}", refused.line, refused.cause),
            }],
            Ok(stream) => {
                self.lines.clear();
                let (run, out) = Run::begin(stream, at);
                self.run = Some(run);
                self.take_out(out)
            }
        }
    }

    /// What a turn of the run gave: its bytes out, its events back, the halt and the quiet noted.
    fn take_out(&mut self, out: job::Out) -> Vec<Event> {
        self.out.extend_from_slice(&out.write);
        if out.quiet {
            self.quiet_until = self.now + job::QUIET;
            self.lines.clear();
        }
        if out.halted {
            self.alarmed = true;
            self.next_alarm_poll = self.now + ALARM_POLL;
        }
        if self.run.as_ref().is_some_and(Run::is_over) {
            self.run = None;
        }
        out.events
    }

    /// One turn with a job in flight or a halt to watch: the replies read, then the clock.
    pub(super) fn job_advance(&mut self, read: &[u8], at: Duration) -> Vec<Event> {
        let lines = self.lines.feed(read);
        if at < self.quiet_until {
            return Vec::new();
        }
        let mut events = Vec::new();
        for line in &lines {
            events.extend(self.position_events(line));
        }
        if self.run.is_some() {
            for line in &lines {
                let Some(run) = self.run.as_mut() else {
                    break;
                };
                let out = run.take(&Reply::parse(line), at);
                events.extend(self.take_out(out));
            }
            let out = self.run.as_mut().map(|run| run.tick(at));
            if let Some(out) = out {
                events.extend(self.take_out(out));
            }
        } else if self.alarmed && self.link_up {
            let cleared = lines.iter().any(|line| {
                matches!(Reply::parse(line), Reply::Status(word)
                    if !word.eq_ignore_ascii_case("alarm"))
            });
            if cleared {
                self.alarmed = false;
                events.push(Event::AlarmCleared);
            } else if at >= self.next_alarm_poll {
                self.out.push(b'?');
                self.next_alarm_poll = at + ALARM_POLL;
            }
        }
        events
    }

    /// The events a `?` report adds: where the head stands, when it moved since the last one.
    fn position_events(&mut self, line: &str) -> Vec<Event> {
        let Some((machine, work)) = job::position_of(line) else {
            return Vec::new();
        };
        let told = Some((machine, work));
        let same = |a: [Millimetres; 3], b: [Millimetres; 3]| {
            a.iter().zip(b).all(|(x, y)| (x.0 - y.0).abs() <= 0.001)
        };
        if self
            .told_position
            .is_some_and(|(m, w)| same(m, machine) && same(w, work))
        {
            return Vec::new();
        }
        self.told_position = told;
        let offset = [0, 1, 2].map(|i| Millimetres(machine[i].0 - work[i].0));
        vec![
            Event::MachinePosition {
                machine: Some(machine),
                offset: Some(offset),
            },
            Event::Position(work),
        ]
    }

    /// Stop: the run's own, or the halt of a Stop with no job of ours (S10b).
    pub(super) fn stop_command(&mut self, at: Duration) -> Vec<Event> {
        if let Some(out) = self.run.as_mut().map(|run| run.stop(at)) {
            return self.take_out(out);
        }
        if self.link_up {
            self.out.extend_from_slice(console::STOP.as_bytes());
        }
        Vec::new()
    }

    /// The Stop of a held job that never started: `abort` stops what a `play` runs, keeps the
    /// position and does not halt an idle board (S3j-C4); nothing is sent while a step is in
    /// flight, its answer would be mistaken for the `ok`.
    pub(super) fn abort_held_job(&mut self, at: Duration) {
        self.now = at;
        if self.link_up && self.run.is_none() && matches!(self.step, Step::Idle) {
            self.out.extend_from_slice(ABORT.as_bytes());
        }
    }

    /// The link was lost: a run in flight ends interrupted, a halt is not watched any more.
    pub(super) fn job_lost(&mut self) -> Vec<Event> {
        self.alarmed = false;
        self.told_position = None;
        let at = self.now;
        match self.run.as_mut().map(|run| run.lost(at)) {
            Some(out) => self.take_out(out),
            None => Vec::new(),
        }
    }

    /// What the controller tells the job machine when its link opens: its family (a canonical
    /// job is translated for it), its planner, and that it never reports homing.
    pub(super) fn link_events(&mut self) -> Vec<Event> {
        self.lines.clear();
        vec![
            Event::ControllerFacts(CanonicalFacts {
                family: Family::Smoothie,
                s_max: None,
            }),
            Event::Planner {
                blocks: PLANNER_BLOCKS,
            },
            Event::HomingEnabled(Some(false)),
            Event::Travel(None),
        ]
    }
}
