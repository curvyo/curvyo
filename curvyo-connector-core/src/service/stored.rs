//! `service.json` in the state directory: formats 1 and 2, which one a list needs, and how it
//! comes back after a restart (`specs/zxzg-machine-maintenance` MM10).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::history::{DoneEntry, HISTORY_LEN};
use super::measure::Measure;
use super::unit::{CutMm, DayCount, MetreCount};
use super::{
    Done, MAX_TASKS, RunSeconds, ServiceError, ServiceInterval, ServiceList, ServiceTask,
    ServiceUnit, check_name,
};

/// The newest format of `service.json` this build writes and reads.
pub const STORED_FORMAT: u32 = 2;

/// A task as format 1 (slice 1) writes it: Job hours only, the last Mark done only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskV1 {
    task_id: Uuid,
    name: String,
    interval: ServiceInterval,
    counted: RunSeconds,
    since: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_done: Option<Done>,
}

/// A task as format 2 writes it: its unit, the interval and counter in the unit's step (a Days
/// task stores `since_s` instead of a counter), its history and, for Cut metres, whether the last
/// job could not be measured.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskV2 {
    task_id: Uuid,
    name: String,
    unit: ServiceUnit,
    interval: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    counted: Option<u64>,
    since: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    since_s: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    history: Vec<DoneEntry>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unmeasured: bool,
}

/// `service.json` in one of its formats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum StoredService {
    /// Format 1: what the build of slice 1 reads.
    V1 {
        /// Always 1.
        format: u32,
        /// The tasks in the order they were added.
        tasks: Vec<TaskV1>,
    },
    /// Format 2: units and the history of ten.
    V2 {
        /// Always 2.
        format: u32,
        /// The tasks in the order they were added.
        tasks: Vec<TaskV2>,
    },
}

#[derive(Deserialize)]
struct Head {
    format: u32,
}

#[derive(Deserialize)]
struct Body<T> {
    #[serde(default = "Vec::new")]
    tasks: Vec<T>,
}

fn unreadable(error: &serde_json::Error) -> ServiceError {
    ServiceError::Unreadable(error.to_string())
}

impl StoredService {
    /// Reads the bytes of `service.json`: its `format` first, then the tasks of that format.
    ///
    /// # Errors
    /// [`ServiceError::Unreadable`] for bytes that are not such a file; [`ServiceError::Format`]
    /// for a format other than 1 and 2.
    pub fn from_json(bytes: &[u8]) -> Result<Self, ServiceError> {
        let head: Head = serde_json::from_slice(bytes).map_err(|e| unreadable(&e))?;
        match head.format {
            1 => {
                let body: Body<TaskV1> =
                    serde_json::from_slice(bytes).map_err(|e| unreadable(&e))?;
                Ok(Self::V1 {
                    format: 1,
                    tasks: body.tasks,
                })
            }
            2 => {
                let body: Body<TaskV2> =
                    serde_json::from_slice(bytes).map_err(|e| unreadable(&e))?;
                Ok(Self::V2 {
                    format: 2,
                    tasks: body.tasks,
                })
            }
            other => Err(ServiceError::Format(other)),
        }
    }

    /// The format number this file has.
    #[must_use]
    pub fn format(&self) -> u32 {
        match self {
            Self::V1 { format, .. } | Self::V2 { format, .. } => *format,
        }
    }
}

/// The task in format 1, when it fits: Job hours, and at most one entry of the current interval.
fn v1_of(task: &ServiceTask) -> Option<TaskV1> {
    let Measure::JobHours { interval, counted } = task.measure else {
        return None;
    };
    let last_done = match task.history.as_slice() {
        [] => None,
        [only] if only.interval == interval.tenths() => Some(Done {
            at: only.at.clone(),
            counted: RunSeconds(only.counted),
        }),
        _ => return None,
    };
    Some(TaskV1 {
        task_id: task.task_id,
        name: task.name.clone(),
        interval,
        counted,
        since: task.since.clone(),
        last_done,
    })
}

