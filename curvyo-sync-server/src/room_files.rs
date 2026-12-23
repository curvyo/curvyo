//! The byte layout of a room's `log` and `keyring.log` and where each envelope sits in them:
//! appends at a known length, the index walk of the startup scan, reads at a place and the
//! prefix prune after a snapshot (ADR 1zr0 decision 6).
//!
//! - `log`: records, each `seq: u64`, `kind: u8`, `len: u32`, then for kinds 2 and 3 the stream
//!   `tag: [u8; 16]`, then the envelope; little-endian. Kinds 0 (update) and 1 (asset) are the
//!   untagged part, kinds 2 (tagged update) and 3 (tagged asset) a tagged stream (data directory
//!   format 4, ADR rz9m note 2026-12-22); any other kind is damage. A record whose own stream's
//!   snapshot covers it is dead: it left the index and leaves the file at the next prefix prune or
//!   compaction (`crate::log_compaction`).
//! - `keyring.log`: the `keyring.log` format of `curvyo-crypto-core` (magic, version, then each
//!   entry as a little-endian `u32` length and its bytes).

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;

use curvyo_sync_core::{IndexEntry, RecordKind, StoredRecord, StreamTag};

const ZERO: StreamTag = [0; 16];

use crate::store::{StoreError, TEMP_SUFFIX, io_err, sync_dir};

pub(crate) const KEYRING: &str = "keyring.log";
pub(crate) const LOG: &str = "log";
/// `seq`, `kind` and `len` of a log record.
const RECORD_HEAD: usize = 8 + 1 + 4;
/// The head of a tagged record: [`RECORD_HEAD`] and the tag.
const TAGGED_HEAD: usize = RECORD_HEAD + 16;

/// The bytes before the envelope of a record of stream `tag`.
pub(crate) fn head_len(tag: &StreamTag) -> u64 {
    if *tag == ZERO {
        RECORD_HEAD as u64
    } else {
        TAGGED_HEAD as u64
    }
}

/// Where an envelope sits in a file: its first byte and its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) offset: u64,
    pub(crate) length: u32,
}

/// What the store knows of one room's files: their good lengths and each envelope's place.
#[derive(Debug, Default)]
pub(crate) struct RoomFiles {
    /// The bytes of `keyring.log` that hold complete entries.
    pub(crate) keyring_len: u64,
    /// The bytes of `log` that hold complete records.
    pub(crate) log_len: u64,
    /// Each live record's envelope in `log`, by sequence.
    pub(crate) records: BTreeMap<u64, Place>,
    /// The stream tag of each live tagged record, by sequence (a record not named is untagged).
    pub(crate) tags: BTreeMap<u64, StreamTag>,
    /// The sequence the untagged snapshot covers and each part's envelope in `snapshot`.
    pub(crate) snapshot: Option<(u64, Vec<Place>)>,
    /// Each tagged stream's snapshot in `snapshots/<tag hex>`: the sequence it covers and the
    /// parts' places.
    pub(crate) streams: BTreeMap<StreamTag, (u64, Vec<Place>)>,
    /// The length of each blob in `blobs/<tag hex>`.
    pub(crate) blobs: BTreeMap<StreamTag, u32>,
}

impl RoomFiles {
    /// The stream tag of a live record.
    pub(crate) fn tag_of(&self, seq: u64) -> StreamTag {
        self.tags.get(&seq).copied().unwrap_or(ZERO)
    }

    /// The sequence the snapshot of stream `tag` covers, 0 without one.
    pub(crate) fn covers(&self, tag: &StreamTag) -> u64 {
        let snapshot = if *tag == ZERO {
            self.snapshot.as_ref()
        } else {
            self.streams.get(tag)
        };
        snapshot.map_or(0, |(covers, _)| *covers)
    }
}

