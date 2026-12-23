//! Drops a room's dead records from its `log` file after a snapshot swap (ADR 17n3 decision 8
//! and note 2026-12-22): the records of the swapped stream that its snapshot covers leave the
//! index at once; the file loses them by a prefix prune when every dead record lies before the
//! first live one (always so in an untagged room, as in format 3), else by a rewrite of the live
//! records once the dead ones are more than half of the file's bytes. Each rewrite is a temporary
//! file, synced and renamed, then the directory synced, so a crash leaves the old or the new file;
//! the index is rebuilt from the new file.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use curvyo_sync_core::StreamTag;

use crate::room_files::{LOG, RoomFiles, drop_prefix, head_len, walk_log};
use crate::store::{StoreError, TEMP_SUFFIX, io_err, sync_dir};

/// Forgets the records of `tag` up to `covers` and drops dead records from the file by the rule
/// above.
pub(crate) fn drop_covered(
    dir: &Path,
    files: &mut RoomFiles,
    tag: &StreamTag,
    covers: u64,
) -> Result<(), StoreError> {
    let dead: Vec<u64> = files
        .records
        .range(..=covers)
        .map(|(seq, _)| *seq)
        .filter(|seq| files.tag_of(*seq) == *tag)
        .collect();
    for seq in dead {
        files.records.remove(&seq);
        files.tags.remove(&seq);
    }
    let live: u64 = files
        .records
        .iter()
        .map(|(seq, place)| head_len(&files.tag_of(*seq)) + u64::from(place.length))
        .sum();
    let prefix = files
        .records
        .iter()
        .next()
        .map_or(files.log_len, |(seq, place)| {
            place.offset - head_len(&files.tag_of(*seq))
        });
    let dead_bytes = files.log_len.saturating_sub(live);
    // Nothing dead (a stream snapshot that covered no record): a file with records stays as it is.
    if dead_bytes == 0 && files.log_len > 0 {
        return Ok(());
    }
    if dead_bytes == prefix {
        // Always rewritten, as before format 4: an untagged room's files stay what they were.
        drop_prefix(dir, files, prefix)?;
        for place in files.records.values_mut() {
            place.offset -= prefix;
        }
        files.log_len -= prefix;
        return Ok(());
    }
    if dead_bytes.saturating_mul(2) > files.log_len {
        compact(dir, files)?;
    }
    Ok(())
}

/// Rewrites `log` with the live records only, in sequence order, and reads their places back
/// from the new file.
pub(crate) fn compact(dir: &Path, files: &mut RoomFiles) -> Result<(), StoreError> {
    let path = dir.join(LOG);
    let temp = dir.join(format!("{LOG}{TEMP_SUFFIX}"));
    let mut source = File::open(&path).map_err(io_err("open", &path))?;
    let mut out = File::create(&temp).map_err(io_err("create", &temp))?;
    let mut buffer = Vec::new();
    for (seq, place) in &files.records {
        let head = head_len(&files.tag_of(*seq));
        let start = place.offset - head;
        buffer.resize(
            usize::try_from(head + u64::from(place.length)).unwrap_or(usize::MAX),
            0,
        );
        source
            .seek(SeekFrom::Start(start))
            .and_then(|_| source.read_exact(&mut buffer))
            .map_err(io_err("read", &path))?;
        out.write_all(&buffer).map_err(io_err("write", &temp))?;
    }
    out.sync_all().map_err(io_err("sync", &temp))?;
    drop(out);
    fs::rename(&temp, &path).map_err(io_err("rename", &temp))?;
    sync_dir(dir)?;
    let (walked, log_len) = walk_log(&path, u64::MAX)?;
    files.records.clear();
    files.tags.clear();
    for found in walked {
        files.records.insert(found.entry.seq, found.place);
        if found.entry.tag != StreamTag::default() {
            files.tags.insert(found.entry.seq, found.entry.tag);
        }
    }
    files.log_len = log_len;
    Ok(())
}