fn v2_of(task: &ServiceTask) -> TaskV2 {
    let (counted, since_s) = match task.measure {
        Measure::JobHours { counted, .. } | Measure::SpindleHours { counted, .. } => {
            (Some(counted.0), None)
        }
        Measure::Days { since_s, .. } => (None, Some(since_s)),
        Measure::CutMetres { counted, .. } => (Some(counted.0), None),
    };
    TaskV2 {
        task_id: task.task_id,
        name: task.name.clone(),
        unit: task.unit(),
        interval: task.measure.interval(),
        counted,
        since: task.since.clone(),
        since_s,
        history: task.history.clone(),
        unmeasured: task.measure.unmeasured(),
    }
}

fn task_of_v1(task: TaskV1) -> ServiceTask {
    let history = task
        .last_done
        .map(|done| DoneEntry {
            at: done.at,
            counted: done.counted.0,
            interval: task.interval.tenths(),
        })
        .into_iter()
        .collect();
    ServiceTask {
        task_id: task.task_id,
        name: task.name,
        measure: Measure::JobHours {
            interval: task.interval,
            counted: task.counted,
        },
        since: task.since,
        history,
    }
}

fn task_of_v2(task: TaskV2) -> Result<ServiceTask, ServiceError> {
    let measure = match task.unit {
        ServiceUnit::JobHours => Measure::JobHours {
            interval: ServiceInterval::from_tenths(task.interval)?,
            counted: RunSeconds(task.counted.ok_or(ServiceError::Unit)?),
        },
        ServiceUnit::SpindleHours => Measure::SpindleHours {
            interval: ServiceInterval::from_tenths(task.interval)?,
            counted: RunSeconds(task.counted.ok_or(ServiceError::Unit)?),
        },
        ServiceUnit::Days => Measure::Days {
            interval: DayCount::new(task.interval)?,
            since_s: task.since_s.ok_or(ServiceError::Unit)?,
        },
        ServiceUnit::CutMetres => Measure::CutMetres {
            interval: MetreCount::new(task.interval)?,
            counted: CutMm(task.counted.ok_or(ServiceError::Unit)?),
            unmeasured: task.unmeasured,
        },
        ServiceUnit::Unknown => return Err(ServiceError::Unit),
    };
    let mut history = task.history;
    history.truncate(HISTORY_LEN);
    Ok(ServiceTask {
        task_id: task.task_id,
        name: task.name,
        measure,
        since: task.since,
        history,
    })
}

impl ServiceList {
    /// The oldest format that keeps everything of this list: 1 while every task is Job hours with
    /// at most one history entry of its current interval, so the build of slice 1 still reads a
    /// connector that uses nothing newer; else 2.
    #[must_use]
    pub fn needed_format(&self) -> u32 {
        if self.tasks().iter().all(|t| v1_of(t).is_some()) {
            1
        } else {
            STORED_FORMAT
        }
    }

    /// The list as `service.json` keeps it, in [`ServiceList::needed_format`].
    #[must_use]
    pub fn stored(&self) -> StoredService {
        let v1: Option<Vec<TaskV1>> = self.tasks().iter().map(v1_of).collect();
        match v1 {
            Some(tasks) => StoredService::V1 { format: 1, tasks },
            None => StoredService::V2 {
                format: STORED_FORMAT,
                tasks: self.tasks().iter().map(v2_of).collect(),
            },
        }
    }

