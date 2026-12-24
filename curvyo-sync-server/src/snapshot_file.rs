//! A room's `snapshot` file and the parts staged beside it in `snapshot.part/` (ADR 0031
//! decision 11, ADR 0037 decision 7). A tagged stream's `snapshots/<tag hex>` and its staging
//! `staged/<tag hex>/` have the same formats (`crate::stream_files`).
//!
//! - `snapshot` version 2: `"CVYSNAP2"`, `covers_seq: u64`, `count: u32`, then per part `len:
//!   u32` and the signed envelope; little-endian; replaced by write-temp-then-rename. A version 1
//!   file (`covers_seq: u64` and one envelope) reads as one part.
//! - `snapshot.part/<index>`: one staged envelope per file, named by its index in eight decimal
//!   digits; part 0 clears the directory first; the startup scan removes it (an upload cut short
//!   is sent again by its client).

use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::Path;

use crate::room_files::Place;
#[cfg(test)]
use crate::store::read_or_empty;
use crate::store::{StoreError, TEMP_SUFFIX, io_err, sync_dir};

pub(crate) const SNAPSHOT: &str = "snapshot";
pub(crate) const STAGING: &str = "snapshot.part";
const MAGIC: &[u8; 8] = b"CVYSNAP2";

/// A room's newest snapshot: the sequence it covers and its parts.
#[cfg(test)]
pub(crate) type Snapshot = (u64, Vec<Vec<u8>>);

/// The bytes before the first part's length in a version 2 file.
const HEADER_LEN: u64 = 8 + 8 + 4;

/// Writes a snapshot of `parts` covering `covers_seq` (temp file, then rename); returns each
/// part's place in the new file. The caller prunes the log.
pub(crate) fn write(
    dir: &Path,
    covers_seq: u64,
    parts: &[Vec<u8>],
) -> Result<Vec<Place>, StoreError> {
    let sources: Vec<Part<'_>> = parts.iter().map(|p| Part::Bytes(p)).collect();
    write_parts(dir, SNAPSHOT, covers_seq, &sources)
}

/// One part to write: bytes in hand or a staged file streamed from disk.
enum Part<'a> {
    Bytes(&'a [u8]),
    File(std::path::PathBuf),
}

