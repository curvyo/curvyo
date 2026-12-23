//! A room's tagged files of data directory format 4 (ADR rz9m note 2026-12-22): each tagged
//! stream's snapshot `snapshots/<tag hex>` (the `snapshot` file format), its staged parts
//! `staged/<tag hex>/`, and each blob `blobs/<tag hex>` (the envelope's bytes). Each directory is
//! created at its first write; every write is a temporary file, synced and renamed, then the
//! directory synced.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use curvyo_sync_core::StreamTag;

use crate::room_files::Place;
use crate::snapshot_file;
use crate::store::{StoreError, TEMP_SUFFIX, io_err, read_or_empty, replace, sync_dir};

/// The tagged streams' snapshots.
pub(crate) const SNAPSHOTS: &str = "snapshots";
/// The tagged streams' staged parts.
pub(crate) const STAGED: &str = "staged";
/// The blobs.
pub(crate) const BLOBS: &str = "blobs";

/// The 32 lowercase hex digits naming a tag's files.
pub(crate) fn tag_hex(tag: &StreamTag) -> String {
    use std::fmt::Write as _;
    tag.iter().fold(String::with_capacity(32), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

fn tag_from_hex(name: &str) -> Option<StreamTag> {
    crate::store::room_from_hex(name).map(|room| room.0)
}

/// `room_dir/name`, created (and its creation synced) if missing.
fn made_dir(room_dir: &Path, name: &str) -> Result<PathBuf, StoreError> {
    let dir = room_dir.join(name);
    if !dir.is_dir() {
        fs::create_dir(&dir).map_err(io_err("create", &dir))?;
        sync_dir(room_dir)?;
    }
    Ok(dir)
}

/// Stages part `index` of the stream's snapshot; part 0 discards its earlier staged parts.
pub(crate) fn stage(
    room_dir: &Path,
    tag: &StreamTag,
    index: u32,
    envelope: &[u8],
) -> Result<(), StoreError> {
    let staged = made_dir(room_dir, STAGED)?;
    snapshot_file::stage_in(&staged.join(tag_hex(tag)), &staged, index, envelope)
}

/// Makes the `count` staged parts the stream's snapshot covering `covers_seq`; returns each
/// part's place in `snapshots/<tag hex>`.
pub(crate) fn commit(
    room_dir: &Path,
    tag: &StreamTag,
    covers_seq: u64,
    count: u32,
) -> Result<Vec<Place>, StoreError> {
    let snapshots = made_dir(room_dir, SNAPSHOTS)?;
    let name = tag_hex(tag);
    let staging = room_dir.join(STAGED).join(&name);
    let places = snapshot_file::commit_staged_in(&staging, &snapshots, &name, (covers_seq, count))?;
    drop_staged(room_dir, tag)?;
    Ok(places)
}

/// Removes the stream's staged parts, if any.
pub(crate) fn drop_staged(room_dir: &Path, tag: &StreamTag) -> Result<(), StoreError> {
    let staged = room_dir.join(STAGED);
    snapshot_file::drop_staging(&staged.join(tag_hex(tag)), &staged)
}

/// The path of the stream's snapshot file.
pub(crate) fn snapshot_path(room_dir: &Path, tag: &StreamTag) -> PathBuf {
    room_dir.join(SNAPSHOTS).join(tag_hex(tag))
}

/// Stores or replaces the tag's blob; returns its length.
pub(crate) fn write_blob(
    room_dir: &Path,
    tag: &StreamTag,
    envelope: &[u8],
) -> Result<u32, StoreError> {
    let blobs = made_dir(room_dir, BLOBS)?;
    replace(&blobs, &tag_hex(tag), envelope)?;
    u32::try_from(envelope.len()).map_err(|_| StoreError::Damaged(blobs.join(tag_hex(tag))))
}

/// The tag's stored blob.
pub(crate) fn read_blob(room_dir: &Path, tag: &StreamTag) -> Result<Vec<u8>, StoreError> {
    read_or_empty(&room_dir.join(BLOBS).join(tag_hex(tag)))
}

/// What the room holds of tagged files: each stream's snapshot places and each blob's length,
/// read without writing; leftover temporary files and staged parts are ignored.
#[derive(Debug, Default)]
pub(crate) struct Tagged {
    pub(crate) streams: Vec<(StreamTag, (u64, Vec<Place>))>,
    pub(crate) blobs: Vec<(StreamTag, u32)>,
}

/// Reads the room's tagged files back.
pub(crate) fn read(room_dir: &Path) -> Result<Tagged, StoreError> {
    let mut tagged = Tagged::default();
    for (tag, path) in tagged_files(&room_dir.join(SNAPSHOTS))? {
        if let Some(index) = snapshot_file::read_index_at(&path)? {
            tagged.streams.push((tag, index));
        }
    }
    for (tag, path) in tagged_files(&room_dir.join(BLOBS))? {
        let len = fs::metadata(&path).map_err(io_err("read", &path))?.len();
        let len = u32::try_from(len).map_err(|_| StoreError::Damaged(path.clone()))?;
        tagged.blobs.push((tag, len));
    }
    Ok(tagged)
}

/// At the start: the staged parts and the temporary files of a cut write are removed (an upload
/// cut short is sent again by its client; a blob put cut short was never acknowledged).
pub(crate) fn clean(room_dir: &Path) -> Result<(), StoreError> {
    let staged = room_dir.join(STAGED);
    match fs::remove_dir_all(&staged) {
        Ok(()) => sync_dir(room_dir)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(io_err("remove", &staged)(e)),
    }
    for name in [SNAPSHOTS, BLOBS] {
        let dir = room_dir.join(name);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for item in entries {
            let path = item.map_err(io_err("read", &dir))?.path();
            let temp = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(TEMP_SUFFIX));
            if temp {
                fs::remove_file(&path).map_err(io_err("remove", &path))?;
            }
        }
    }
    Ok(())
}

/// The files of `dir` named by a tag, ascending by tag; none when `dir` is missing.
fn tagged_files(dir: &Path) -> Result<Vec<(StreamTag, PathBuf)>, StoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io_err("read", dir)(e)),
    };
    let mut found = Vec::new();
    for item in entries {
        let item = item.map_err(io_err("read", dir))?;
        if let Some(tag) = item.file_name().to_str().and_then(tag_from_hex) {
            found.push((tag, item.path()));
        }
    }
    found.sort();
    Ok(found)
}
