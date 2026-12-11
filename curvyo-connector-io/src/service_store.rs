//! `service.json` in the state directory (`specs/zxzg-machine-maintenance` MM3): read at the
//! start; a file that cannot be read is kept as `service.json.damaged` and the connector starts
//! with no tasks. Writing goes through the job store's ordered writer thread.

use std::fs;
use std::path::Path;

use curvyo_connector_core::{ServiceList, StoredService};

/// The file in the state directory.
pub const SERVICE_FILE: &str = "service.json";
/// Where an unreadable file is kept.
pub const DAMAGED_FILE: &str = "service.json.damaged";

/// What a start found.
#[derive(Debug, Default)]
pub struct Loaded {
    /// The tasks that came back; none for a missing or damaged file.
    pub list: ServiceList,
    /// Why the file was dropped, for `admin.log`.
    pub dropped: Option<String>,
}

/// Reads `service.json`; a missing file is an empty list.
#[must_use]
pub fn load(state_dir: &Path) -> Loaded {
    let path = state_dir.join(SERVICE_FILE);
    let Ok(bytes) = fs::read(&path) else {
        return Loaded::default();
    };
    let restored = serde_json::from_slice::<StoredService>(&bytes)
        .map_err(|e| e.to_string())
        .and_then(|stored| ServiceList::restore(stored).map_err(|e| e.to_string()));
    match restored {
        Ok(list) => Loaded {
            list,
            dropped: None,
        },
        Err(detail) => {
            let _ = fs::rename(&path, state_dir.join(DAMAGED_FILE));
            Loaded {
                list: ServiceList::default(),
                dropped: Some(detail),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn a_missing_file_is_empty_and_a_good_one_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()).list.tasks().len(), 0);
        let mut list = ServiceList::default();
        list.add(Uuid::from_u128(1), "Clean lens", 100, "t")
            .unwrap();
        let json = serde_json::to_string(&list.stored()).unwrap();
        fs::write(dir.path().join(SERVICE_FILE), json).unwrap();
        let loaded = load(dir.path());
        assert_eq!(loaded.list, list);
        assert_eq!(loaded.dropped, None);
    }

    #[test]
    fn a_damaged_file_is_kept_aside_and_the_start_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(SERVICE_FILE), "{not json").unwrap();
        let loaded = load(dir.path());
        assert_eq!(loaded.list.tasks().len(), 0);
        assert!(loaded.dropped.is_some());
        assert!(dir.path().join(DAMAGED_FILE).exists());
        assert!(!dir.path().join(SERVICE_FILE).exists());
    }
}
