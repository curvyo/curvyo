//! The relay's durable file store (ADR 0031 decision 11): one subdirectory per room under the
//! data directory, holding `keyring.log`, the append-only `log` and the `snapshot`, and the place
//! of every live envelope in them, so the relay keeps only an index (ADR 1zr0 decision 6).
//!
//! The byte layout of `log` and `keyring.log` is `crate::room_files`; `snapshot` and the staged
//! `snapshot.part/` are `crate::snapshot_file`; the tagged streams' `snapshots/`, `staged/` and
//! `blobs/` (data directory format 4) are `crate::stream_files`; dropping dead records from `log`
//! is `crate::log_compaction`. Passkey backups live in `backups/` beside the rooms: see
//! `crate::backup_file`.
//!
//! Every append is synced before the relay's sends that follow it go out, so an acknowledged
//! record is on disk. Every write goes to the files first and to the places in memory after;
//! after a failed write the room is read back from its files ([`Store::rescan`]), so memory
//! follows what is on disk whatever step failed. A record or entry cut short by a crash
//! (never acknowledged) is dropped by the startup scan. The store holds only sealed bytes; it
//! parses nothing it does not have to.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use curvyo_sync_core::{
    RoomId, RoomIndex, StoreOp, StoredBackup, StoredRead, StoredRecord, StreamTag,
};

use crate::room_files::{
    self, KEYRING, LOG, RoomFiles, append_at, encode_entry, encode_record, envelope_place, read_at,
};
use crate::{backup_file, log_compaction, snapshot_file, stream_files};

pub(crate) const TEMP_SUFFIX: &str = ".tmp";
/// The directory of tombstones: one empty file per deleted room, named by the room's 32 hex digits
/// (ADR 17n3 note 2026-12-13, data format 2). It exists only after the first deletion.
pub const TOMBSTONES: &str = "tombstones";

/// Why the store cannot be read or written.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The filesystem refused an operation.
    #[error("{action} {path}: {source}")]
    Io {
        /// What was tried.
        action: &'static str,
        /// On which path.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
    /// A stored file is not in the store's format (not merely cut short at its end).
    #[error("{0} is damaged")]
    Damaged(PathBuf),
    /// The relay asked for an envelope the store does not hold.
    #[error("no stored envelope for {0:?}")]
    Missing(StoredRead),
}

impl StoreError {
    /// What failed, without the path: a path can hold a room id, which the log names at `debug`
    /// only (yccg-cloud criterion 99).
    pub(crate) fn cause(&self) -> String {
        match self {
            Self::Io { action, source, .. } => format!("{action}: {source}"),
            Self::Damaged(_) => "a stored file is damaged".to_owned(),
            Self::Missing(_) => "a stored envelope is missing".to_owned(),
        }
    }
}

pub(crate) fn io_err(
    action: &'static str,
    path: &Path,
) -> impl FnOnce(io::Error) -> StoreError + use<> {
    let path = path.to_owned();
    move |source| StoreError::Io {
        action,
        path,
        source,
    }
}

/// The data directory, every room in it and where each room's envelopes are.
pub struct Store {
    root: PathBuf,
    rooms: BTreeMap<RoomId, RoomFiles>,
    /// The ids of the tombstones found at the start.
    tombstones: Vec<RoomId>,
    /// The rooms whose unfinished writes the startup scan cut off (criterion 102).
    cut_rooms: usize,
}

impl Store {
    /// Opens the data directory (creating it if missing) and reads every room's index back: the
    /// startup scan (criteria 20, 38), which reads no envelope. Ends cut short by a crash are
    /// truncated; leftover temporary files are removed; directories that are not rooms are left
    /// alone.
    ///
    /// # Errors
    /// See [`StoreError`].
    pub fn open(root: &Path) -> Result<(Self, Vec<RoomIndex>), StoreError> {
        fs::create_dir_all(root).map_err(io_err("create", root))?;
        let mut store = Self {
            root: root.to_owned(),
            rooms: BTreeMap::new(),
            tombstones: finish_deletions(root)?,
            cut_rooms: 0,
        };
        let mut found = Vec::new();
        for item in fs::read_dir(root).map_err(io_err("read", root))? {
            let child = item.map_err(io_err("read", root))?;
            let path = child.path();
            let Some(id) = child.file_name().to_str().and_then(room_from_hex) else {
                continue;
            };
            if !path.is_dir() {
                continue;
            }
            let scanned = crate::room_scan::scan_room(&path, id)?;
            store.cut_rooms += usize::from(scanned.cut);
            if let Some((index, files)) = scanned.found {
                store.rooms.insert(id, files);
                found.push(index);
            }
        }
        found.sort_by_key(|r| r.room);
        Ok((store, found))
    }

