//! What a task looks like on the socket: the units form of `ServiceTasks` for a connection that
//! asked for units, the slice-1 form (Job hours only) for every other, and the interval of a call
//! (`specs/zxzg-machine-maintenance` MM11). `due` is decided by the connector so every client
//! shows the same state.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::history::DoneEntry;
use super::unit::Now;
use super::{Done, RunSeconds, ServiceError, ServiceList, ServiceTask, ServiceUnit};
use crate::message::Message;

/// One task as a client of slice 1 sees it: Job hours only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceEntry {
    /// Its id.
    pub task_id: Uuid,
    /// Its name.
    pub name: String,
    /// The interval in tenths of an hour.
    pub interval_tenths: u32,
    /// The counter in seconds.
    pub counted_s: u64,
    /// When the count began (RFC 3339).
    pub since: String,
    /// The last Mark done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_done: Option<Done>,
    /// The counter has reached the interval.
    pub due: bool,
}

/// One task as a client that asked for units sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitEntry {
    /// Its id.
    pub task_id: Uuid,
    /// Its name.
    pub name: String,
    /// Its unit; a newer connector's unit reads as `Unknown`.
    pub unit: ServiceUnit,
    /// The interval in the unit's step: tenths of an hour, days, metres.
    pub interval: u32,
    /// The counter in the unit's step: seconds, whole days (derived from the connector's clock),
    /// millimetres.
    pub counted: u64,
    /// When the count began (RFC 3339).
    pub since: String,
    /// The last ten Mark done, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<DoneEntry>,
    /// The counter has reached the interval.
    pub due: bool,
    /// The last job on this connector could not be measured in this unit (Cut metres).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unmeasured: bool,
}

impl UnitEntry {
    fn of(task: &ServiceTask, now: &Now) -> Self {
        Self {
            task_id: task.task_id,
            name: task.name.clone(),
            unit: task.unit(),
            interval: task.measure.interval(),
            counted: task.measure.counted(now),
            since: task.since.clone(),
            history: task.history.clone(),
            due: task.due(now),
            unmeasured: task.measure.unmeasured(),
        }
    }

    /// The slice-1 entry of a Job hours task; `None` for any other unit, which an older app must
    /// never show as hours.
    fn legacy(&self) -> Option<ServiceEntry> {
        match self.unit {
            ServiceUnit::JobHours => Some(ServiceEntry {
                task_id: self.task_id,
                name: self.name.clone(),
                interval_tenths: self.interval,
                counted_s: self.counted,
                since: self.since.clone(),
                last_done: self.history.first().map(|d| Done {
                    at: d.at.clone(),
                    counted: RunSeconds(d.counted),
                }),
                due: self.due,
            }),
            ServiceUnit::SpindleHours
            | ServiceUnit::Days
            | ServiceUnit::CutMetres
            | ServiceUnit::Unknown => None,
        }
    }
}

impl ServiceList {
    /// The tasks at `now` as the units form of `ServiceTasks`.
    #[must_use]
    pub fn message(&self, now: &Now) -> Message {
        Message::ServiceTasks {
            units: true,
            tasks: Vec::new(),
            unit_tasks: self.tasks().iter().map(|t| UnitEntry::of(t, now)).collect(),
        }
    }
}

/// `message` as a connection that did not ask for units gets it: a units-form `ServiceTasks`
/// becomes the slice-1 form with its Job hours tasks only; anything else is unchanged.
#[must_use]
pub fn legacy_form(message: Message) -> Message {
    match message {
        Message::ServiceTasks {
            units: true,
            unit_tasks,
            ..
        } => Message::ServiceTasks {
            units: false,
            tasks: unit_tasks.iter().filter_map(UnitEntry::legacy).collect(),
            unit_tasks: Vec::new(),
        },
        other => other,
    }
}

/// The interval of an Add or Edit: the slice-1 `interval_tenths` (Job hours), or a `unit` with an
/// `interval` in its step. Exactly one of the two, else the frame is malformed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawInterval", into = "RawInterval")]
pub enum IntervalCall {
    /// `interval_tenths`: a Job hours interval as slice 1 sends it.
    Tenths(u32),
    /// `unit` and `interval`.
    Unit {
        /// The unit.
        unit: ServiceUnit,
        /// The interval in its step.
        interval: u32,
    },
}

impl IntervalCall {
    /// The unit and the interval in its step.
    #[must_use]
    pub fn parts(self) -> (ServiceUnit, u32) {
        match self {
            Self::Tenths(tenths) => (ServiceUnit::JobHours, tenths),
            Self::Unit { unit, interval } => (unit, interval),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct RawInterval {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    interval_tenths: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unit: Option<ServiceUnit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    interval: Option<u32>,
}

impl TryFrom<RawInterval> for IntervalCall {
    type Error = ServiceError;
    fn try_from(raw: RawInterval) -> Result<Self, ServiceError> {
        match (raw.interval_tenths, raw.unit, raw.interval) {
            (Some(tenths), None, None) => Ok(Self::Tenths(tenths)),
            (None, Some(unit), Some(interval)) => Ok(Self::Unit { unit, interval }),
            _ => Err(ServiceError::Unit),
        }
    }
}

impl From<IntervalCall> for RawInterval {
    fn from(call: IntervalCall) -> Self {
        match call {
            IntervalCall::Tenths(tenths) => Self {
                interval_tenths: Some(tenths),
                unit: None,
                interval: None,
            },
            IntervalCall::Unit { unit, interval } => Self {
                interval_tenths: None,
                unit: Some(unit),
                interval: Some(interval),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac27_an_older_app_gets_the_job_hours_tasks_only_with_the_newest_entry() {
        let now = Now {
            unix_s: 40 * 86_400,
            text: "t".into(),
        };
        let mut list = ServiceList::default();
        list.add(Uuid::from_u128(1), "Lens", ServiceUnit::JobHours, 1, &now)
            .unwrap();
        list.add(
            Uuid::from_u128(2),
            "Exhaust",
            ServiceUnit::Days,
            1,
            &Now {
                unix_s: 0,
                text: "s".into(),
            },
        )
        .unwrap();
        for n in 1..=2 {
            list.add_run(n * 100);
            list.mark_done(
                Uuid::from_u128(1),
                &Now {
                    unix_s: 0,
                    text: format!("d{n}"),
                },
            )
            .unwrap();
        }
        let Message::ServiceTasks { tasks, .. } = legacy_form(list.message(&now)) else {
            panic!("ServiceTasks expected");
        };
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].name, "Lens");
        assert_eq!(
            tasks[0].last_done,
            Some(Done {
                at: "d2".into(),
                counted: RunSeconds(200)
            })
        );
    }

    #[test]
    fn an_interval_is_tenths_or_a_unit_with_an_interval_never_both() {
        let tenths: IntervalCall = serde_json::from_str(r#"{"interval_tenths":5}"#).unwrap();
        assert_eq!(tenths.parts(), (ServiceUnit::JobHours, 5));
        let days: IntervalCall = serde_json::from_str(r#"{"unit":"days","interval":30}"#).unwrap();
        assert_eq!(days.parts(), (ServiceUnit::Days, 30));
        for bad in [
            r"{}",
            r#"{"unit":"days"}"#,
            r#"{"interval":3}"#,
            r#"{"interval_tenths":5,"unit":"days","interval":3}"#,
        ] {
            assert!(serde_json::from_str::<IntervalCall>(bad).is_err(), "{bad}");
        }
    }
}
