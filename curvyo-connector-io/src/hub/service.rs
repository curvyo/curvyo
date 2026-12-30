//! The hub's maintenance tasks (`specs/zxzg-machine-maintenance` MM2 to MM4, MM12 to MM14): job
//! time, spindle time and cut length counted from the state changes and the controller's progress,
//! `service.json` written on every change and once a minute while a job runs, and the push of the
//! units form to the connections that asked for the tasks (each session renders it for its client).

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ControllerCommand, CutRun, ErrorCode, Event, JobKind, JobMeter, Message, Now, Peer, RunClock,
    RunMeasure, ServiceError, ServiceList, ServiceUnit, State, Uuid,
};
use time::OffsetDateTime;

use super::{Hub, Inner};
use crate::admin_log::AdminEvent;
use crate::job_log::log_time;

/// How often the counters of a run in progress are written.
const CHECKPOINT: Duration = Duration::from_secs(60);
/// How many announced jobs keep their plotter step (as many as the hub remembers names of).
const STEPS: usize = 64;

/// The tasks, the clock and the connections that follow them.
pub(super) struct ServiceState {
    list: ServiceList,
    clock: RunClock,
    subscribers: Vec<Sender<Message>>,
    written: Duration,
    /// The day counts and due flags of the Days tasks the subscribers heard last.
    days_told: Vec<DayMark>,
    /// The plotter step `SubmitJob` carried, per announced job (never in `list.json`).
    steps: Vec<(Uuid, u32)>,
    /// The spindle time and cut length of the job that runs (MM13, MM14).
    meter: Option<JobMeter>,
}

/// A Days task's id, day count and due flag.
type DayMark = (Uuid, u64, bool);

fn day_marks(list: &ServiceList, now: &Now) -> Vec<DayMark> {
    list.tasks()
        .iter()
        .filter(|t| t.unit() == ServiceUnit::Days)
        .map(|t| (t.task_id, t.measure.counted(now), t.due(now)))
        .collect()
}

impl ServiceState {
    pub(super) fn new(list: ServiceList) -> Self {
        Self {
            list,
            clock: RunClock::default(),
            subscribers: Vec::new(),
            written: Duration::ZERO,
            days_told: Vec::new(),
            steps: Vec::new(),
            meter: None,
        }
    }
}

/// The connector's wall clock now, read once; the only place the tasks learn the date.
#[must_use]
pub fn wall_now() -> Now {
    let now = OffsetDateTime::now_utc();
    Now {
        unix_s: now.unix_timestamp(),
        text: log_time(now),
    }
}

fn refusal(error: &ServiceError) -> Message {
    let code = match error {
        ServiceError::Unknown(_) => ErrorCode::UnknownTask,
        // No call carries a file: `Format` and `Duplicate` come only from a restart.
        ServiceError::Name
        | ServiceError::Interval
        | ServiceError::Days
        | ServiceError::Metres
        | ServiceError::Unit
        | ServiceError::TooMany
        | ServiceError::NoId
        | ServiceError::Duplicate(_)
        | ServiceError::Format(_)
        | ServiceError::Unreadable(_) => ErrorCode::Malformed,
    };
    Message::Error {
        code,
        message: error.to_string(),
    }
}

impl Inner {
    /// Writes `service.json` and tells the connections that follow the tasks.
    fn service_changed(&mut self, at: Duration, now: &Now) {
        if !self.frozen {
            self.store.write_service(&self.service.list.stored());
        }
        self.service.written = at;
        self.service_push(now);
    }

    fn service_push(&mut self, now: &Now) {
        self.service.days_told = day_marks(&self.service.list, now);
        let message = self.service.list.message(now);
        self.service
            .subscribers
            .retain(|s| s.send(message.clone()).is_ok());
    }
}

