//! The data directory's format marker and its lock (ADR rz9m decision 1, ADR 1zr0 decision 7):
//! one process per directory, and a directory written by a newer cloud is never opened.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use crate::StoreError;
use crate::store::{TEMP_SUFFIX, io_err, replace, room_from_hex};

/// The marker file: `format = <n>`.
pub const MARKER: &str = "curvyo-data.toml";
/// The format this binary reads and writes: 5 (ADR rz9m decision 1 and notes 2026-12-13,
/// 2026-12-14, 2026-12-22 and 2026-12-23). Format 1 is the relay's layout before the cloud and the first
/// cloud slices; 2 declares `tombstones/` and `accounts/accounts.json` (the instance settings); 3
/// declares the accounts inside that file, `accounts/sessions.json` and `accounts/audit.log`, the
/// directory `accounts/` with mode `0700` and the three files with mode `0600`; 4 declares the
/// log record kinds 2 and 3 (tagged) and a room's `snapshots/`, `staged/` and `blobs/`; 5 declares
/// the link kind `machine` and `accounts/links.json` format 2 (yccg-cloud adrs.md §d.2.1), so a
/// format 4 binary never reads a links file it would call damaged. Each is created at its first
/// write.
pub const DATA_FORMAT: u32 = 5;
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
    /// Marked format 1 to 4: migrated to 5 under the lock. The migration rewrites, copies and adds
    /// nothing; it writes the marker, and only it (ADR rz9m notes 2026-12-14, 2026-12-22 and
    /// 2026-12-23). One write serves 1 to 4, because the steps between write nothing else.
    Migrated {
        /// The format the marker named.
        from: u32,
    },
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
    /// A backup that did not finish: `backup-unfinished` and no marker (criterion 101).
    #[error("this directory is an unfinished backup, not a data directory; take the backup again")]
    UnfinishedBackup,
}

/// The opened directory; the lock is released when it is dropped.
#[derive(Debug)]
pub struct DataDir {
    _lock: File,
    /// How it was found.
    pub opened: Opened,
}

impl DataDir {
    /// Creates the directory if missing, refuses a newer format and an unfinished backup before
    /// writing anything, takes its lock, removes a marker left half-written and what a backup
    /// left behind, reads or writes the marker.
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
        if read_marker(root)?.is_none() && root.join(crate::data_backup::UNFINISHED).exists() {
            return Err(DataDirError::UnfinishedBackup);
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
        // A backup's flag beside its marker: the copy finished but for removing the flag.
        let unfinished = root.join(crate::data_backup::UNFINISHED);
        if unfinished.exists() {
            fs::remove_file(&unfinished).map_err(io_err("remove", &unfinished))?;
        }
        crate::data_backup::remove_leftover_cuts(root).map_err(io_err("remove", root))?;
        let opened = match read_marker(root)? {
            Some(format) if format > DATA_FORMAT => return Err(DataDirError::Newer(format)),
            Some(from @ (1..=4)) => {
                replace(root, MARKER, format!("format = {DATA_FORMAT}\n").as_bytes())?;
                Opened::Migrated { from }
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
        assert_eq!(marker, "format = 5\n");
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

    /// Criterion 101: an interrupted backup (its flag and no marker) is refused and nothing is
    /// written; the flag beside a marker is removed.
    #[test]
    fn an_unfinished_backup_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("ab".repeat(16))).unwrap();
        fs::write(dir.path().join(crate::data_backup::UNFINISHED), "").unwrap();
        assert!(matches!(
            DataDir::open(dir.path()),
            Err(DataDirError::UnfinishedBackup)
        ));
        assert!(!dir.path().join(LOCK).exists() && !dir.path().join(MARKER).exists());
        fs::write(dir.path().join(MARKER), "format = 5\n").unwrap();
        fs::create_dir(dir.path().join("backup-cut.3")).unwrap();
        assert_eq!(DataDir::open(dir.path()).unwrap().opened, Opened::Current);
        assert!(!dir.path().join(crate::data_backup::UNFINISHED).exists());
        assert!(!dir.path().join("backup-cut.3").exists());
    }

    /// ADR rz9m decision 1: a newer format is refused and nothing is written.
    #[test]
    fn a_newer_format_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(MARKER), "format = 6\n").unwrap();
        let error = DataDir::open(dir.path()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "this data directory was written by a newer Curvyo cloud (format 6)"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(MARKER)).unwrap(),
            "format = 6\n"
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

    /// ADR rz9m notes 2026-12-14, 2026-12-22 and 2026-12-23: formats 1 to 4 migrate to 5 by
    /// writing the marker, nothing else; the next open finds it current, and nothing is created
    /// for the files of formats 3 to 5 (each is created at its first write).
    #[test]
    fn formats_1_to_4_are_migrated_by_their_marker_alone() {
        for from in [1_u32, 2, 3, 4] {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join(MARKER), format!("format = {from}\n")).unwrap();
            fs::create_dir(dir.path().join("ef".repeat(16))).unwrap();
            let data = DataDir::open(dir.path()).unwrap();
            assert_eq!(data.opened, Opened::Migrated { from });
            drop(data);
            assert_eq!(
                fs::read_to_string(dir.path().join(MARKER)).unwrap(),
                "format = 5\n"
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
    }

    /// A marker above 5 is refused before anything is written, the lock file included.
    #[test]
    fn a_marker_above_five_is_refused_before_anything_is_written() {
        for newer in [6_u32, 99] {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join(MARKER), format!("format = {newer}\n")).unwrap();
            assert!(matches!(
                DataDir::open(dir.path()),
                Err(DataDirError::Newer(n)) if n == newer
            ));
            assert!(!dir.path().join(LOCK).exists());
            assert_eq!(
                fs::read_to_string(dir.path().join(MARKER)).unwrap(),
                format!("format = {newer}\n")
            );
        }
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
