//! The `machine-config.json` file in the state directory (`specs/bkdk-canonical-machine-interface`
//! S1b-C2, S1b-C28, ADR x7wr decision 3): read at the start, written atomically before the answer.
//! A file that is no JSON object, or has no readable header, is kept as `machine-config.json.damaged` and the connector starts
//! with no config; a file of a newer format is held as it is and never rewritten (S1b-C6).

use std::fs;
use std::path::Path;

use curvyo_connector_core::machine_config::{self, Held};

use crate::config_file::sync_dir;
use crate::identity::{make_dir, write_private};

/// The file in the state directory; a Reset keeps it (Frage 2xpa B).
pub const MACHINE_CONFIG_FILE: &str = "machine-config.json";
/// Where an unreadable file is kept.
pub const DAMAGED_FILE: &str = "machine-config.json.damaged";

/// What a start found.
#[derive(Debug, Default)]
pub struct Loaded {
    /// The stored file; none for a missing or damaged one.
    pub held: Option<Held>,
    /// Why the file was dropped, for `admin.log`.
    pub dropped: Option<String>,
}

/// Reads `machine-config.json`; a missing file is no config.
#[must_use]
pub fn load(state_dir: &Path) -> Loaded {
    let path = state_dir.join(MACHINE_CONFIG_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Loaded::default(),
        // Unreadable now, perhaps readable later: nothing is moved, nothing is held.
        Err(e) => {
            return Loaded {
                held: None,
                dropped: Some(e.to_string()),
            };
        }
    };
    match machine_config::load(&bytes) {
        Ok(held) => Loaded {
            held: Some(held),
            dropped: None,
        },
        Err(detail) => {
            let _ = fs::rename(&path, state_dir.join(DAMAGED_FILE));
            Loaded {
                held: None,
                dropped: Some(detail.to_string()),
            }
        }
    }
}

/// Writes the file (a temporary file, sync, rename, sync of the directory).
///
/// # Errors
/// The I/O error; nothing was stored.
pub fn write(state_dir: &Path, text: &str) -> std::io::Result<()> {
    make_dir(state_dir)?;
    write_private(&state_dir.join(MACHINE_CONFIG_FILE), text.as_bytes())?;
    sync_dir(state_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_no_config_and_a_written_one_comes_back_with_its_base() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path()).held.is_none());
        let text = "{\n  \"format\": 1\n}\n";
        write(dir.path(), text).unwrap();
        let held = load(dir.path()).held.unwrap();
        assert_eq!(
            held.base,
            curvyo_connector_core::machine_config::load(text.as_bytes())
                .unwrap()
                .base
        );
        assert_eq!(held.newer, None);
    }

    #[test]
    fn a_damaged_file_is_kept_aside_and_the_start_has_no_config() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(MACHINE_CONFIG_FILE), "{not json").unwrap();
        let loaded = load(dir.path());
        assert!(loaded.held.is_none());
        assert!(loaded.dropped.is_some());
        assert!(dir.path().join(DAMAGED_FILE).exists());
        assert!(!dir.path().join(MACHINE_CONFIG_FILE).exists());
    }

    #[test]
    fn a_file_with_a_value_this_release_refuses_is_held_and_not_moved() {
        let dir = tempfile::tempdir().unwrap();
        let text = "{\"format\":1,\"spindle\":{\"dialect\":\"mill-grbl\",\"drawbar\":1}}";
        fs::write(dir.path().join(MACHINE_CONFIG_FILE), text).unwrap();
        let loaded = load(dir.path());
        assert!(loaded.held.unwrap().unreadable);
        assert_eq!(
            fs::read_to_string(dir.path().join(MACHINE_CONFIG_FILE)).unwrap(),
            text
        );
        assert!(!dir.path().join(DAMAGED_FILE).exists());
    }

    #[test]
    fn a_file_of_a_newer_format_is_held_and_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let text = "{\"format\":7,\"future\":true}";
        fs::write(dir.path().join(MACHINE_CONFIG_FILE), text).unwrap();
        let loaded = load(dir.path());
        assert_eq!(loaded.held.unwrap().newer, Some(7));
        assert_eq!(
            fs::read_to_string(dir.path().join(MACHINE_CONFIG_FILE)).unwrap(),
            text
        );
        assert!(!dir.path().join(DAMAGED_FILE).exists());
    }
}