    /// Carries out one write of the relay, synced to disk before it returns. A read is
    /// [`Self::read`]'s and writes nothing here.
    ///
    /// # Errors
    /// See [`StoreError`].
    pub fn apply(&mut self, op: &StoreOp) -> Result<(), StoreError> {
        match op {
            StoreOp::Keyring { room, entry } => {
                let dir = self.room_dir(*room)?;
                let files = self.rooms.entry(*room).or_default();
                let path = dir.join(KEYRING);
                let bytes = encode_entry(entry, files.keyring_len == 0, &path)?;
                append_at(&path, files.keyring_len, &bytes)?;
                files.keyring_len += bytes.len() as u64;
                Ok(())
            }
            StoreOp::Record { room, record } => self.append(*room, &StreamTag::default(), record),
            StoreOp::TaggedRecord { room, tag, record } => self.append(*room, tag, record),
            StoreOp::Snapshot {
                room,
                covers_seq,
                envelope,
            } => {
                let dir = self.room_dir(*room)?;
                let places =
                    snapshot_file::write(&dir, *covers_seq, std::slice::from_ref(envelope))?;
                self.swapped(*room, &dir, &StreamTag::default(), (*covers_seq, places))
            }
            StoreOp::SnapshotPart {
                room,
                index,
                envelope,
                ..
            } => snapshot_file::stage(&self.room_dir(*room)?, *index, envelope),
            StoreOp::SnapshotParts {
                room,
                covers_seq,
                count,
            } => {
                let dir = self.room_dir(*room)?;
                let places = snapshot_file::commit_staged(&dir, *covers_seq, *count)?;
                self.swapped(*room, &dir, &StreamTag::default(), (*covers_seq, places))
            }
            StoreOp::DropStagedParts { room } => snapshot_file::drop_staged(&self.room_dir(*room)?),
            StoreOp::TaggedSnapshotPart {
                room,
                tag,
                index,
                envelope,
                ..
            } => stream_files::stage(&self.room_dir(*room)?, tag, *index, envelope),
            StoreOp::TaggedSnapshotParts {
                room,
                tag,
                covers_seq,
                count,
            } => {
                let dir = self.room_dir(*room)?;
                let places = stream_files::commit(&dir, tag, *covers_seq, *count)?;
                self.swapped(*room, &dir, tag, (*covers_seq, places))
            }
            StoreOp::DropTaggedStagedParts { room, tag } => {
                stream_files::drop_staged(&self.room_dir(*room)?, tag)
            }
            StoreOp::Blob {
                room,
                tag,
                envelope,
            } => {
                let dir = self.room_dir(*room)?;
                let len = stream_files::write_blob(&dir, tag, envelope)?;
                self.rooms.entry(*room).or_default().blobs.insert(*tag, len);
                Ok(())
            }
            StoreOp::Delete { room } => self.delete_room(*room).map(|_| ()),
            StoreOp::Backup(backup) => backup_file::write(&self.root, backup),
            StoreOp::DropBackup { id } => backup_file::delete(&self.root, *id),
            // The link table's file is written by the hub, which owns it (the b2 server commit).
            StoreOp::Links | StoreOp::BackupLinks | StoreOp::Read { .. } => Ok(()),
        }
    }

    /// The ids of the rooms deleted before this start, for the relay to refuse.
    #[must_use]
    pub fn tombstones(&self) -> &[RoomId] {
        &self.tombstones
    }