/// Writes the snapshot file `dir/name` of `parts` (temp file, then rename).
fn write_parts(
    dir: &Path,
    name: &str,
    covers_seq: u64,
    parts: &[Part<'_>],
) -> Result<Vec<Place>, StoreError> {
    let temp = dir.join(format!("{name}{TEMP_SUFFIX}"));
    let damaged = || StoreError::Damaged(temp.clone());
    let mut out = File::create(&temp).map_err(io_err("create", &temp))?;
    let count = u32::try_from(parts.len()).map_err(|_| damaged())?;
    let mut header = MAGIC.to_vec();
    header.extend_from_slice(&covers_seq.to_le_bytes());
    header.extend_from_slice(&count.to_le_bytes());
    out.write_all(&header).map_err(io_err("write", &temp))?;
    let mut at = HEADER_LEN;
    let mut places = Vec::with_capacity(parts.len());
    for part in parts {
        let length = match part {
            Part::Bytes(bytes) => u32::try_from(bytes.len()).map_err(|_| damaged())?,
            Part::File(path) => {
                let len = fs::metadata(path).map_err(io_err("read", path))?.len();
                u32::try_from(len).map_err(|_| damaged())?
            }
        };
        out.write_all(&length.to_le_bytes())
            .map_err(io_err("write", &temp))?;
        match part {
            Part::Bytes(bytes) => out.write_all(bytes).map_err(io_err("write", &temp))?,
            Part::File(path) => {
                let mut source = File::open(path).map_err(io_err("open", path))?;
                io::copy(&mut source, &mut out).map_err(io_err("write", &temp))?;
            }
        }
        places.push(Place {
            offset: at + 4,
            length,
        });
        at += 4 + u64::from(length);
    }
    out.sync_all().map_err(io_err("sync", &temp))?;
    drop(out);
    fs::rename(&temp, dir.join(name)).map_err(io_err("rename", &temp))?;
    sync_dir(dir)?;
    Ok(places)
}

/// Stages part `index`; part 0 discards earlier staged parts.
pub(crate) fn stage(dir: &Path, index: u32, envelope: &[u8]) -> Result<(), StoreError> {
    stage_in(&dir.join(STAGING), dir, index, envelope)
}

/// Stages part `index` in the directory `staging` inside `parent`.
pub(crate) fn stage_in(
    staging: &Path,
    parent: &Path,
    index: u32,
    envelope: &[u8],
) -> Result<(), StoreError> {
    if index == 0 {
        drop_staging(staging, parent)?;
    }
    if !staging.is_dir() {
        fs::create_dir(staging).map_err(io_err("create", staging))?;
        sync_dir(parent)?;
    }
    let path = staging.join(format!("{index:08}"));
    let mut file = File::create(&path).map_err(io_err("create", &path))?;
    file.write_all(envelope).map_err(io_err("write", &path))?;
    file.sync_all().map_err(io_err("sync", &path))?;
    sync_dir(staging)
}

/// Makes the `count` staged parts the snapshot covering `covers_seq`, streaming each staged
/// file into the new snapshot; returns each part's place. The caller prunes the log.
pub(crate) fn commit_staged(
    dir: &Path,
    covers_seq: u64,
    count: u32,
) -> Result<Vec<Place>, StoreError> {
    let places = commit_staged_in(&dir.join(STAGING), dir, SNAPSHOT, (covers_seq, count))?;
    drop_staged(dir)?;
    Ok(places)
}

/// Makes the `count` parts staged in `staging` the snapshot file `dir/name` covering
/// `covers_seq`; the caller drops the staging.
pub(crate) fn commit_staged_in(
    staging: &Path,
    dir: &Path,
    name: &str,
    (covers_seq, count): (u64, u32),
) -> Result<Vec<Place>, StoreError> {
    let parts: Vec<Part<'_>> = (0..count)
        .map(|index| Part::File(staging.join(format!("{index:08}"))))
        .collect();
    write_parts(dir, name, covers_seq, &parts)
}

/// Removes the staged parts, if any.
pub(crate) fn drop_staged(dir: &Path) -> Result<(), StoreError> {
    drop_staging(&dir.join(STAGING), dir)
}

/// Removes the staging directory `staging` inside `parent`, if any.
pub(crate) fn drop_staging(staging: &Path, parent: &Path) -> Result<(), StoreError> {
    match fs::remove_dir_all(staging) {
        Ok(()) => sync_dir(parent),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io_err("remove", staging)(e)),
    }
}

/// The room's snapshot, `None` without one.
#[cfg(test)]
pub(crate) fn read(dir: &Path) -> Result<Option<Snapshot>, StoreError> {
    let path = dir.join(SNAPSHOT);
    decode(&read_or_empty(&path)?, &path)
}

/// The sequence the room's snapshot covers and each part's place, read from the lengths without
/// reading a part; `None` without a snapshot.
pub(crate) fn read_index(dir: &Path) -> Result<Option<(u64, Vec<Place>)>, StoreError> {
    read_index_at(&dir.join(SNAPSHOT))
}

/// The index of the snapshot file at `path` (see [`read_index`]).
pub(crate) fn read_index_at(path: &Path) -> Result<Option<(u64, Vec<Place>)>, StoreError> {
    let path = path.to_owned();
    let damaged = || StoreError::Damaged(path.clone());
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_err("open", &path)(e)),
    };
    let total = file.metadata().map_err(io_err("read", &path))?.len();
    if total == 0 {
        return Ok(None);
    }
    let mut reader = BufReader::new(file);
    let mut word = [0; 8];
    reader.read_exact(&mut word).map_err(|_| damaged())?;
    if &word != MAGIC {
        // Version 1: `covers_seq` and one envelope.
        let length = u32::try_from(total - 8).map_err(|_| damaged())?;
        return Ok(Some((
            u64::from_le_bytes(word),
            vec![Place { offset: 8, length }],
        )));
    }
    let mut covers = [0; 8];
    let mut count = [0; 4];
    reader.read_exact(&mut covers).map_err(|_| damaged())?;
    reader.read_exact(&mut count).map_err(|_| damaged())?;
    let mut at = HEADER_LEN;
    let mut places = Vec::new();
    for _ in 0..u32::from_le_bytes(count) {
        let mut len = [0; 4];
        reader.read_exact(&mut len).map_err(|_| damaged())?;
        let length = u32::from_le_bytes(len);
        places.push(Place {
            offset: at + 4,
            length,
        });
        at += 4 + u64::from(length);
        if at > total {
            return Err(damaged());
        }
        reader
            .seek_relative(i64::from(length))
            .map_err(io_err("read", &path))?;
    }
    if at != total || places.is_empty() {
        return Err(damaged());
    }
    Ok(Some((u64::from_le_bytes(covers), places)))
}

