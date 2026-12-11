//! The maintenance tasks of one connector: their units, validation, counters and the rules that
//! change them (`specs/zxzg-machine-maintenance` slice 1), with no clock, no rng and no I/O.

mod clock;
mod stored;
mod wire;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub use clock::RunClock;
pub use stored::StoredService;
pub use wire::ServiceEntry;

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
    #[error("service.json has format {0}, this version reads 1.")]
    Format(u32),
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

/// The state of a task when its counter was last reset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {
    /// When, an RFC 3339 stamp the caller passed in.
    pub at: String,
    /// What the counter read then.
    pub counted: RunSeconds,
}

/// One maintenance task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceTask {
    /// Its id.
    pub task_id: Uuid,
    /// Its name, 1 to 60 characters.
    pub name: String,
    /// After how much job time it is due.
    pub interval: ServiceInterval,
    /// The job time counted since the last reset.
    pub counted: RunSeconds,
    /// When the count began: added, or last marked done (RFC 3339).
    pub since: String,
    /// The last Mark done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_done: Option<Done>,
}

impl ServiceTask {
    /// The counter has reached the interval.
    #[must_use]
    pub fn due(&self) -> bool {
        self.counted.0 >= self.interval.seconds()
    }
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

    /// How many tasks are due.
    #[must_use]
    pub fn due_count(&self) -> usize {
        self.tasks.iter().filter(|t| t.due()).count()
    }

    fn position(&self, task_id: Uuid) -> Result<usize, ServiceError> {
        self.tasks
            .iter()
            .position(|t| t.task_id == task_id)
            .ok_or(ServiceError::Unknown(task_id))
    }

    /// Adds a task with a counter at 0, counting from `now`.
    ///
    /// # Errors
    /// [`ServiceError::Name`], [`ServiceError::Interval`], [`ServiceError::TooMany`].
    pub fn add(
        &mut self,
        task_id: Uuid,
        name: &str,
        interval_tenths: u32,
        now: &str,
    ) -> Result<(), ServiceError> {
        let name = check_name(name)?;
        let interval = ServiceInterval::from_tenths(interval_tenths)?;
        if self.tasks.len() >= MAX_TASKS {
            return Err(ServiceError::TooMany);
        }
        self.tasks.push(ServiceTask {
            task_id,
            name,
            interval,
            counted: RunSeconds(0),
            since: now.to_owned(),
            last_done: None,
        });
        Ok(())
    }

    /// Changes name and interval; the counter stays, so due is judged again at once.
    ///
    /// # Errors
    /// As [`ServiceList::add`], and [`ServiceError::Unknown`].
    pub fn edit(
        &mut self,
        task_id: Uuid,
        name: &str,
        interval_tenths: u32,
    ) -> Result<(), ServiceError> {
        let name = check_name(name)?;
        let interval = ServiceInterval::from_tenths(interval_tenths)?;
        let at = self.position(task_id)?;
        self.tasks[at].name = name;
        self.tasks[at].interval = interval;
        Ok(())
    }

    /// Takes a task out; its name, for the log.
    ///
    /// # Errors
    /// [`ServiceError::Unknown`].
    pub fn remove(&mut self, task_id: Uuid) -> Result<String, ServiceError> {
        let at = self.position(task_id)?;
        Ok(self.tasks.remove(at).name)
    }

    /// Resets the counter to 0 and records the reset. `None` when the counter was 0 already:
    /// nothing changes then. Otherwise the task's name and the counter it had.
    ///
    /// # Errors
    /// [`ServiceError::Unknown`].
    pub fn mark_done(
        &mut self,
        task_id: Uuid,
        now: &str,
    ) -> Result<Option<(String, RunSeconds)>, ServiceError> {
        let at = self.position(task_id)?;
        let task = &mut self.tasks[at];
        if task.counted.0 == 0 {
            return Ok(None);
        }
        let counted = task.counted;
        task.last_done = Some(Done {
            at: now.to_owned(),
            counted,
        });
        task.counted = RunSeconds(0);
        now.clone_into(&mut task.since);
        Ok(Some((task.name.clone(), counted)))
    }

