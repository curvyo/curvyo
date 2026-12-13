//! The data directory's format marker and its lock (ADR rz9m decision 1, ADR 1zr0 decision 7):
//! one process per directory, and a directory written by a newer cloud is never opened.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use crate::StoreError;
use crate::store::{TEMP_SUFFIX, io_err, replace, room_from_hex};

/// The marker file: `format = <n>`.
pub const MARKER: &str = "curvyo-data.toml";
/// The format this binary reads and writes: 2 (ADR rz9m decision 1 and note 2026-12-13). Format 1
/// is the relay's layout before the cloud and the first cloud slices; 2 declares `tombstones/` and
/// `accounts/accounts.json`, each created at its first write.
pub const DATA_FORMAT: u32 = 2;
/// The format the migration reads: the layout before `tombstones/` and `accounts/`.
const FORMAT_1: u32 = 1;
/// The lock file; the lock is held while the server runs.
pub const LOCK: &str = "lock";

/// How the directory was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// Empty: written as the current format.
    New,
    /// Rooms or backups of a relay from before the marker: opened as is, the marker and the lock
    /// file added and nothing else written (criterion 14).
    AsIs,
    /// Marked format 1: migrated to 2 under the lock. The migration rewrites, copies and adds
    /// nothing; it writes the marker, last (ADR rz9m decision 1).
    Migrated,
    /// Marked with the current format.
    Current,
}

/// Why the data directory is not opened.
#[derive(Debug, thiserror::Error)]
pub enum DataDirError {
    /// The filesystem refused an operation.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// Another process holds the lock.
    #[error("another curvyo-sync-server uses this data directory ({0})")]
    Locked(PathBuf),
    /// The marker names a newer format (ADR rz9m decision 1).
    #[error("this data directory was written by a newer Curvyo cloud (format {0})")]
    Newer(u32),
    /// The marker is not `format = <n>` with `n` from 1.
    #[error("{0} is damaged")]
    BadMarker(PathBuf),
}

/// The opened directory; the lock is released when it is dropped.
#[derive(Debug)]
pub struct DataDir {
    _lock: File,
    /// How it was found.
    pub opened: Opened,
}

impl DataDir {
    /// Creates the directory if missing, refuses a newer format before writing anything, takes
    /// its lock, removes a marker left half-written, reads or writes the marker.
    ///
    /// # Errors
    /// See [`DataDirError`].
    pub fn open(root: &Path) -> Result<Self, DataDirError> {
        fs::create_dir_all(root).map_err(io_err("create", root))?;
        // A newer directory is refused before anything is written in it, the lock file too.
        if let Some(format) = read_marker(root)?
            && format > DATA_FORMAT
        {
            return Err(DataDirError::Newer(format));
        }
        let path = root.join(LOCK);
        let lock = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&path)
            .map_err(io_err("open", &path))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(DataDirError::Locked(path)),
            Err(TryLockError::Error(e)) => return Err(io_err("lock", &path)(e).into()),
        }
        let leftover = root.join(format!("{MARKER}{TEMP_SUFFIX}"));
        if leftover.exists() {
            fs::remove_file(&leftover).map_err(io_err("remove", &leftover))?;
        }
        let opened = match read_marker(root)? {
            Some(format) if format > DATA_FORMAT => return Err(DataDirError::Newer(format)),
            Some(FORMAT_1) => {
                replace(root, MARKER, format!("format = {DATA_FORMAT}\n").as_bytes())?;
                Opened::Migrated
            }
            Some(_) => Opened::Current,
            None => {
                let opened = if holds_rooms(root)? {
                    Opened::AsIs
                } else {
                    Opened::New
                };
                replace(root, MARKER, format!("format = {DATA_FORMAT}\n").as_bytes())?;
                opened
            }
        };
        Ok(Self {
            _lock: lock,
            opened,
        })
    }
}

/// The marker's format, `None` without a marker.
fn read_marker(root: &Path) -> Result<Option<u32>, DataDirError> {
    let path = root.join(MARKER);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_err("read", &path)(e).into()),
    };
    let bad = || DataDirError::BadMarker(path.clone());
    let table: toml::Table = text.parse().map_err(|_| bad())?;
    let format = table.get("format").and_then(toml::Value::as_integer);
    match format.and_then(|n| u32::try_from(n).ok()) {
        Some(n) if n >= 1 => Ok(Some(n)),
        _ => Err(bad()),
    }
}