#[cfg(test)]
fn encode(covers_seq: u64, parts: &[Vec<u8>], path: &Path) -> Result<Vec<u8>, StoreError> {
    let damaged = || StoreError::Damaged(path.to_owned());
    let mut bytes =
        Vec::with_capacity(8 + 8 + 4 + parts.iter().map(|p| 4 + p.len()).sum::<usize>());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&covers_seq.to_le_bytes());
    let count = u32::try_from(parts.len()).map_err(|_| damaged())?;
    bytes.extend_from_slice(&count.to_le_bytes());
    for part in parts {
        let len = u32::try_from(part.len()).map_err(|_| damaged())?;
        bytes.extend_from_slice(&len.to_le_bytes());
        bytes.extend_from_slice(part);
    }
    Ok(bytes)
}

#[cfg(test)]
fn decode(bytes: &[u8], path: &Path) -> Result<Option<Snapshot>, StoreError> {
    let damaged = || StoreError::Damaged(path.to_owned());
    if bytes.is_empty() {
        return Ok(None);
    }
    let Some(rest) = bytes.strip_prefix(MAGIC) else {
        // Version 1: one envelope.
        let (covers, envelope) = bytes.split_first_chunk::<8>().ok_or_else(damaged)?;
        return Ok(Some((u64::from_le_bytes(*covers), vec![envelope.to_vec()])));
    };
    let (covers, rest) = rest.split_first_chunk::<8>().ok_or_else(damaged)?;
    let (count, mut rest) = rest.split_first_chunk::<4>().ok_or_else(damaged)?;
    let mut parts = Vec::new();
    for _ in 0..u32::from_le_bytes(*count) {
        let (len, tail) = rest.split_first_chunk::<4>().ok_or_else(damaged)?;
        let len = usize::try_from(u32::from_le_bytes(*len)).map_err(|_| damaged())?;
        let part = tail.get(..len).ok_or_else(damaged)?;
        parts.push(part.to_vec());
        rest = &tail[len..];
    }
    if !rest.is_empty() || parts.is_empty() {
        return Err(damaged());
    }
    Ok(Some((u64::from_le_bytes(*covers), parts)))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// The golden version 2 file; regenerate with `CURVYO_UPDATE_GOLDEN=1`.
    #[test]
    fn golden_snapshot_v2() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/snapshot_v2.bin");
        let bytes = encode(7, &[vec![1; 5], vec![2; 3]], &path).unwrap();
        if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
            fs::write(&path, &bytes).unwrap();
        }
        assert_eq!(fs::read(&path).unwrap(), bytes, "snapshot_v2.bin differs");
        assert_eq!(
            decode(&bytes, &path).unwrap(),
            Some((7, vec![vec![1; 5], vec![2; 3]]))
        );
    }

    /// A version 1 file reads as one part; a cut-short or empty-part file is damaged.
    #[test]
    fn version_1_reads_as_one_part_and_damage_is_refused() {
        let path = Path::new("snapshot");
        let mut v1 = 4_u64.to_le_bytes().to_vec();
        v1.extend_from_slice(&[9; 6]);
        assert_eq!(decode(&v1, path).unwrap(), Some((4, vec![vec![9; 6]])));
        assert!(decode(&[1, 2], path).is_err());
        let v2 = encode(4, &[vec![1; 5]], path).unwrap();
        assert!(decode(&v2[..v2.len() - 1], path).is_err());
        assert!(decode(&encode(4, &[], path).unwrap(), path).is_err());
    }

    /// Staged parts become the snapshot on commit and the staging is gone; part 0 restarts it.
    #[test]
    fn staged_parts_are_committed_in_order() {
        let dir = tempfile::tempdir().unwrap();
        stage(dir.path(), 0, b"stale").unwrap();
        stage(dir.path(), 0, b"one").unwrap();
        stage(dir.path(), 1, b"two").unwrap();
        commit_staged(dir.path(), 3, 2).unwrap();
        assert_eq!(
            read(dir.path()).unwrap(),
            Some((3, vec![b"one".to_vec(), b"two".to_vec()]))
        );
        assert!(!dir.path().join(STAGING).exists());
        stage(dir.path(), 0, b"later").unwrap();
        drop_staged(dir.path()).unwrap();
        assert!(!dir.path().join(STAGING).exists());
    }
}
