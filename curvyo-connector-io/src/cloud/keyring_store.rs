//! `cloud/keyring.bin`: the machine room's keyring entries the connector accepted, appended in
//! causal order, so a cloud that later serves an older keyring is caught (`specs/yccg-cloud`
//! criterion 75, adrs.md §d.2.5).
//!
//! Format: a sequence of records `len u32 (little-endian) ‖ entry (E3, len bytes)`, nothing
//! else; `0600` in the `0700` folder, each append `fsync`ed before the entries take effect. A
//! record cut by a crash at the end is not a record: the file is read up to the last whole one,
//! and the next append first cuts the file back to it (review S5, 2026-12-24).

use std::fs;
use std::io::Write as _;
use std::path::Path;

use curvyo_crypto_core::keyring::Entry;

use super::files::{CLOUD_DIR, CloudFileError};

/// The file in `cloud/`.
pub const KEYRING_FILE: &str = "keyring.bin";
/// The largest entry a record holds; a longer length is damage.
const ENTRY_MAX: usize = 1 << 20;

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> CloudFileError + '_ {
    move |source| CloudFileError::Io {
        path: path.to_owned(),
        source,
    }
}

/// The stored entries; none when the file does not exist yet.
///
/// # Errors
/// [`CloudFileError`] for an unreadable or too open file, or a record that is not an entry.
pub fn load(state_dir: &Path) -> Result<Vec<Entry>, CloudFileError> {
    let path = state_dir.join(CLOUD_DIR).join(KEYRING_FILE);
    if !path.exists() {
        return Ok(Vec::new());
    }
    super::files::check_private(&path)?;
    let bytes = fs::read(&path).map_err(io(&path))?;
    let mut entries = Vec::new();
    let mut at = 0;
    while at + 4 <= bytes.len() {
        let mut len = [0; 4];
        len.copy_from_slice(&bytes[at..at + 4]);
        let len = usize::try_from(u32::from_le_bytes(len)).unwrap_or(usize::MAX);
        if len > ENTRY_MAX {
            return Err(CloudFileError::Damaged {
                path,
                detail: format!("a record of {len} bytes"),
            });
        }
        let Some(record) = bytes.get(at + 4..at + 4 + len) else {
            break; // a torn last record
        };
        let entry = Entry::decode(record).map_err(|e| CloudFileError::Damaged {
            path: path.clone(),
            detail: format!("record at byte {at}: {e}"),
        })?;
        entries.push(entry);
        at += 4 + len;
    }
    Ok(entries)
}

/// The length of the whole records at the start of `bytes` (a torn last record left out); the
/// records' own validity is [`load`]'s.
fn whole_len(bytes: &[u8]) -> usize {
    let mut at = 0;
    while at + 4 <= bytes.len() {
        let mut len = [0; 4];
        len.copy_from_slice(&bytes[at..at + 4]);
        let len = usize::try_from(u32::from_le_bytes(len)).unwrap_or(usize::MAX);
        match at.checked_add(4).and_then(|a| a.checked_add(len)) {
            Some(end) if end <= bytes.len() => at = end,
            _ => break,
        }
    }
    at
}

/// Appends E3-encoded entries, one record each, and `fsync`s; the file is created `0600`. A torn
/// last record (a crash during an earlier append) is cut off first, so the new records follow
/// the last whole one.
///
/// # Errors
/// The I/O error; the entries must then not take effect.
pub fn append(state_dir: &Path, encoded: &[Vec<u8>]) -> Result<(), CloudFileError> {
    let path = state_dir.join(CLOUD_DIR).join(KEYRING_FILE);
    let mut records = Vec::new();
    for entry in encoded {
        let len = u32::try_from(entry.len()).map_err(|_| CloudFileError::Damaged {
            path: path.clone(),
            detail: "an entry over 4 GiB".into(),
        })?;
        records.extend_from_slice(&len.to_le_bytes());
        records.extend_from_slice(entry);
    }
    let mut options = fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    if path.exists() {
        let bytes = fs::read(&path).map_err(io(&path))?;
        let whole = whole_len(&bytes);
        if whole < bytes.len() {
            let file = fs::OpenOptions::new()
                .write(true)
                .open(&path)
                .map_err(io(&path))?;
            file.set_len(u64::try_from(whole).unwrap_or(u64::MAX))
                .map_err(io(&path))?;
            file.sync_all().map_err(io(&path))?;
        }
    }
    let mut file = options.open(&path).map_err(io(&path))?;
    file.write_all(&records).map_err(io(&path))?;
    file.sync_all().map_err(io(&path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_crypto_core::IdentityKeys;
    use curvyo_crypto_core::keyring::Payload;

    fn entries() -> Vec<Entry> {
        let admin = IdentityKeys::from_entropy(&[3; 64]);
        let genesis = Entry::sign(
            Vec::new(),
            &admin,
            Payload::Genesis {
                document_id: curvyo_crypto_core::DocumentId([0xc0; 16]),
                admins: vec![admin.identity()],
                epoch0_wraps: Vec::new(),
            },
        )
        .unwrap();
        let next = Entry::sign(
            vec![genesis.try_hash().unwrap()],
            &admin,
            Payload::RemoveMember {
                member: curvyo_crypto_core::MemberId([9; 32]),
            },
        )
        .unwrap();
        vec![genesis, next]
    }

    /// The stored records are the golden file's bytes, a torn tail is ignored, and the file is
    /// private.
    #[test]
    fn entries_are_appended_as_length_and_entry_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        crate::identity::make_dir(&dir.path().join(CLOUD_DIR)).unwrap();
        assert!(load(dir.path()).unwrap().is_empty());
        let all = entries();
        append(dir.path(), &[all[0].encode().unwrap()]).unwrap();
        append(dir.path(), &[all[1].encode().unwrap()]).unwrap();
        assert_eq!(load(dir.path()).unwrap(), all);
        let path = dir.path().join("cloud/keyring.bin");
        let bytes = fs::read(&path).unwrap();
        let golden = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/cloud/keyring_v1.bin"
        );
        if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
            fs::write(golden, &bytes).unwrap();
        }
        assert_eq!(bytes, fs::read(golden).unwrap(), "golden keyring_v1.bin");
        let mut torn = bytes.clone();
        torn.extend_from_slice(&[200, 0, 0, 0, 1, 2]);
        fs::write(&path, torn).unwrap();
        assert_eq!(load(dir.path()).unwrap(), all);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    /// Review S5 (2026-12-24): an append after a torn tail cuts the tail off first, so the file
    /// reads whole with the new record, as the golden file plus that record.
    #[test]
    fn s5_an_append_after_a_torn_tail_reads_back_whole() {
        let dir = tempfile::tempdir().unwrap();
        crate::identity::make_dir(&dir.path().join(CLOUD_DIR)).unwrap();
        let all = entries();
        append(dir.path(), &[all[0].encode().unwrap()]).unwrap();
        let path = dir.path().join("cloud/keyring.bin");
        let whole = fs::read(&path).unwrap();
        for torn in [&[200, 0, 0, 0, 1, 2][..], &[7, 0][..]] {
            let mut bytes = whole.clone();
            bytes.extend_from_slice(torn);
            fs::write(&path, bytes).unwrap();
            append(dir.path(), &[all[1].encode().unwrap()]).unwrap();
            assert_eq!(load(dir.path()).unwrap(), all, "torn tail {torn:?}");
            let golden = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/cloud/keyring_v1.bin"
            );
            assert_eq!(fs::read(&path).unwrap(), fs::read(golden).unwrap());
            fs::write(&path, &whole).unwrap();
        }
    }
}