/// Whether a relay wrote in `root` before: a room directory or `backups/`.
fn holds_rooms(root: &Path) -> Result<bool, DataDirError> {
    for item in fs::read_dir(root).map_err(io_err("read", root))? {
        let item = item.map_err(io_err("read", root))?;
        let name = item.file_name();
        let name = name.to_str().unwrap_or_default();
        let earlier = room_from_hex(name).is_some() || name == crate::backup_file::BACKUPS;
        if earlier && item.path().is_dir() {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_directory_is_new_and_marked() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::open(&dir.path().join("data")).unwrap();
        assert_eq!(data.opened, Opened::New);
        let marker = fs::read_to_string(dir.path().join("data").join(MARKER)).unwrap();
        assert_eq!(marker, "format = 2\n");
        drop(data);
        assert_eq!(
            DataDir::open(&dir.path().join("data")).unwrap().opened,
            Opened::Current
        );
    }

    /// Criterion 14: rooms or backups without a marker are format 1, opened as is; a marker
    /// left half-written is removed.
    #[test]
    fn rooms_without_a_marker_are_opened_as_is() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("ab".repeat(16))).unwrap();
        fs::write(dir.path().join("curvyo-data.toml.tmp"), "form").unwrap();
        assert_eq!(DataDir::open(dir.path()).unwrap().opened, Opened::AsIs);
        assert!(!dir.path().join("curvyo-data.toml.tmp").exists());
        let backups_only = tempfile::tempdir().unwrap();
        fs::create_dir(backups_only.path().join("backups")).unwrap();
        assert_eq!(
            DataDir::open(backups_only.path()).unwrap().opened,
            Opened::AsIs
        );
    }

    /// ADR rz9m decision 1: a newer format is refused and nothing is written.
    #[test]
    fn a_newer_format_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(MARKER), "format = 3\n").unwrap();
        let error = DataDir::open(dir.path()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "this data directory was written by a newer Curvyo cloud (format 3)"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(MARKER)).unwrap(),
            "format = 3\n"
        );
        assert!(
            !dir.path().join(LOCK).exists(),
            "nothing written, not even the lock"
        );
        for bad in ["format = 0", "format = \"1\"", "version = 1", "{"] {
            fs::write(dir.path().join(MARKER), bad).unwrap();
            assert!(matches!(
                DataDir::open(dir.path()),
                Err(DataDirError::BadMarker(_))
            ));
        }
    }

    /// ADR rz9m decision 1 (plan task Q3): format 1 migrates to 2 by writing the marker, nothing
    /// else; the next open finds it current, and nothing is created for the later formats' files.
    #[test]
    fn format_1_is_migrated_by_its_marker_alone() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(MARKER), "format = 1\n").unwrap();
        fs::create_dir(dir.path().join("ef".repeat(16))).unwrap();
        let data = DataDir::open(dir.path()).unwrap();
        assert_eq!(data.opened, Opened::Migrated);
        drop(data);
        assert_eq!(
            fs::read_to_string(dir.path().join(MARKER)).unwrap(),
            "format = 2\n"
        );
        let mut names: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "curvyo-data.toml",
                "efefefefefefefefefefefefefefefef",
                "lock"
            ]
        );
        assert_eq!(DataDir::open(dir.path()).unwrap().opened, Opened::Current);
    }

    /// ADR 1zr0 decision 7: a second process is refused while the first holds the lock; a lock
    /// file left by a killed process (no lock held) and a missing marker restart cleanly.
    #[test]
    fn a_second_opener_is_refused_by_the_lock() {
        let dir = tempfile::tempdir().unwrap();
        let first = DataDir::open(dir.path()).unwrap();
        assert!(matches!(
            DataDir::open(dir.path()),
            Err(DataDirError::Locked(_))
        ));
        drop(first);
        fs::remove_file(dir.path().join(MARKER)).unwrap();
        fs::create_dir(dir.path().join("cd".repeat(16))).unwrap();
        assert_eq!(DataDir::open(dir.path()).unwrap().opened, Opened::AsIs);
    }
}
