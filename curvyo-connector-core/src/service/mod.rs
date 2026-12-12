//! The maintenance tasks of one connector and the rules that change them
//! (`specs/zxzg-machine-maintenance` slices 1 to 3), with no clock, no rng and no I/O.

mod clock;
mod cut_length;
mod history;
mod measure;
mod meter;
mod spindle;
mod stored;
mod unit;
mod wire;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub use clock::RunClock;
pub use cut_length::{CutMeter, HPGL_STEP_UM};
pub use history::{DoneEntry, HISTORY_LEN};
pub use measure::{CutRun, Measure, RunMeasure};
pub use meter::JobMeter;
pub use spindle::SpindleClock;
pub use stored::StoredService;
pub use unit::{
    CutMm, DayCount, MAX_DAYS, MAX_METRES, MIN_DAYS, MIN_METRES, MetreCount, Now, ServiceUnit,
    days_since,
};
pub use wire::{IntervalCall, ServiceEntry, UnitEntry, legacy_form};

/// The most tasks one connector keeps.
pub const MAX_TASKS: usize = 32;
/// The longest task name, in characters.
pub const MAX_NAME: usize = 60;
/// The shortest interval, in tenths of an hour (0.1 h).
pub const MIN_TENTHS: u32 = 1;
/// The longest interval, in tenths of an hour (100,000 h).
pub const MAX_TENTHS: u32 = 1_000_000;
/// Seconds in a tenth of an hour.
const TENTH_SECONDS: u64 = 360;

/// Why a task call was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ServiceError {
    /// The name is empty or longer than 60 characters.
    #[error("Enter a name of 1 to 60 characters.")]
    Name,
    /// The interval is outside 0.1 to 100,000 h.
    #[error("Interval is 0.1 to 100,000 h.")]
    Interval,
    /// The interval of a Days task is outside 1 to 3,650.
    #[error("Interval is 1 to 3,650 days.")]
    Days,
    /// The interval of a Cut metres task is outside 1 to 1,000,000.
    #[error("Interval is 1 to 1,000,000 m.")]
    Metres,
    /// The unit is one this connector does not count, or the call names no interval it can read.
    #[error("This connector does not count tasks in this unit.")]
    Unit,
    /// The connector holds 32 tasks already.
    #[error("A connector keeps at most 32 tasks.")]
    TooMany,
    /// No task has this id.
    #[error("No task has this id.")]
    Unknown(Uuid),
    /// The stored file holds this task id twice.
    #[error("service.json holds task {0} twice.")]
    Duplicate(Uuid),
    /// No random task id could be made.
    #[error("No task id could be made; try again.")]
    NoId,
    /// The stored file is of a format this version does not read.
    #[error("service.json has format {0}, this version reads 1 and 2.")]
    Format(u32),
    /// The stored file is not the JSON of a task list.
    #[error("service.json cannot be read: {0}")]
    Unreadable(String),
}

/// An interval in whole tenths of an hour, 0.1 to 100,000 h.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct ServiceInterval(u32);

impl ServiceInterval {
    /// An interval of `tenths` tenths of an hour.
    ///
    /// # Errors
    /// [`ServiceError::Interval`] outside 1 to 1,000,000.
    pub fn from_tenths(tenths: u32) -> Result<Self, ServiceError> {
        if (MIN_TENTHS..=MAX_TENTHS).contains(&tenths) {
            Ok(Self(tenths))
        } else {
            Err(ServiceError::Interval)
        }
    }

    /// The interval in tenths of an hour.
    #[must_use]
    pub fn tenths(self) -> u32 {
        self.0
    }

    /// The interval in seconds.
    #[must_use]
    pub fn seconds(self) -> u64 {
        u64::from(self.0) * TENTH_SECONDS
    }
}

impl TryFrom<u32> for ServiceInterval {
    type Error = ServiceError;
    fn try_from(tenths: u32) -> Result<Self, ServiceError> {
        Self::from_tenths(tenths)
    }
}

impl From<ServiceInterval> for u32 {
    fn from(interval: ServiceInterval) -> u32 {
        interval.0
    }
}

/// Seconds of job time a counter holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunSeconds(pub u64);

impl RunSeconds {
    /// The counter in tenths of an hour, rounded half up (3 min reads 0.1 h).
    #[must_use]
    pub fn tenths(self) -> u64 {
        (self.0 + TENTH_SECONDS / 2) / TENTH_SECONDS
    }
}

/// The name of a task, trimmed.
///
/// # Errors
/// [`ServiceError::Name`] when it has no characters or more than 60.
pub fn check_name(name: &str) -> Result<String, ServiceError> {
    let name = name.trim();
    let count = name.chars().count();
    if count == 0 || count > MAX_NAME || name.chars().any(char::is_control) {
        return Err(ServiceError::Name);
    }
    Ok(name.to_owned())
}

/// The last Mark done as slice 1 keeps it: in `service.json` format 1 and in the `ServiceTasks`
/// entry of a connection that did not ask for units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {
    /// When, an RFC 3339 stamp the caller passed in.
    pub at: String,
    /// What the counter read then.
    pub counted: RunSeconds,
}