    /// Adds `seconds` of job time to every task.
    pub fn add_run(&mut self, seconds: u64) {
        for task in &mut self.tasks {
            task.counted = RunSeconds(task.counted.0.saturating_add(seconds));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn one(interval_tenths: u32) -> ServiceList {
        let mut list = ServiceList::default();
        list.add(id(1), "Clean lens", interval_tenths, "2026-12-11T09:00:00Z")
            .unwrap();
        list
    }

    #[test]
    fn six_minutes_read_as_a_tenth_of_an_hour_and_three_minutes_too() {
        assert_eq!(RunSeconds(360).tenths(), 1);
        assert_eq!(RunSeconds(180).tenths(), 1);
        assert_eq!(RunSeconds(179).tenths(), 0);
        assert_eq!(RunSeconds(0).tenths(), 0);
    }

    #[test]
    fn a_task_is_due_at_the_interval_and_keeps_the_overshoot() {
        let mut list = one(100); // 10 h
        list.add_run(36_000 - 1);
        assert!(!list.tasks()[0].due());
        assert_eq!(list.due_count(), 0);
        list.add_run(1);
        assert!(list.tasks()[0].due());
        list.add_run(8_640); // 2.4 h more
        assert_eq!(list.tasks()[0].counted.tenths(), 124);
        assert_eq!(list.due_count(), 1);
    }

    #[test]
    fn lowering_the_interval_judges_due_again_and_keeps_the_counter() {
        let mut list = one(500);
        list.add_run(12 * 3600);
        assert!(!list.tasks()[0].due());
        list.edit(id(1), "Clean lens", 100).unwrap();
        assert!(list.tasks()[0].due());
        assert_eq!(list.tasks()[0].counted, RunSeconds(43_200));
    }

    #[test]
    fn mark_done_resets_and_a_second_mark_done_changes_nothing() {
        let mut list = one(100);
        list.add_run(40_000);
        let first = list.mark_done(id(1), "2026-12-12T10:00:00Z").unwrap();
        assert_eq!(first, Some(("Clean lens".to_owned(), RunSeconds(40_000))));
        let task = &list.tasks()[0];
        assert_eq!(task.counted, RunSeconds(0));
        assert_eq!(task.since, "2026-12-12T10:00:00Z");
        assert_eq!(task.last_done.as_ref().unwrap().counted, RunSeconds(40_000));
        assert!(!task.due());
        let before = list.clone();
        assert_eq!(list.mark_done(id(1), "2026-12-13T10:00:00Z").unwrap(), None);
        assert_eq!(list, before);
    }

    #[test]
    fn names_are_trimmed_and_one_to_sixty_characters() {
        assert_eq!(check_name("  Lens ").unwrap(), "Lens");
        assert_eq!(check_name("   "), Err(ServiceError::Name));
        assert_eq!(check_name(&"x".repeat(60)).unwrap().len(), 60);
        assert_eq!(check_name(&"x".repeat(61)), Err(ServiceError::Name));
        assert_eq!(check_name(&"ä".repeat(60)).unwrap().chars().count(), 60);
    }

    #[test]
    fn intervals_are_a_tenth_to_one_hundred_thousand_hours() {
        assert_eq!(ServiceInterval::from_tenths(0), Err(ServiceError::Interval));
        assert!(ServiceInterval::from_tenths(1).is_ok());
        assert!(ServiceInterval::from_tenths(1_000_000).is_ok());
        assert_eq!(
            ServiceInterval::from_tenths(1_000_001),
            Err(ServiceError::Interval)
        );
        assert_eq!(ServiceInterval::from_tenths(100).unwrap().seconds(), 36_000);
    }

    #[test]
    fn a_thirty_third_task_is_refused_and_an_unknown_id_is_named() {
        let mut list = ServiceList::default();
        for n in 0..32 {
            list.add(id(n), "Task", 10, "t").unwrap();
        }
        assert_eq!(
            list.add(id(99), "Task", 10, "t"),
            Err(ServiceError::TooMany)
        );
        assert_eq!(list.remove(id(77)), Err(ServiceError::Unknown(id(77))));
        assert_eq!(list.remove(id(3)).unwrap(), "Task");
        assert_eq!(list.tasks().len(), 31);
    }

    #[test]
    fn an_invalid_add_changes_nothing() {
        let mut list = ServiceList::default();
        assert_eq!(list.add(id(1), "", 10, "t"), Err(ServiceError::Name));
        assert_eq!(list.add(id(1), "A", 0, "t"), Err(ServiceError::Interval));
        assert_eq!(list.tasks().len(), 0);
    }
}