/// The magic and version that open every `keyring.log`.
pub(crate) fn keyring_header() -> Vec<u8> {
    // invariant: an empty entry list always encodes (it is the magic and the version byte).
    curvyo_crypto_core::keyring::encode_log(&[]).unwrap_or_default()
}

fn len_u32(len: usize, path: &Path) -> Result<u32, StoreError> {
    u32::try_from(len).map_err(|_| StoreError::Damaged(path.to_owned()))
}

/// The bytes appended to `keyring.log` for one entry, the header first when the file is empty.
pub(crate) fn encode_entry(entry: &[u8], first: bool, path: &Path) -> Result<Vec<u8>, StoreError> {
    let mut bytes = Vec::with_capacity(entry.len() + 8);
    if first {
        bytes.extend_from_slice(&keyring_header());
    }
    bytes.extend_from_slice(&len_u32(entry.len(), path)?.to_le_bytes());
    bytes.extend_from_slice(entry);
    Ok(bytes)
}

/// The bytes of one log record of stream `tag`: kinds 0 and 1 untagged, 2 and 3 with the tag.
pub(crate) fn encode_record(
    record: &StoredRecord,
    tag: &StreamTag,
    path: &Path,
) -> Result<Vec<u8>, StoreError> {
    let kind = match record.kind {
        RecordKind::Update => 0,
        RecordKind::Asset => 1,
        RecordKind::Snapshot => return Err(StoreError::Damaged(path.to_owned())),
    };
    let tagged = *tag != ZERO;
    let mut bytes = Vec::with_capacity(TAGGED_HEAD + record.envelope.len());
    bytes.extend_from_slice(&record.seq.to_le_bytes());
    bytes.push(if tagged { kind + 2 } else { kind });
    bytes.extend_from_slice(&len_u32(record.envelope.len(), path)?.to_le_bytes());
    if tagged {
        bytes.extend_from_slice(tag);
    }
    bytes.extend_from_slice(&record.envelope);
    Ok(bytes)
}

/// The place of the envelope of a record of stream `tag` written at `at`.
pub(crate) fn envelope_place(at: u64, record: &StoredRecord, tag: &StreamTag) -> Place {
    Place {
        offset: at + head_len(tag),
        length: u32::try_from(record.envelope.len()).unwrap_or(u32::MAX),
    }
}

/// Writes `bytes` at `at`, the file's good length, cutting off whatever a failed write left
/// after it; syncs. A file shorter than `at` is refused, never extended. On a failure the file
/// is cut back to `at` if it can be (the caller reads the room back from its files anyway).
pub(crate) fn append_at(path: &Path, at: u64, bytes: &[u8]) -> Result<(), StoreError> {
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)
        .map_err(io_err("open", path))?;
    let len = file.metadata().map_err(io_err("read", path))?.len();
    if len < at {
        // Never extend a file with zeros: memory and disk disagree, the caller rescans.
        return Err(StoreError::Damaged(path.to_owned()));
    }
    let written = (|| {
        if len != at {
            file.set_len(at)?;
        }
        file.seek(SeekFrom::Start(at))?;
        file.write_all(bytes)?;
        file.sync_data()
    })();
    if let Err(e) = written {
        let _ = file.set_len(at);
        return Err(io_err("write", path)(e));
    }
    Ok(())
}

/// Reads `place` of `path`.
pub(crate) fn read_at(path: &Path, place: Place) -> Result<Vec<u8>, StoreError> {
    let mut file = File::open(path).map_err(io_err("open", path))?;
    let mut bytes = vec![0; place.length as usize];
    file.seek(SeekFrom::Start(place.offset))
        .and_then(|_| file.read_exact(&mut bytes))
        .map_err(io_err("read", path))?;
    Ok(bytes)
}

