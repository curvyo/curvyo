//! The connector's stored records in the state directory, `machine-config.json` and `tool-table.json`
//! (`specs/bkdk-canonical-machine-interface` S1b-C2, S1b-C28, ADR x7wr decision 3; `specs/cac8` criterion 28):
//! read at the start, written atomically before the answer. A file that does not read is kept as
//! `<name>.damaged` and the connector starts with none; a file of a newer format is held as it is and never
//! rewritten (S1b-C6).

use std::fs;
use std::path::Path;

use crate::config_file::sync_dir;
use crate::identity::write_private;

/// One stored record: its file in the state directory (a Reset keeps it, Frage 2xpa B) and where an
/// unreadable file is kept.
#[derive(Debug, Clone, Copy)]
pub struct Record {
    /// The file name.
    pub file: &'static str,
    /// The name an unreadable file is moved to.
    pub damaged: &'static str,
}

/// The machine config.
pub const MACHINE_CONFIG: Record = Record {
    file: "machine-config.json",
    damaged: "machine-config.json.damaged",
};
/// The machine's tool table (`specs/cac8` slice 4).
pub const TOOL_TABLE: Record = Record {
    file: "tool-table.json",
    damaged: "tool-table.json.damaged",
};
/// Every record a Reset keeps.
pub const KEPT: [Record; 2] = [MACHINE_CONFIG, TOOL_TABLE];

/// What a start found.
#[derive(Debug)]
pub struct Loaded<T> {
    /// The stored file; none for a missing or damaged one.
    pub held: Option<T>,
    /// Why the file was dropped, for `admin.log`.
    pub dropped: Option<String>,
}

impl<T> Default for Loaded<T> {
    fn default() -> Self {
        Self {
            held: None,
            dropped: None,
        }
    }
}

/// Reads a record with its own reader; a missing file is none.
#[must_use]
pub fn load<T, E: std::fmt::Display>(
    state_dir: &Path,
    record: Record,
    parse: impl FnOnce(&[u8]) -> Result<T, E>,
) -> Loaded<T> {
    let path = state_dir.join(record.file);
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
    match parse(&bytes) {
        Ok(held) => Loaded {
            held: Some(held),
            dropped: None,
        },
        Err(detail) => {
            let _ = fs::rename(&path, state_dir.join(record.damaged));
            Loaded {
                held: None,
                dropped: Some(detail.to_string()),
            }
        }
    }
}

/// Writes the file into the machine's folder, which its setup made (a temporary file, sync, rename, sync of the directory).
///
/// # Errors
/// The I/O error; nothing was stored.
pub fn write(state_dir: &Path, record: Record, text: &str) -> std::io::Result<()> {
    write_private(&state_dir.join(record.file), text.as_bytes())?;
    sync_dir(state_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_connector_core::machine_config;

    const MACHINE_CONFIG_FILE: &str = MACHINE_CONFIG.file;
    const DAMAGED_FILE: &str = MACHINE_CONFIG.damaged;

    fn load_config(dir: &Path) -> Loaded<machine_config::Held> {
        load(dir, MACHINE_CONFIG, machine_config::load)
    }
    fn write_config(dir: &Path, text: &str) -> std::io::Result<()> {
        write(dir, MACHINE_CONFIG, text)
    }

    #[test]
    fn a_missing_file_is_no_config_and_a_written_one_comes_back_with_its_base() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_config(dir.path()).held.is_none());
        let text = "{\n  \"format\": 1\n}\n";
        write_config(dir.path(), text).unwrap();
        let held = load_config(dir.path()).held.unwrap();
        assert_eq!(
            held.base,
            machine_config::load(text.as_bytes()).unwrap().base
        );
        assert_eq!(held.newer, None);
    }

    #[test]
    fn a_damaged_file_is_kept_aside_and_the_start_has_no_config() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(MACHINE_CONFIG_FILE), "{not json").unwrap();
        let loaded = load_config(dir.path());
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
        let loaded = load_config(dir.path());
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
        let loaded = load_config(dir.path());
        assert_eq!(loaded.held.unwrap().newer, Some(7));
        assert_eq!(
            fs::read_to_string(dir.path().join(MACHINE_CONFIG_FILE)).unwrap(),
            text
        );
        assert!(!dir.path().join(DAMAGED_FILE).exists());
    }
}
