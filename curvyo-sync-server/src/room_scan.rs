//! Reads one room of the relay's store back (criteria 20, 38): the keyring and the index of the
//! snapshots, the blobs and the log, never an envelope; at startup with ends cut short by a crash
//! truncated and temporary files removed.

use std::fs::{self, OpenOptions};
use std::path::Path;

use curvyo_sync_core::{RoomId, RoomIndex, SnapshotIndex, StreamTag};

use crate::room_files::{KEYRING, LOG, RoomFiles, decode_keyring, walk_log};
use crate::snapshot_file::{self, SNAPSHOT};
use crate::store::{StoreError, TEMP_SUFFIX, io_err, read_or_empty};
use crate::stream_files;

/// Truncates `path` to `len` bytes when a crash left a cut-short end after it; whether it did.
fn truncate_to(path: &Path, len: u64) -> Result<bool, StoreError> {
    let Ok(meta) = fs::metadata(path) else {
        return Ok(false);
    };
    if meta.len() == len {
        return Ok(false);
    }
    let file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(io_err("open", path))?;
    file.set_len(len).map_err(io_err("truncate", path))?;
    file.sync_all().map_err(io_err("sync", path))?;
    Ok(true)
}

/// One room read back at startup, and whether a write a crash left unfinished was cut off.
pub(crate) struct Scanned {
    pub(crate) found: Option<(RoomIndex, RoomFiles)>,
    pub(crate) cut: bool,
}

/// Reads one room's index back at startup; no index for a directory a crash left without a
/// complete keyring entry. Temporary files and staged parts are removed and the ends cut short
/// by a crash truncated (criterion 102: `cut` says so; a cut end was never acknowledged, since
/// every append is synced before its `Ack`).
pub(crate) fn scan_room(dir: &Path, room: RoomId) -> Result<Scanned, StoreError> {
    for name in [SNAPSHOT, LOG] {
        let temp = dir.join(format!("{name}{TEMP_SUFFIX}"));
        if temp.exists() {
            fs::remove_file(&temp).map_err(io_err("remove", &temp))?;
        }
    }
    snapshot_file::drop_staged(dir)?;
    stream_files::clean(dir)?;
    let found = read_room(dir, room)?;
    let (keyring_len, log_len) = found
        .as_ref()
        .map_or((0, 0), |(_, files)| (files.keyring_len, files.log_len));
    let mut cut = truncate_to(&dir.join(KEYRING), keyring_len)?;
    if found.is_some() {
        cut |= truncate_to(&dir.join(LOG), log_len)?;
    }
    Ok(Scanned { found, cut })
}

/// Reads one room's index without writing anything: the complete keyring entries, the
/// snapshot's places and the complete log records after it, with the good lengths of the files.
/// The startup scan and the rescan after a failed write both use it (architect review B3).
pub(crate) fn read_room(
    dir: &Path,
    room: RoomId,
) -> Result<Option<(RoomIndex, RoomFiles)>, StoreError> {
    let keyring_path = dir.join(KEYRING);
    let bytes = read_or_empty(&keyring_path)?;
    let (keyring, keyring_len) = decode_keyring(&bytes, &keyring_path)?;
    if keyring.is_empty() {
        return Ok(None);
    }
    let snapshot = snapshot_file::read_index(dir)?;
    let tagged = stream_files::read(dir)?;
    let (walked, log_len) = walk_log(&dir.join(LOG), u64::MAX)?;
    let mut files = RoomFiles {
        keyring_len,
        log_len,
        snapshot,
        streams: tagged.streams.into_iter().collect(),
        blobs: tagged.blobs.iter().copied().collect(),
        ..RoomFiles::default()
    };
    let mut records = Vec::new();
    // A record its own stream's snapshot covers is dead: a crash between a snapshot's rename and
    // the log's prune, or a tagged room's records waiting for compaction, leave such records in
    // the file (the next prune or compaction drops them); they leave the index.
    for found in walked {
        if found.entry.seq <= files.covers(&found.entry.tag) {
            continue;
        }
        files.records.insert(found.entry.seq, found.place);
        if found.entry.tag != StreamTag::default() {
            files.tags.insert(found.entry.seq, found.entry.tag);
        }
        records.push(found.entry);
    }
    let snapshot = files.snapshot.clone();
    let index = RoomIndex {
        room,
        keyring,
        snapshot: snapshot.as_ref().map(|(covers_seq, places)| SnapshotIndex {
            covers_seq: *covers_seq,
            parts: places.iter().map(|p| p.length).collect(),
        }),
        records,
        streams: files
            .streams
            .iter()
            .map(|(tag, (covers_seq, places))| {
                (
                    *tag,
                    SnapshotIndex {
                        covers_seq: *covers_seq,
                        parts: places.iter().map(|p| p.length).collect(),
                    },
                )
            })
            .collect(),
        blobs: tagged.blobs,
    };
    Ok(Some((index, files)))
}