/// The complete keyring entries and the length of the bytes holding them; an empty list for a
/// file shorter than its header.
pub(crate) fn decode_keyring(bytes: &[u8], path: &Path) -> Result<(Vec<Vec<u8>>, u64), StoreError> {
    let header = keyring_header();
    if bytes.len() < header.len() {
        return Ok((Vec::new(), 0));
    }
    if bytes[..header.len()] != header[..] {
        return Err(StoreError::Damaged(path.to_owned()));
    }
    let mut at = header.len();
    let mut entries = Vec::new();
    while let Some(len) = bytes.get(at..at + 4) {
        let mut word = [0; 4];
        word.copy_from_slice(len);
        let len = u32::from_le_bytes(word) as usize;
        let Some(entry) = bytes.get(at + 4..at + 4 + len) else {
            break;
        };
        entries.push(entry.to_vec());
        at += 4 + len;
    }
    Ok((entries, at as u64))
}

/// One record found by [`walk_log`].
pub(crate) struct Walked {
    pub(crate) entry: IndexEntry,
    pub(crate) place: Place,
}

/// Walks the first `limit` bytes of `log` by its record heads without reading an envelope:
/// every complete record and the length of the bytes holding them (a record cut short by a crash
/// ends the walk).
pub(crate) fn walk_log(path: &Path, limit: u64) -> Result<(Vec<Walked>, u64), StoreError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), 0)),
        Err(e) => return Err(io_err("open", path)(e)),
    };
    let total = file
        .metadata()
        .map_err(io_err("read", path))?
        .len()
        .min(limit);
    let mut reader = BufReader::new(file);
    let mut at = 0_u64;
    let mut found = Vec::new();
    let mut head = [0; RECORD_HEAD];
    while at + RECORD_HEAD as u64 <= total {
        reader.read_exact(&mut head).map_err(io_err("read", path))?;
        let (seq, rest) = head.split_at(8);
        let (kind, tagged) = match rest[0] {
            0 => (RecordKind::Update, false),
            1 => (RecordKind::Asset, false),
            2 => (RecordKind::Update, true),
            3 => (RecordKind::Asset, true),
            _ => return Err(StoreError::Damaged(path.to_owned())),
        };
        let mut len = [0; 4];
        len.copy_from_slice(&rest[1..]);
        let length = u32::from_le_bytes(len);
        let mut tag = ZERO;
        if tagged {
            if at + TAGGED_HEAD as u64 > total {
                break;
            }
            reader.read_exact(&mut tag).map_err(io_err("read", path))?;
        }
        let envelope_at = at + head_len(&tag);
        let end = envelope_at + u64::from(length);
        if end > total {
            break;
        }
        let mut seq_bytes = [0; 8];
        seq_bytes.copy_from_slice(seq);
        found.push(Walked {
            entry: IndexEntry {
                seq: u64::from_le_bytes(seq_bytes),
                kind,
                tag,
                length,
            },
            place: Place {
                offset: envelope_at,
                length,
            },
        });
        reader
            .seek_relative(i64::from(length))
            .map_err(io_err("read", path))?;
        at = end;
    }
    Ok((found, at))
}

/// Drops the first `dropped` bytes of `log`, which hold only dead records, by copying the rest to
/// a new file (temp file, sync, rename, directory sync).
pub(crate) fn drop_prefix(dir: &Path, files: &RoomFiles, dropped: u64) -> Result<(), StoreError> {
    let path = dir.join(LOG);
    let temp = dir.join(format!("{LOG}{TEMP_SUFFIX}"));
    let mut out = File::create(&temp).map_err(io_err("create", &temp))?;
    if dropped < files.log_len {
        let mut source = File::open(&path).map_err(io_err("open", &path))?;
        source
            .seek(SeekFrom::Start(dropped))
            .map_err(io_err("read", &path))?;
        io::copy(&mut source.take(files.log_len - dropped), &mut out)
            .map_err(io_err("write", &temp))?;
    }
    out.sync_all().map_err(io_err("sync", &temp))?;
    drop(out);
    fs::rename(&temp, &path).map_err(io_err("rename", &temp))?;
    sync_dir(dir)
}