    /// Deletes a room (ADR 17n3 decision 7): creates `tombstones/` if missing and syncs the data
    /// directory, creates the empty `tombstones/<room hex>` and syncs `tombstones/` (the commit
    /// point), then removes the room's directory and syncs the data directory. Returns what went
    /// wrong in that last step, if anything: the deletion stands and the next start finishes it.
    ///
    /// # Errors
    /// A failure before the commit point; the tombstone is taken back (removal synced) if it was
    /// created, and the room's files are untouched. If the tombstone cannot be taken back the
    /// deletion counts as committed and the failure is returned in `Ok`.
    pub fn delete_room(&mut self, room: RoomId) -> Result<Option<StoreError>, StoreError> {
        let tombstones = self.root.join(TOMBSTONES);
        let mark = tombstones.join(room_hex(room));
        let committed = (|| {
            if !tombstones.is_dir() {
                fs::create_dir(&tombstones).map_err(io_err("create", &tombstones))?;
            }
            sync_dir(&self.root)?;
            File::create(&mark)
                .and_then(|file| file.sync_all())
                .map_err(io_err("create", &mark))?;
            sync_dir(&tombstones)
        })();
        let mut noted = None;
        if let Err(error) = committed {
            // The mark is taken back and the removal synced; if that fails the tombstone may be
            // durable, so the deletion counts as committed and the next start finishes it
            // (architect review S1).
            let taken_back = if fs::symlink_metadata(&mark).is_err() {
                // Never created: nothing to take back.
                Ok(())
            } else {
                fs::remove_file(&mark)
                    .map_err(io_err("remove", &mark))
                    .and_then(|()| sync_dir(&tombstones))
            };
            match taken_back {
                Ok(()) => return Err(error),
                Err(second) => noted = Some(second),
            }
        }
        self.rooms.remove(&room);
        let dir = self.root.join(room_hex(room));
        let removed = remove_room_dir(&self.root, &dir);
        Ok(noted.or(removed.err()))
    }

    /// The data directory the store keeps its rooms in.
    #[must_use]
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// How many rooms the startup scan cut an unfinished write off (criterion 102).
    #[must_use]
    pub fn cut_rooms(&self) -> usize {
        self.cut_rooms
    }

    /// The good lengths of a room's `keyring.log` and `log`: what a backup's cut copies of them.
    pub(crate) fn good_lengths(&self, room: RoomId) -> Option<(u64, u64)> {
        self.rooms.get(&room).map(|f| (f.keyring_len, f.log_len))
    }

    /// When a room's files last changed, in Unix seconds; `None` for a room without files.
    #[must_use]
    pub fn last_activity(&self, room: RoomId) -> Option<u64> {
        let dir = self.root.join(room_hex(room));
        [KEYRING, LOG, snapshot_file::SNAPSHOT]
            .iter()
            .filter_map(|name| fs::metadata(dir.join(name)).ok()?.modified().ok())
            .max()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|since| since.as_secs())
    }

    /// Reads one envelope the relay serves from disk.
    ///
    /// # Errors
    /// See [`StoreError`]; [`StoreError::Missing`] for an envelope the store has no place for.
    pub fn read(&self, room: RoomId, read: StoredRead) -> Result<Vec<u8>, StoreError> {
        let files = self.rooms.get(&room).ok_or(StoreError::Missing(read))?;
        let dir = self.root.join(room_hex(room));
        match read {
            StoredRead::Record { seq, .. } | StoredRead::TaggedRecord { seq, .. } => {
                let place = files.records.get(&seq).ok_or(StoreError::Missing(read))?;
                read_at(&dir.join(LOG), *place)
            }
            StoredRead::Part { covers_seq, index } => {
                let place = files
                    .snapshot
                    .as_ref()
                    .filter(|(covers, _)| *covers == covers_seq)
                    .and_then(|(_, places)| places.get(index as usize))
                    .ok_or(StoreError::Missing(read))?;
                read_at(&dir.join(snapshot_file::SNAPSHOT), *place)
            }
            StoredRead::TaggedPart {
                tag,
                covers_seq,
                index,
            } => {
                let place = files
                    .streams
                    .get(&tag)
                    .filter(|(covers, _)| *covers == covers_seq)
                    .and_then(|(_, places)| places.get(index as usize))
                    .ok_or(StoreError::Missing(read))?;
                read_at(&stream_files::snapshot_path(&dir, &tag), *place)
            }
            StoredRead::Blob { tag } => {
                if !files.blobs.contains_key(&tag) {
                    return Err(StoreError::Missing(read));
                }
                stream_files::read_blob(&dir, &tag)
            }
        }
    }

    /// Reads `room` back from its files after a failed write, without writing (architect review
    /// B3): the store's places and the returned index both come from what is on disk now;
    /// `None` when the files hold no keyring entry (a genesis that was never written).
    ///
    /// # Errors
    /// A file that cannot be read.
    pub fn rescan(&mut self, room: RoomId) -> Result<Option<RoomIndex>, StoreError> {
        let found = crate::room_scan::read_room(&self.root.join(room_hex(room)), room)?;
        let Some((index, files)) = found else {
            self.rooms.remove(&room);
            return Ok(None);
        };
        self.rooms.insert(room, files);
        Ok(Some(index))
    }

    /// Every passkey backup on disk, read again after a failed backup write.
    ///
    /// # Errors
    /// See [`StoreError`].
    pub fn backups(&self) -> Result<Vec<StoredBackup>, StoreError> {
        backup_file::load(&self.root)
    }

    /// Appends a record of stream `tag` to the room's `log`.
    fn append(
        &mut self,
        room: RoomId,
        tag: &StreamTag,
        record: &StoredRecord,
    ) -> Result<(), StoreError> {
        let dir = self.room_dir(room)?;
        let files = self.rooms.entry(room).or_default();
        let path = dir.join(LOG);
        let bytes = encode_record(record, tag, &path)?;
        append_at(&path, files.log_len, &bytes)?;
        let place = envelope_place(files.log_len, record, tag);
        files.records.insert(record.seq, place);
        if *tag != StreamTag::default() {
            files.tags.insert(record.seq, *tag);
        }
        files.log_len += bytes.len() as u64;
        Ok(())
    }

    /// A new snapshot of stream `tag` is on disk: the stream's records it covers leave the index
    /// and the log (`crate::log_compaction`).
    fn swapped(
        &mut self,
        room: RoomId,
        dir: &Path,
        tag: &StreamTag,
        (covers_seq, places): (u64, Vec<room_files::Place>),
    ) -> Result<(), StoreError> {
        let files = self.rooms.entry(room).or_default();
        if *tag == StreamTag::default() {
            files.snapshot = Some((covers_seq, places));
        } else {
            files.streams.insert(*tag, (covers_seq, places));
        }
        log_compaction::drop_covered(dir, files, tag, covers_seq)
    }

    /// The room's directory, created (and its creation synced) if new.
    fn room_dir(&self, room: RoomId) -> Result<PathBuf, StoreError> {
        let dir = self.root.join(room_hex(room));
        if !dir.is_dir() {
            fs::create_dir(&dir).map_err(io_err("create", &dir))?;
            sync_dir(&self.root)?;
        }
        Ok(dir)
    }
}

