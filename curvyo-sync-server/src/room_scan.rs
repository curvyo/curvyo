//! Reads one room of the relay's store back at startup (criteria 20, 38): the keyring and the
//! index of the snapshot and the log, never an envelope, with ends cut short by a crash truncated
//! and temporary files removed.

use std::fs::{self, OpenOptions};
use std::path::Path;

use curvyo_sync_core::{RoomId, RoomIndex, SnapshotIndex};

use crate::room_files::{KEYRING, LOG, RoomFiles, decode_keyring, walk_log};
use crate::snapshot_file::{self, SNAPSHOT};
use crate::store::{StoreError, TEMP_SUFFIX, io_err, read_or_empty};

/// Truncates `path` to `len` bytes when a crash left a cut-short end after it.
fn truncate_to(path: &Path, len: u64) -> Result<(), StoreError> {
    let Ok(meta) = fs::metadata(path) else {
        return Ok(());
    };
    if meta.len() == len {
        return Ok(());
    }
    let file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(io_err("open", path))?;
    file.set_len(len).map_err(io_err("truncate", path))?;
    file.sync_all().map_err(io_err("sync", path))
}

/// Reads one room's index back; `None` for a directory a crash left without a complete keyring
/// entry.
pub(crate) fn scan_room(
    dir: &Path,
    room: RoomId,
) -> Result<Option<(RoomIndex, RoomFiles)>, StoreError> {
    for name in [SNAPSHOT, LOG] {
        let temp = dir.join(format!("{name}{TEMP_SUFFIX}"));
        if temp.exists() {
            fs::remove_file(&temp).map_err(io_err("remove", &temp))?;
        }
    }
    snapshot_file::drop_staged(dir)?;
    let keyring_path = dir.join(KEYRING);
    let bytes = read_or_empty(&keyring_path)?;
    let (keyring, keyring_len) = decode_keyring(&bytes, &keyring_path)?;
    truncate_to(&keyring_path, keyring_len)?;
    if keyring.is_empty() {
        return Ok(None);
    }

    let snapshot = snapshot_file::read_index(dir)?;
    let covers = snapshot.as_ref().map_or(0, |(seq, _)| *seq);
    let log_path = dir.join(LOG);
    let (walked, log_len) = walk_log(&log_path, u64::MAX)?;
    truncate_to(&log_path, log_len)?;
    let mut files = RoomFiles {
        keyring_len,
        log_len,
        ..RoomFiles::default()
    };
    let mut records = Vec::new();
    // A crash between the snapshot's rename and the log's prune leaves covered records behind;
    // they stay in the file (the next prune drops them) but leave the index.
    for found in walked.into_iter().filter(|w| w.entry.seq > covers) {
        files.records.insert(found.entry.seq, found.place);
        records.push(found.entry);
    }
    let index = RoomIndex {
        room,
        keyring,
        snapshot: snapshot.as_ref().map(|(covers_seq, places)| SnapshotIndex {
            covers_seq: *covers_seq,
            parts: places.iter().map(|p| p.length).collect(),
        }),
        records,
    };
    files.snapshot = snapshot;
    Ok(Some((index, files)))
}
