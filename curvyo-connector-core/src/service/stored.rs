//! `service.json` in the state directory and how it comes back after a restart.

use serde::{Deserialize, Serialize};

use super::{MAX_TASKS, ServiceError, ServiceList, ServiceTask, check_name};

/// The format of `service.json`.
pub const STORED_FORMAT: u32 = 1;

/// `service.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredService {
    /// The format of this file.
    pub format: u32,
    /// The tasks in the order they were added.
    #[serde(default)]
    pub tasks: Vec<ServiceTask>,
}

impl ServiceList {
    /// The list as `service.json` keeps it.
    #[must_use]
    pub fn stored(&self) -> StoredService {
        StoredService {
            format: STORED_FORMAT,
            tasks: self.tasks().to_vec(),
        }
    }

    /// Rebuilds the list from a stored file.
    ///
    /// # Errors
    /// [`ServiceError::Format`] for another format; [`ServiceError::Name`],
    /// [`ServiceError::TooMany`] or [`ServiceError::Duplicate`] for a file that breaks the rules
    /// (the caller keeps it as damaged).
    pub fn restore(stored: StoredService) -> Result<Self, ServiceError> {
        if stored.format != STORED_FORMAT {
            return Err(ServiceError::Format(stored.format));
        }
        if stored.tasks.len() > MAX_TASKS {
            return Err(ServiceError::TooMany);
        }
        for (i, task) in stored.tasks.iter().enumerate() {
            check_name(&task.name)?;
            if stored.tasks[..i].iter().any(|t| t.task_id == task.task_id) {
                return Err(ServiceError::Duplicate(task.task_id));
            }
        }
        Ok(Self::from_tasks(stored.tasks))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn a_list_comes_back_as_it_was_stored() {
        let mut list = ServiceList::default();
        list.add(
            Uuid::from_u128(1),
            "Clean lens",
            100,
            "2026-12-11T09:00:00Z",
        )
        .unwrap();
        list.add_run(777);
        let json = serde_json::to_string(&list.stored()).unwrap();
        let back: StoredService = serde_json::from_str(&json).unwrap();
        assert_eq!(ServiceList::restore(back).unwrap(), list);
    }

    #[test]
    fn another_format_or_a_broken_task_is_refused() {
        let newer = StoredService {
            format: 2,
            tasks: Vec::new(),
        };
        assert_eq!(ServiceList::restore(newer), Err(ServiceError::Format(2)));
        let bad = r#"{"format":1,"tasks":[{"task_id":"00000000-0000-0000-0000-000000000001","name":"","interval":10,"counted":0,"since":"t"}]}"#;
        let stored: StoredService = serde_json::from_str(bad).unwrap();
        assert_eq!(ServiceList::restore(stored), Err(ServiceError::Name));
        let zero = bad
            .replace("\"name\":\"\"", "\"name\":\"A\"")
            .replace("\"interval\":10", "\"interval\":0");
        assert!(serde_json::from_str::<StoredService>(&zero).is_err());
    }

    #[test]
    fn a_file_with_one_task_id_twice_is_refused() {
        let mut list = ServiceList::default();
        list.add(Uuid::from_u128(1), "Clean lens", 100, "t")
            .unwrap();
        list.add(Uuid::from_u128(2), "Clean mirrors", 100, "t")
            .unwrap();
        let mut stored = list.stored();
        stored.tasks[1].task_id = Uuid::from_u128(1);
        assert_eq!(
            ServiceList::restore(stored),
            Err(ServiceError::Duplicate(Uuid::from_u128(1)))
        );
    }
}
