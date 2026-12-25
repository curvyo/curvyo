//! The `cloud/` folder of the state directory: `link.json` (where the machine room is) and
//! `identity.key` (the connector's member key), both `0600` in a `0700` folder, refused when
//! group or others may read them (`specs/yccg-cloud` criterion 79, adrs.md §d.2.5).
//!
//! `link.json` format 1, written by the enrolment (plan stage d2c):
//! `{"format":1,"url":"wss://…","room":"<32 hex>","genesis":"<64 hex>","state":"linked"}`;
//! `genesis` (required, review S2) is the hash of the machine room's genesis entry the app named
//! in its sealed welcome: the connector's replay takes no other root
//! (`MemberKeyring::pinned`). Golden `tests/fixtures/cloud/link_v1.json`. `identity.key`
//! is the 64 raw entropy bytes of the identity, nothing else. The enrolment writes the folder in
//! one step ([`install`]): either the connector is enrolled or it is not.

use std::fs;
use std::path::{Path, PathBuf};

use curvyo_crypto_core::IdentityKeys;
use curvyo_sync_core::RoomId;
use serde::{Deserialize, Serialize};
use zeroize::Zeroize as _;

use crate::identity::{make_dir, write_private};

/// The folder in the state directory.
pub const CLOUD_DIR: &str = "cloud";
/// Where the machine room is.
pub const LINK_FILE: &str = "link.json";
/// The connector's member key.
pub const IDENTITY_KEY_FILE: &str = "identity.key";
/// The next member key while a rotation waits for an owner's app (adrs.md §d.2.9).
pub const NEXT_IDENTITY_KEY_FILE: &str = "next-identity.key";
/// Where the enrolment writes the folder before it renames it to [`CLOUD_DIR`].
const STAGING_DIR: &str = "cloud.new";
/// The only `link.json` format this build reads and writes.
pub const LINK_FORMAT: u32 = 1;

/// The link's stored state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LinkState {
    /// Enrolled: the link dials.
    Linked,
    /// The cloud deleted the machine room: no more dials.
    Deleted,
    /// The connector was removed from its room: no more dials.
    Removed,
}

impl LinkState {
    /// The word `link.json`, the console and `admin.log` write.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Linked => "linked",
            Self::Deleted => "deleted",
            Self::Removed => "removed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkJson {
    format: u32,
    url: String,
    room: String,
    genesis: String,
    state: LinkState,
}

/// The stored link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudLink {
    /// The cloud's address.
    pub url: String,
    /// The machine room.
    pub room: RoomId,
    /// The hash of the machine room's genesis entry, as the enrolling app named it (required in
    /// format 1, review S2).
    pub genesis: [u8; 32],
    /// Its state.
    pub state: LinkState,
}

/// What is wrong with the `cloud/` files; the start is refused.
#[derive(Debug, thiserror::Error)]
pub enum CloudFileError {
    /// A file or the folder cannot be read.
    #[error("{}: {source}", .path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// A file group or others may read.
    #[error("{}: readable by others; run chmod 600 on it", .path.display())]
    TooOpen {
        /// The file.
        path: PathBuf,
    },
    /// A file that is not what this build writes.
    #[error("{}: damaged ({detail})", .path.display())]
    Damaged {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        detail: String,
    },
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> CloudFileError + '_ {
    move |source| CloudFileError::Io {
        path: path.to_owned(),
        source,
    }
}

fn damaged(path: &Path, detail: impl Into<String>) -> CloudFileError {
    CloudFileError::Damaged {
        path: path.to_owned(),
        detail: detail.into(),
    }
}

#[cfg(unix)]
pub(super) fn check_private(path: &Path) -> Result<(), CloudFileError> {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = fs::metadata(path).map_err(io(path))?.permissions().mode();
    if mode & 0o077 != 0 {
        return Err(CloudFileError::TooOpen {
            path: path.to_owned(),
        });
    }
    Ok(())
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)] // the same signature as the Unix check
pub(super) fn check_private(_path: &Path) -> Result<(), CloudFileError> {
    Ok(())
}

