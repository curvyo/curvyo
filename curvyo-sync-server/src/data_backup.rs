//! The operator's backup (ADR rz9m decision 2, `specs/yccg-cloud` criterion 101, adrs.md §e.6):
//! a consistent copy of the data directory written while the server serves.
//!
//! The cut is taken in the hub between two messages of the relay: every file the copy will hold
//! is hard-linked into `backup-cut.<n>/` inside the data directory, and the good lengths of the
//! append-only files are noted. The store never changes a byte below a good length (an append
//! writes after it, every other file is replaced by a rename, a deletion unlinks), so the linked
//! files hold the cut whatever the relay writes afterwards. The copy is then written off the hub:
//! `backup-unfinished` first, every file (`0600`) and directory (`0700`) synced, the format marker
//! last, `backup-unfinished` removed. A directory with `backup-unfinished` and no marker is refused
//! by [`crate::DataDir::open`]: an interrupted backup is no data directory.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::store::{Store, TEMP_SUFFIX, room_from_hex};
use crate::{DATA_FORMAT, LOCK, MARKER};

/// The file a backup writes first and removes after the marker.
pub const UNFINISHED: &str = "backup-unfinished";
/// The name prefix of a cut's directory of hard links inside the data directory.
pub(crate) const CUT_PREFIX: &str = "backup-cut.";
/// The mode of the copy's directories, as the data directory's.
const DIR_MODE: u32 = 0o700;
/// The mode of the copy's files.
const FILE_MODE: u32 = 0o600;

/// The number of the next cut in this process.
static NEXT_CUT: AtomicU64 = AtomicU64::new(1);

/// Why no backup was written; the data directory is unchanged in every case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BackupError {
    /// The target directory holds something.
    NotEmpty,
    /// The target is the data directory or inside it.
    InsideData,
    /// Reading the cut or writing the copy failed: the cause, without a path of the data
    /// directory (a path can hold a room id).
    Write(String),
}

/// One file of the cut: its path below the data directory, the bytes the copy takes, and whether
/// a line written half is cut off (`accounts/audit.log`).
#[derive(Debug)]
struct CutFile {
    path: PathBuf,
    len: u64,
    lines: bool,
}

/// The cut: the links, what to copy of each, the counts the command prints.
#[derive(Debug)]
pub(crate) struct Cut {
    links: PathBuf,
    dirs: Vec<PathBuf>,
    files: Vec<CutFile>,
    /// The rooms the copy holds.
    pub(crate) rooms: u64,
    /// The bytes the copy holds.
    pub(crate) bytes: u64,
    /// The cut's time, Unix seconds.
    pub(crate) at: u64,
}

impl Drop for Cut {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.links);
    }
}

fn cause(e: &io::Error) -> BackupError {
    BackupError::Write(e.to_string())
}

/// Refuses a target that is not empty or lies in the data directory `data`. A missing target is
/// fine when its parent exists (the copy creates it).
pub(crate) fn check_target(target: &Path, data: &Path) -> Result<(), BackupError> {
    let data = fs::canonicalize(data).map_err(|e| cause(&e))?;
    let resolved = match fs::read_dir(target) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                return Err(BackupError::NotEmpty);
            }
            fs::canonicalize(target).map_err(|e| cause(&e))?
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
                return Err(cause(&e));
            };
            fs::canonicalize(parent).map_err(|e| cause(&e))?.join(name)
        }
        Err(e) => return Err(cause(&e)),
    };
    if resolved.starts_with(&data) {
        return Err(BackupError::InsideData);
    }
    Ok(())
}

/// Whether a name is left out of the copy: the lock, the marker (written last), the admin
/// socket, the health probe, cuts, temporary files and staged snapshot parts.
fn left_out(name: &str, top: bool) -> bool {
    let at_top = [
        LOCK,
        MARKER,
        UNFINISHED,
        crate::admin_socket::ADMIN_SOCKET,
        crate::admin_socket::PRIVATE_DIR,
        crate::health::PROBE,
    ];
    (top && (at_top.contains(&name) || name.starts_with(CUT_PREFIX)))
        || name.ends_with(TEMP_SUFFIX)
        || name == crate::snapshot_file::STAGING
        || name == crate::stream_files::STAGED
}

