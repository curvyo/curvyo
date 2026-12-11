//! What a task looks like on the socket: the entry of `ServiceTasks`, with `due` decided by the
//! connector so every client shows the same state.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Done, ServiceList, ServiceTask};

/// One task as a client sees it.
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

impl From<&ServiceTask> for ServiceEntry {
    fn from(task: &ServiceTask) -> Self {
        Self {
            task_id: task.task_id,
            name: task.name.clone(),
            interval_tenths: task.interval.tenths(),
            counted_s: task.counted.0,
            since: task.since.clone(),
            last_done: task.last_done.clone(),
            due: task.due(),
        }
    }
}

impl ServiceList {
    /// The entries a `ServiceTasks` message carries.
    #[must_use]
    pub fn entries(&self) -> Vec<ServiceEntry> {
        self.tasks().iter().map(ServiceEntry::from).collect()
    }
}