fn room_from_hex(text: &str) -> Option<RoomId> {
    let bytes = crate::hex::decode(text)?;
    Some(RoomId(bytes.try_into().ok()?))
}

/// Reads the link and the key from `state_dir/cloud/`; `None` when there is no `link.json` (not
/// enrolled).
///
/// # Errors
/// [`CloudFileError`] for a file that is unreadable, too open or damaged, and for a missing key.
pub fn load(state_dir: &Path) -> Result<Option<(CloudLink, IdentityKeys)>, CloudFileError> {
    let dir = state_dir.join(CLOUD_DIR);
    let link_path = dir.join(LINK_FILE);
    if !link_path.exists() {
        return Ok(None);
    }
    check_private(&dir)?;
    check_private(&link_path)?;
    let text = fs::read_to_string(&link_path).map_err(io(&link_path))?;
    let json: LinkJson =
        serde_json::from_str(&text).map_err(|e| damaged(&link_path, e.to_string()))?;
    if json.format != LINK_FORMAT {
        return Err(damaged(
            &link_path,
            format!("format {}, this build reads {LINK_FORMAT}", json.format),
        ));
    }
    let room = room_from_hex(&json.room).ok_or_else(|| damaged(&link_path, "room"))?;
    let genesis = crate::hex::decode(&json.genesis)
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| damaged(&link_path, "genesis"))?;
    let key_path = dir.join(IDENTITY_KEY_FILE);
    check_private(&key_path)?;
    let mut bytes = fs::read(&key_path).map_err(io(&key_path))?;
    let keys = <[u8; 64]>::try_from(bytes.as_slice())
        .map(|entropy| IdentityKeys::from_entropy(&entropy))
        .map_err(|_| damaged(&key_path, "not 64 bytes"));
    bytes.zeroize();
    let link = CloudLink {
        url: json.url,
        room,
        genesis,
        state: json.state,
    };
    Ok(Some((link, keys?)))
}

/// Writes `link` to `state_dir/cloud/link.json` (`0600`, written whole and renamed).
///
/// # Errors
/// The I/O error.
pub fn store(state_dir: &Path, link: &CloudLink) -> Result<(), CloudFileError> {
    let dir = state_dir.join(CLOUD_DIR);
    make_dir(&dir).map_err(io(&dir))?;
    write_link(&dir, link)
}

fn write_link(dir: &Path, link: &CloudLink) -> Result<(), CloudFileError> {
    let path = dir.join(LINK_FILE);
    let json = LinkJson {
        format: LINK_FORMAT,
        url: link.url.clone(),
        room: crate::hex::encode(&link.room.0),
        genesis: crate::hex::encode(&link.genesis),
        state: link.state,
    };
    let mut text =
        serde_json::to_string_pretty(&json).map_err(|e| damaged(&path, e.to_string()))?;
    text.push('\n');
    write_private(&path, text.as_bytes()).map_err(io(&path))
}

/// The enrolment's one step (`specs/yccg-cloud` adrs.md §d.2.4 step 5): `identity.key`,
/// `link.json` and an empty `keyring.bin` written into `cloud.new/`, which is then renamed to
/// `cloud/`. A `cloud/` of an earlier enrolment must be gone ([`remove`]).
///
/// # Errors
/// The I/O error; nothing is enrolled then.
pub fn install(
    state_dir: &Path,
    link: &CloudLink,
    entropy: &[u8; 64],
) -> Result<(), CloudFileError> {
    let staging = state_dir.join(STAGING_DIR);
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(io(&staging))?;
    }
    make_dir(&staging).map_err(io(&staging))?;
    let key = staging.join(IDENTITY_KEY_FILE);
    write_private(&key, entropy).map_err(io(&key))?;
    write_link(&staging, link)?;
    let ring = staging.join(super::keyring_store::KEYRING_FILE);
    write_private(&ring, &[]).map_err(io(&ring))?;
    let dir = state_dir.join(CLOUD_DIR);
    fs::rename(&staging, &dir).map_err(io(&dir))?;
    Ok(())
}