/// Removes a room's directory and makes the removal durable.
fn remove_room_dir(root: &Path, dir: &Path) -> Result<(), StoreError> {
    match fs::remove_dir_all(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(io_err("remove", dir)(e)),
    }
    sync_dir(root)
}

/// At the start, before the room scan: the tombstones, and the room directories a crash between
/// a tombstone and the removal left behind, removed (ADR 17n3 decision 7). Nothing is created.
fn finish_deletions(root: &Path) -> Result<Vec<RoomId>, StoreError> {
    let dir = root.join(TOMBSTONES);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io_err("read", &dir)(e)),
    };
    let mut found = Vec::new();
    for item in entries {
        let child = item.map_err(io_err("read", &dir))?;
        let Some(id) = child.file_name().to_str().and_then(room_from_hex) else {
            continue;
        };
        remove_room_dir(root, &root.join(room_hex(id)))?;
        found.push(id);
    }
    found.sort();
    Ok(found)
}

/// The 32 lowercase hex digits naming a room's directory.
#[must_use]
pub fn room_hex(room: RoomId) -> String {
    use std::fmt::Write as _;
    room.0.iter().fold(String::with_capacity(32), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

pub(crate) fn room_from_hex(name: &str) -> Option<RoomId> {
    if name.len() != 32 || !name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut id = [0; 16];
    for (i, byte) in id.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&name[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(RoomId(id))
}

pub(crate) fn read_or_empty(path: &Path) -> Result<Vec<u8>, StoreError> {
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(io_err("read", path)(e)),
    }
}

/// Replaces `dir/name` with `bytes` by writing a synced temporary file and renaming it.
pub(crate) fn replace(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), StoreError> {
    let temp = dir.join(format!("{name}{TEMP_SUFFIX}"));
    let target = dir.join(name);
    let mut file = File::create(&temp).map_err(io_err("create", &temp))?;
    file.write_all(bytes).map_err(io_err("write", &temp))?;
    file.sync_all().map_err(io_err("sync", &temp))?;
    drop(file);
    fs::rename(&temp, &target).map_err(io_err("rename", &temp))?;
    sync_dir(dir)
}

/// Makes a directory's entries (a created file or directory, a rename) durable.
pub(crate) fn sync_dir(dir: &Path) -> Result<(), StoreError> {
    #[cfg(unix)]
    File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(io_err("sync", dir))?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "store_tagged_tests.rs"]
mod tagged_tests;