impl Inner {
    /// An event before the machine takes it: the step of an announced job is kept, and the
    /// commands the controller reported done feed the running job's meter (acknowledged lines for
    /// GRBL, commands written for HPGL and GP-GL).
    pub(super) fn service_event(&mut self, event: &Event, at: Duration) {
        if let Event::Message(
            Message::SubmitJob {
                job_id, step_um, ..
            },
            _,
        ) = event
        {
            let steps = &mut self.service.steps;
            steps.retain(|(id, _)| id != job_id);
            if let Some(step) = step_um {
                steps.push((*job_id, *step));
                if steps.len() > STEPS {
                    steps.remove(0);
                }
            }
        }
        if let (Event::Progress { line, .. }, Some(meter)) = (event, self.service.meter.as_mut()) {
            meter.progress(*line, at);
        }
    }

    /// A command to the controller: `Start` or `StartAt` of a job makes its meter.
    pub(super) fn service_start(&mut self, command: &ControllerCommand) {
        let from_line = match command {
            ControllerCommand::StartAt { from_line, .. } => *from_line,
            ControllerCommand::Start { .. } => 0,
            ControllerCommand::Pause
            | ControllerCommand::Resume
            | ControllerCommand::Stop
            | ControllerCommand::Unlock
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
            | ControllerCommand::WriteSettings { .. }
            | ControllerCommand::Pulse { .. }
            | ControllerCommand::Fire { .. }
            | ControllerCommand::Probe { .. }
            | ControllerCommand::Home
            | ControllerCommand::Jog { .. }
            | ControllerCommand::JogHold { .. }
            | ControllerCommand::JogCancel => return,
        };
        let Some(job) = self.machine.held_job().filter(|j| j.kind == JobKind::Job) else {
            return;
        };
        let step = (self.service.steps.iter())
            .find(|(id, _)| *id == job.job_id)
            .map(|(_, step)| *step);
        let meter = JobMeter::new(job.dialect, step, job.text.clone(), from_line);
        self.service.meter = Some(meter);
    }

    /// What the job brought since the last call: `job_s` seconds of run time and the meter's
    /// spindle time and cut length up to `at`.
    fn service_take(&mut self, job_s: u64, at: Duration) -> RunMeasure {
        let (spindle_s, cut) = match self.service.meter.as_mut() {
            Some(meter) => meter.take(at),
            None => (0, CutRun::Unread),
        };
        RunMeasure {
            job_s,
            spindle_s,
            cut,
        }
    }

    /// Adds `run` to the tasks; whether a counter or a flag changed.
    fn service_add(&mut self, run: &RunMeasure) -> bool {
        if run.is_empty() || self.service.list.tasks().is_empty() {
            return false;
        }
        let before = self.service.list.clone();
        self.service.list.add_measure(run);
        self.service.list != before
    }

    /// A job state change: a run that just left `Running` adds its time; a job that ended adds
    /// what its meter read last and drops the meter.
    pub(super) fn service_observe(&mut self, before: State, at: Duration) {
        let after = self.machine.state();
        if let Some(meter) = self.service.meter.as_mut() {
            meter.observe(before, after, at);
        }
        let seconds = self.service.clock.observe(before, after, at);
        let ended =
            self.service.meter.is_some() && !matches!(after, State::Running | State::Paused);
        if seconds.is_none() && !ended {
            return;
        }
        let run = self.service_take(seconds.unwrap_or(0), at);
        if ended {
            self.service.meter = None;
        }
        if self.service_add(&run) {
            self.service_changed(at, &wall_now());
        }
    }

    /// While a job runs, the counters are written once a minute, so a power cut loses at most
    /// that; the clients hear of it only when a task became due.
    pub(super) fn service_checkpoint(&mut self, at: Duration) {
        if at.saturating_sub(self.service.written) < CHECKPOINT {
            return;
        }
        let Some(seconds) = self.service.clock.checkpoint(at) else {
            return;
        };
        let run = self.service_take(seconds, at);
        // The next checkpoint is a minute from now even when nothing changed, so the run clock
        // never hands out pieces too short to count.
        self.service.written = at;
        let now = wall_now();
        let due = self.service.list.due_count(&now);
        if !self.service_add(&run) {
            return;
        }
        if self.service.list.due_count(&now) == due {
            if !self.frozen {
                self.store.write_service(&self.service.list.stored());
            }
        } else {
            self.service_changed(at, &now);
        }
    }
}