/// One maintenance task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceTask {
    /// Its id.
    pub task_id: Uuid,
    /// Its name, 1 to 60 characters.
    pub name: String,
    /// Its unit, interval and counter.
    pub measure: Measure,
    /// When the count began: added, or last marked done (RFC 3339).
    pub since: String,
    /// The last ten Mark done, newest first.
    pub history: Vec<DoneEntry>,
}

impl ServiceTask {
    /// Its unit.
    #[must_use]
    pub fn unit(&self) -> ServiceUnit {
        self.measure.unit()
    }

    /// The counter has reached the interval at `now`.
    #[must_use]
    pub fn due(&self, now: &Now) -> bool {
        self.measure.due(now)
    }
}

/// What a Mark done reset, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reset {
    /// The task's name.
    pub name: String,
    /// Its unit.
    pub unit: ServiceUnit,
    /// The counter it had, in the unit's step.
    pub counted: u64,
}

/// The tasks of one connector, in the order they were added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServiceList {
    tasks: Vec<ServiceTask>,
}

impl ServiceList {
    /// A list of already checked tasks (the restart path).
    pub(crate) fn from_tasks(tasks: Vec<ServiceTask>) -> Self {
        Self { tasks }
    }

    /// The tasks.
    #[must_use]
    pub fn tasks(&self) -> &[ServiceTask] {
        &self.tasks
    }

    /// How many tasks are due at `now`.
    #[must_use]
    pub fn due_count(&self, now: &Now) -> usize {
        self.tasks.iter().filter(|t| t.due(now)).count()
    }

    fn position(&self, task_id: Uuid) -> Result<usize, ServiceError> {
        self.tasks
            .iter()
            .position(|t| t.task_id == task_id)
            .ok_or(ServiceError::Unknown(task_id))
    }

    /// Adds a task of `unit` with `interval` in the unit's step and a counter at 0, counting from
    /// `now`. The unit is fixed from here on.
    ///
    /// # Errors
    /// [`ServiceError::Name`], the unit's range error ([`ServiceError::Interval`],
    /// [`ServiceError::Days`], [`ServiceError::Metres`]), [`ServiceError::Unit`],
    /// [`ServiceError::TooMany`].
    pub fn add(
        &mut self,
        task_id: Uuid,
        name: &str,
        unit: ServiceUnit,
        interval: u32,
        now: &Now,
    ) -> Result<(), ServiceError> {
        let name = check_name(name)?;
        let measure = Measure::new(unit, interval, now)?;
        if self.tasks.len() >= MAX_TASKS {
            return Err(ServiceError::TooMany);
        }
        self.tasks.push(ServiceTask {
            task_id,
            name,
            measure,
            since: now.text.clone(),
            history: Vec::new(),
        });
        Ok(())
    }

    /// Changes name and interval (in the task's own unit step); the counter stays, so due is
    /// judged again at once.
    ///
    /// # Errors
    /// [`ServiceError::Name`], the interval's range error, [`ServiceError::Unknown`].
    pub fn edit(&mut self, task_id: Uuid, name: &str, interval: u32) -> Result<(), ServiceError> {
        let name = check_name(name)?;
        let at = self.position(task_id)?;
        let mut measure = self.tasks[at].measure;
        measure.set_interval(interval)?;
        self.tasks[at].name = name;
        self.tasks[at].measure = measure;
        Ok(())
    }

    /// Takes a task out with its history; its name, for the log.
    ///
    /// # Errors
    /// [`ServiceError::Unknown`].
    pub fn remove(&mut self, task_id: Uuid) -> Result<String, ServiceError> {
        let at = self.position(task_id)?;
        Ok(self.tasks.remove(at).name)
    }

    /// Resets the counter to 0 from `now` and keeps an entry in the history. `None` when the
    /// counter was 0 already: nothing changes then and nothing is kept.
    ///
    /// # Errors
    /// [`ServiceError::Unknown`].
    pub fn mark_done(&mut self, task_id: Uuid, now: &Now) -> Result<Option<Reset>, ServiceError> {
        let at = self.position(task_id)?;
        let task = &mut self.tasks[at];
        let counted = task.measure.counted(now);
        if counted == 0 {
            return Ok(None);
        }
        history::record(
            &mut task.history,
            DoneEntry {
                at: now.text.clone(),
                counted,
                interval: task.measure.interval(),
            },
        );
        task.measure.reset(now);
        now.text.clone_into(&mut task.since);
        Ok(Some(Reset {
            name: task.name.clone(),
            unit: task.unit(),
            counted,
        }))
    }

    /// Adds `seconds` of job time to every Job hours task.
    pub fn add_run(&mut self, seconds: u64) {
        self.add_measure(&RunMeasure::job(seconds));
    }

    /// Adds what a stretch of a job brought: each task takes its unit's part.
    pub fn add_measure(&mut self, run: &RunMeasure) {
        for task in &mut self.tasks {
            task.measure.add_run(run);
        }
    }
}

#[cfg(test)]
mod tests;