/// Deletes `cloud/` (a failed enrolment, a move to another owner); nothing when it is absent.
///
/// # Errors
/// The I/O error.
pub fn remove(state_dir: &Path) -> Result<(), CloudFileError> {
    let dir = state_dir.join(CLOUD_DIR);
    match fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(&dir)(e)),
        _ => Ok(()),
    }
}

/// Writes the 64 entropy bytes of the next member key (`0600`, before the first byte): a
/// rotation waits for an owner's app.
///
/// # Errors
/// The I/O error.
pub fn store_next_identity(state_dir: &Path, entropy: &[u8; 64]) -> Result<(), CloudFileError> {
    let path = state_dir.join(CLOUD_DIR).join(NEXT_IDENTITY_KEY_FILE);
    write_private(&path, entropy).map_err(io(&path))
}

/// The next member key while a rotation waits; `None` when none waits.
///
/// # Errors
/// A file that is unreadable, too open or not 64 bytes.
pub fn load_next_identity(state_dir: &Path) -> Result<Option<IdentityKeys>, CloudFileError> {
    let path = state_dir.join(CLOUD_DIR).join(NEXT_IDENTITY_KEY_FILE);
    if !path.exists() {
        return Ok(None);
    }
    check_private(&path)?;
    let mut bytes = fs::read(&path).map_err(io(&path))?;
    let keys = <[u8; 64]>::try_from(bytes.as_slice())
        .map(|entropy| IdentityKeys::from_entropy(&entropy))
        .map_err(|_| damaged(&path, "not 64 bytes"));
    bytes.zeroize();
    keys.map(Some)
}

/// The next identity was admitted: `next-identity.key` replaces `identity.key` (one rename).
///
/// # Errors
/// The I/O error.
pub fn promote_next_identity(state_dir: &Path) -> Result<(), CloudFileError> {
    let dir = state_dir.join(CLOUD_DIR);
    let next = dir.join(NEXT_IDENTITY_KEY_FILE);
    fs::rename(&next, dir.join(IDENTITY_KEY_FILE)).map_err(io(&next))
}

/// Whether `state_dir` holds an enrolment (`cloud/link.json`).
#[must_use]
pub fn enrolled(state_dir: &Path) -> bool {
    state_dir.join(CLOUD_DIR).join(LINK_FILE).exists()
}