impl Inner {
    /// Before the store freezes (an exit or reset that stops a job): the run so far is added and
    /// written now, as the frozen store would drop the count its end brings.
    pub(super) fn service_flush(&mut self, at: Duration) {
        let Some(seconds) = self.service.clock.checkpoint(at) else {
            return;
        };
        let run = self.service_take(seconds, at);
        if self.service_add(&run) {
            self.service_changed(at, &wall_now());
        }
    }
}

impl Hub {
    /// The tasks in the units form as the answer to `GetServiceTasks`, and the receiver of every
    /// change after.
    pub fn subscribe_service(&self) -> (Message, Receiver<Message>) {
        let mut inner = self.lock();
        let (sender, receiver) = channel();
        inner.service.subscribers.push(sender);
        (inner.service.list.message(&wall_now()), receiver)
    }

    /// An add, edit, remove or mark done of the paired client `peer` (the access table judged
    /// it already): `ServiceTasks` in the units form as the answer, or the refusal.
    pub fn service_call(&self, message: Message, peer: &Peer, now: Instant) -> Message {
        let mut inner = self.lock();
        let at = self.at(now);
        let wall = wall_now();
        match self.service_apply(&mut inner, message, peer, &wall) {
            Ok(true) => inner.service_changed(at, &wall),
            Ok(false) => {}
            Err(error) => return refusal(&error),
        }
        inner.service.list.message(&wall)
    }

    /// The minute tick (MM12): a Days task's count or due flag moves with the clock, without any
    /// event; the subscribers hear of it when one changed since they last heard. `wall` is the
    /// connector's clock (tests pass their own).
    pub fn service_tick(&self, wall: &Now) {
        let mut inner = self.lock();
        if day_marks(&inner.service.list, wall) != inner.service.days_told {
            inner.service_push(wall);
        }
    }

    /// Changes the list; whether anything changed.
    fn service_apply(
        &self,
        inner: &mut Inner,
        message: Message,
        peer: &Peer,
        now: &Now,
    ) -> Result<bool, ServiceError> {
        let list = &mut inner.service.list;
        let event = match message {
            Message::AddServiceTask { name, interval, .. } => {
                let (unit, value) = interval.parts();
                let id = crate::job_send::new_job_id().map_err(|_| ServiceError::NoId)?;
                list.add(id, &name, unit, value, now)?;
                let name = list.tasks().last().map(|t| t.name.clone()).unwrap_or(name);
                AdminEvent::ServiceAdded {
                    name,
                    interval: unit.interval_words(value),
                }
            }
            Message::EditServiceTask {
                task_id,
                name,
                interval,
                ..
            } => {
                let task = list
                    .tasks()
                    .iter()
                    .find(|t| t.task_id == task_id)
                    .ok_or(ServiceError::Unknown(task_id))?;
                let (unit, value) = interval.parts();
                // The interval must be of the task's unit (criterion 18: it never changes).
                if unit != task.unit() {
                    return Err(ServiceError::Unit);
                }
                list.edit(task_id, &name, value)?;
                let name = list
                    .tasks()
                    .iter()
                    .find(|t| t.task_id == task_id)
                    .map_or(name, |t| t.name.clone());
                AdminEvent::ServiceEdited {
                    name,
                    interval: unit.interval_words(value),
                }
            }
            Message::RemoveServiceTask { task_id, .. } => AdminEvent::ServiceRemoved {
                name: list.remove(task_id)?,
            },
            Message::MarkServiceDone { task_id, .. } => match list.mark_done(task_id, now)? {
                Some(reset) => AdminEvent::ServiceDone {
                    counter: reset.unit.counter_words(reset.counted),
                    name: reset.name,
                },
                None => return Ok(false),
            },
            _ => return Ok(false),
        };
        self.append_admin(inner, &peer.name, &event);
        Ok(true)
    }

    /// What a restart found: a dropped `service.json` is named in `admin.log`.
    pub(super) fn log_service_restore(&self, dropped: Option<&str>) {
        let Ok(inner) = self.inner.lock() else { return };
        if let Some(detail) = dropped {
            let event = AdminEvent::ServiceDropped {
                detail: detail.to_owned(),
            };
            self.append_admin(&inner, "", &event);
        }
    }
}