/// Takes the cut of `store`'s data directory at `at` (Unix seconds): links every file of the copy
/// into a new `backup-cut.<n>/` and notes how much of each the copy takes.
pub(crate) fn take_cut(store: &Store, at: u64) -> Result<Cut, BackupError> {
    let data = store.root();
    let links = data.join(format!(
        "{CUT_PREFIX}{}",
        NEXT_CUT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut cut = Cut {
        links,
        dirs: Vec::new(),
        files: Vec::new(),
        rooms: 0,
        bytes: 0,
        at,
    };
    DirBuilder::new()
        .mode(DIR_MODE)
        .create(&cut.links)
        .map_err(|e| cause(&e))?;
    link_dir(store, Path::new(""), &mut cut)?;
    Ok(cut)
}

/// Links the entries of `below` (a path under the data directory) into the cut.
fn link_dir(store: &Store, below: &Path, cut: &mut Cut) -> Result<(), BackupError> {
    let data = store.root();
    let room = below
        .to_str()
        .and_then(room_from_hex)
        .and_then(|id| store.good_lengths(id));
    if room.is_some() {
        cut.rooms += 1;
    }
    let mut entries: Vec<fs::DirEntry> = fs::read_dir(data.join(below))
        .map_err(|e| cause(&e))?
        .collect::<Result<_, _>>()
        .map_err(|e| cause(&e))?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if left_out(&name, below.as_os_str().is_empty()) {
            continue;
        }
        let path = below.join(&name);
        let kind = entry.file_type().map_err(|e| cause(&e))?;
        if kind.is_dir() {
            DirBuilder::new()
                .mode(DIR_MODE)
                .create(cut.links.join(&path))
                .map_err(|e| cause(&e))?;
            cut.dirs.push(path.clone());
            link_dir(store, &path, cut)?;
        } else if kind.is_file() {
            fs::hard_link(data.join(&path), cut.links.join(&path)).map_err(|e| cause(&e))?;
            let len = match (room, name.as_str()) {
                (Some((keyring, _)), crate::room_files::KEYRING) => keyring,
                (Some((_, log)), crate::room_files::LOG) => log,
                _ => fs::metadata(cut.links.join(&path))
                    .map_err(|e| cause(&e))?
                    .len(),
            };
            let lines = room.is_none() && Path::new(&name).extension().is_some_and(|e| e == "log");
            cut.bytes += len;
            cut.files.push(CutFile { path, len, lines });
        }
    }
    Ok(())
}

/// Writes the cut into `target` (created `0700` if missing, refused when not empty); `stop` is
/// asked between files, and a stopping server leaves a copy without the marker.
pub(crate) fn write(cut: &Cut, target: &Path, stop: &dyn Fn() -> bool) -> Result<(), BackupError> {
    match DirBuilder::new().mode(DIR_MODE).create(target) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            if fs::read_dir(target)
                .map_err(|e| cause(&e))?
                .next()
                .is_some()
            {
                return Err(BackupError::NotEmpty);
            }
            fs::set_permissions(target, fs::Permissions::from_mode(DIR_MODE))
                .map_err(|e| cause(&e))?;
        }
        Err(e) => return Err(cause(&e)),
    }
    create(&target.join(UNFINISHED))
        .and_then(|f| f.sync_all())
        .map_err(|e| cause(&e))?;
    sync(target)?;
    for dir in &cut.dirs {
        DirBuilder::new()
            .mode(DIR_MODE)
            .create(target.join(dir))
            .map_err(|e| cause(&e))?;
    }
    for file in &cut.files {
        if stop() {
            return Err(BackupError::Write("the server is stopping".to_owned()));
        }
        copy(&cut.links.join(&file.path), &target.join(&file.path), file)?;
    }
    for dir in cut.dirs.iter().rev() {
        sync(&target.join(dir))?;
    }
    sync(target)?;
    let temp = target.join(format!("{MARKER}{TEMP_SUFFIX}"));
    let mut marker = create(&temp).map_err(|e| cause(&e))?;
    marker
        .write_all(format!("format = {DATA_FORMAT}\n").as_bytes())
        .and_then(|()| marker.sync_all())
        .map_err(|e| cause(&e))?;
    fs::rename(&temp, target.join(MARKER)).map_err(|e| cause(&e))?;
    sync(target)?;
    fs::remove_file(target.join(UNFINISHED)).map_err(|e| cause(&e))?;
    sync(target)
}

/// A new file of mode `0600`.
fn create(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FILE_MODE)
        .open(path)
}

/// Copies the first `file.len` bytes of `from` (up to its last newline for a line log), synced.
fn copy(from: &Path, to: &Path, file: &CutFile) -> Result<(), BackupError> {
    let mut source = File::open(from).map_err(|e| cause(&e))?.take(file.len);
    let mut out = create(to).map_err(|e| cause(&e))?;
    if file.lines {
        let mut bytes = Vec::new();
        source.read_to_end(&mut bytes).map_err(|e| cause(&e))?;
        let whole = bytes
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |at| at + 1);
        out.write_all(&bytes[..whole]).map_err(|e| cause(&e))?;
    } else {
        io::copy(&mut source, &mut out).map_err(|e| cause(&e))?;
    }
    out.sync_all().map_err(|e| cause(&e))
}

fn sync(dir: &Path) -> Result<(), BackupError> {
    File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| cause(&e))
}

/// Removes the cuts a stopped process left in the data directory `data` (under its lock).
pub(crate) fn remove_leftover_cuts(data: &Path) -> io::Result<()> {
    for entry in fs::read_dir(data)? {
        let entry = entry?;
        if entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(CUT_PREFIX))
        {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "data_backup_tests.rs"]
mod tests;