    /// Rebuilds the list from a stored file of format 1 or 2.
    ///
    /// # Errors
    /// [`ServiceError::Name`], a unit's range error, [`ServiceError::Unit`],
    /// [`ServiceError::TooMany`] or [`ServiceError::Duplicate`] for a file
    /// that breaks the rules (the caller keeps it as damaged).
    pub fn restore(stored: StoredService) -> Result<Self, ServiceError> {
        let tasks: Vec<ServiceTask> = match stored {
            StoredService::V1 { tasks, .. } => tasks.into_iter().map(task_of_v1).collect(),
            StoredService::V2 { tasks, .. } => tasks
                .into_iter()
                .map(task_of_v2)
                .collect::<Result<_, _>>()?,
        };
        if tasks.len() > MAX_TASKS {
            return Err(ServiceError::TooMany);
        }
        for (i, task) in tasks.iter().enumerate() {
            check_name(&task.name)?;
            if tasks[..i].iter().any(|t| t.task_id == task.task_id) {
                return Err(ServiceError::Duplicate(task.task_id));
            }
        }
        Ok(Self::from_tasks(tasks))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Now;
    use super::*;

    fn now(unix_s: i64) -> Now {
        Now {
            unix_s,
            text: format!("t{unix_s}"),
        }
    }

    fn round_trip(list: &ServiceList) -> ServiceList {
        let json = serde_json::to_string(&list.stored()).unwrap();
        ServiceList::restore(StoredService::from_json(json.as_bytes()).unwrap()).unwrap()
    }

    #[test]
    fn a_list_comes_back_as_it_was_stored_in_either_format() {
        let mut list = ServiceList::default();
        list.add(
            Uuid::from_u128(1),
            "Clean lens",
            ServiceUnit::JobHours,
            100,
            &now(0),
        )
        .unwrap();
        list.add_run(777);
        assert_eq!(list.needed_format(), 1);
        assert_eq!(round_trip(&list), list);
        list.add(
            Uuid::from_u128(2),
            "Exhaust",
            ServiceUnit::Days,
            30,
            &now(9),
        )
        .unwrap();
        assert_eq!(list.needed_format(), 2);
        assert_eq!(round_trip(&list), list);
    }

    #[test]
    fn ac24_format_2_is_needed_for_days_a_longer_history_or_an_older_interval() {
        let id = Uuid::from_u128(1);
        let mut list = ServiceList::default();
        list.add(id, "Clean lens", ServiceUnit::JobHours, 100, &now(0))
            .unwrap();
        list.add_run(10);
        list.mark_done(id, &now(1)).unwrap();
        assert_eq!(list.needed_format(), 1, "one entry of the current interval");
        list.edit(id, "Clean lens", 50).unwrap();
        assert_eq!(list.needed_format(), 2, "the entry's interval differs");
        list.edit(id, "Clean lens", 100).unwrap();
        list.add_run(10);
        list.mark_done(id, &now(2)).unwrap();
        assert_eq!(list.needed_format(), 2, "two entries");
    }

    #[test]
    fn another_format_or_a_broken_task_is_refused() {
        assert_eq!(
            StoredService::from_json(br#"{"format":3,"tasks":[]}"#),
            Err(ServiceError::Format(3))
        );
        assert!(matches!(
            StoredService::from_json(b"{not json"),
            Err(ServiceError::Unreadable(_))
        ));
        let bad = r#"{"format":1,"tasks":[{"task_id":"00000000-0000-0000-0000-000000000001","name":"","interval":10,"counted":0,"since":"t"}]}"#;
        let stored = StoredService::from_json(bad.as_bytes()).unwrap();
        assert_eq!(ServiceList::restore(stored), Err(ServiceError::Name));
        let zero = bad
            .replace("\"name\":\"\"", "\"name\":\"A\"")
            .replace("\"interval\":10", "\"interval\":0");
        assert!(StoredService::from_json(zero.as_bytes()).is_err());
        let days = r#"{"format":2,"tasks":[{"task_id":"00000000-0000-0000-0000-000000000001","name":"A","unit":"days","interval":4000,"since":"t","since_s":0}]}"#;
        let stored = StoredService::from_json(days.as_bytes()).unwrap();
        assert_eq!(ServiceList::restore(stored), Err(ServiceError::Days));
        let newer = days.replace("\"days\"", "\"stitches\"");
        let stored = StoredService::from_json(newer.as_bytes()).unwrap();
        assert_eq!(ServiceList::restore(stored), Err(ServiceError::Unit));
    }

    #[test]
    fn a_file_with_one_task_id_twice_is_refused() {
        let mut list = ServiceList::default();
        for n in 1..=2 {
            list.add(
                Uuid::from_u128(n),
                "Lens",
                ServiceUnit::JobHours,
                100,
                &now(0),
            )
            .unwrap();
        }
        let StoredService::V1 { format, mut tasks } = list.stored() else {
            panic!("format 1 expected");
        };
        tasks[1].task_id = Uuid::from_u128(1);
        assert_eq!(
            ServiceList::restore(StoredService::V1 { format, tasks }),
            Err(ServiceError::Duplicate(Uuid::from_u128(1)))
        );
    }
}