/// Writes the 64 entropy bytes of the connector's member key (`0600`, before the first byte).
///
/// # Errors
/// The I/O error.
pub fn store_identity(state_dir: &Path, entropy: &[u8; 64]) -> Result<(), CloudFileError> {
    let dir = state_dir.join(CLOUD_DIR);
    make_dir(&dir).map_err(io(&dir))?;
    let path = dir.join(IDENTITY_KEY_FILE);
    write_private(&path, entropy).map_err(io(&path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> CloudLink {
        CloudLink {
            url: "wss://cloud.example.org".into(),
            room: RoomId([0xc0; 16]),
            genesis: [0x5e; 32],
            state: LinkState::Linked,
        }
    }

    #[test]
    fn the_link_and_the_key_are_stored_private_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path()).unwrap().is_none(), "not enrolled");
        store(dir.path(), &link()).unwrap();
        store_identity(dir.path(), &[7; 64]).unwrap();
        let (read, keys) = load(dir.path()).unwrap().unwrap();
        assert_eq!(read, link());
        assert_eq!(
            keys.identity(),
            IdentityKeys::from_entropy(&[7; 64]).identity()
        );
        let text = fs::read_to_string(dir.path().join("cloud/link.json")).unwrap();
        let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/cloud/link_v1.json");
        if std::env::var_os("UPDATE_YCCG_D_FIXTURES").is_some() {
            fs::create_dir_all(golden.parent().unwrap()).unwrap();
            fs::write(&golden, &text).unwrap();
        }
        assert_eq!(
            text,
            fs::read_to_string(&golden).unwrap(),
            "golden `tests/fixtures/cloud/link_v1.json`, written byte for byte"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = |p: &str| {
                fs::metadata(dir.path().join(p))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777
            };
            assert_eq!(mode("cloud"), 0o700);
            assert_eq!(mode("cloud/link.json"), 0o600);
            assert_eq!(mode("cloud/identity.key"), 0o600);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_key_others_may_read_stops_the_start() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        store(dir.path(), &link()).unwrap();
        store_identity(dir.path(), &[7; 64]).unwrap();
        let key = dir.path().join("cloud/identity.key");
        fs::set_permissions(&key, fs::Permissions::from_mode(0o640)).unwrap();
        assert!(matches!(
            load(dir.path()),
            Err(CloudFileError::TooOpen { path }) if path == key
        ));
    }

    #[test]
    fn the_enrolment_installs_the_folder_in_one_step_with_the_genesis() {
        let dir = tempfile::tempdir().unwrap();
        let enrolled = link();
        install(dir.path(), &enrolled, &[7; 64]).unwrap();
        assert!(!dir.path().join("cloud.new").exists());
        assert!(super::enrolled(dir.path()));
        let (read, _) = load(dir.path()).unwrap().unwrap();
        assert_eq!(read, enrolled);
        assert_eq!(
            fs::read(dir.path().join("cloud/keyring.bin")).unwrap(),
            Vec::<u8>::new()
        );
        let text = fs::read_to_string(dir.path().join("cloud/link.json")).unwrap();
        assert!(text.contains(&format!("\"genesis\": \"{}\"", "5e".repeat(32))));
        remove(dir.path()).unwrap();
        assert!(!super::enrolled(dir.path()));
        remove(dir.path()).unwrap();
    }

    #[test]
    fn a_next_identity_is_stored_private_and_promoted_by_one_rename() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), &link(), &[7; 64]).unwrap();
        assert!(load_next_identity(dir.path()).unwrap().is_none());
        store_next_identity(dir.path(), &[8; 64]).unwrap();
        let next = load_next_identity(dir.path()).unwrap().unwrap();
        assert_eq!(
            next.identity(),
            IdentityKeys::from_entropy(&[8; 64]).identity()
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(dir.path().join("cloud/next-identity.key"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        promote_next_identity(dir.path()).unwrap();
        assert!(load_next_identity(dir.path()).unwrap().is_none());
        let (_, keys) = load(dir.path()).unwrap().unwrap();
        assert_eq!(keys.identity(), next.identity());
    }

    /// Review S8 (2026-12-24): the golden `link.json` format 1 reads as the link it was written
    /// from; review S2: a `link.json` without `genesis` is damaged and stops the start.
    #[test]
    fn the_golden_link_reads_and_one_without_a_genesis_is_damaged() {
        let dir = tempfile::tempdir().unwrap();
        store_identity(dir.path(), &[7; 64]).unwrap();
        let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/cloud/link_v1.json");
        let text = fs::read_to_string(golden).unwrap();
        let path = dir.path().join("cloud/link.json");
        write_private(&path, text.as_bytes()).unwrap();
        assert_eq!(load(dir.path()).unwrap().unwrap().0, link());
        let without: String = text
            .lines()
            .filter(|l| !l.contains("\"genesis\""))
            .flat_map(|l| [l, "\n"])
            .collect();
        write_private(&path, without.as_bytes()).unwrap();
        assert!(matches!(
            load(dir.path()),
            Err(CloudFileError::Damaged { .. })
        ));
    }

    #[test]
    fn a_short_key_and_another_format_are_damaged() {
        let dir = tempfile::tempdir().unwrap();
        store(dir.path(), &link()).unwrap();
        store_identity(dir.path(), &[7; 64]).unwrap();
        write_private(&dir.path().join("cloud/identity.key"), &[1; 32]).unwrap();
        assert!(matches!(
            load(dir.path()),
            Err(CloudFileError::Damaged { .. })
        ));
        store_identity(dir.path(), &[7; 64]).unwrap();
        let path = dir.path().join("cloud/link.json");
        let text = fs::read_to_string(&path)
            .unwrap()
            .replace("\"format\": 1", "\"format\": 2");
        write_private(&path, text.as_bytes()).unwrap();
        assert!(matches!(
            load(dir.path()),
            Err(CloudFileError::Damaged { .. })
        ));
    }
}
