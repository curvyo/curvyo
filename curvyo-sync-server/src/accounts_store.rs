//! The account files on disk: `accounts/accounts.json`, `accounts/sessions.json` and
//! `accounts/audit.log` under the data directory (`accounts/links.json` is `links_store.rs`'s) (ADR 1zr0 note 2026-12-13 decision 4, ADR k68q
//! notes 2026-12-13 and 2026-12-14, data format 3).
//!
//! The files' text is `curvyo-account-core`'s. Each file is created at its first write, never at
//! start: the directory `accounts/` with mode `0700`, the files with mode `0600`. A JSON file is
//! written through a `0600` temporary file (a leftover one is removed first, never reused), synced
//! and renamed, so the old file or the new one is there and never a mix.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use curvyo_account_core::{
    Accounts, AccountsFile, AccountsFileError, InstanceSettings, Sessions, SessionsFileError,
    SettingsError, decode, decode_sessions, encode, encode_sessions,
};
use curvyo_sync_core::{Bytes, Quotas};

use crate::store::{StoreError, TEMP_SUFFIX, io_err, sync_dir};

/// The directory under the data directory.
pub const ACCOUNTS_DIR: &str = "accounts";
/// The settings and accounts file in it.
pub const ACCOUNTS_FILE: &str = "accounts.json";
/// The sessions file in it.
pub const SESSIONS_FILE: &str = "sessions.json";
/// The audit log in it.
pub const AUDIT_FILE: &str = "audit.log";
/// The mode of `accounts/`: its owner only.
#[cfg(unix)]
const DIR_MODE: u32 = 0o700;
/// The mode of the three files: their owner only.
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// Why the account files cannot be read or written.
#[derive(Debug, thiserror::Error)]
pub enum SettingsStoreError {
    /// The filesystem refused an operation.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The file exists and is not a valid accounts file; the server does not start on it, so a
    /// quota or an account is never silently dropped.
    #[error("{path} is not valid: {source}")]
    Invalid {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        source: AccountsFileError,
    },
    /// The sessions file exists and is not valid.
    #[error("{path} is not valid: {source}")]
    InvalidSessions {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        source: SessionsFileError,
    },
    /// The links file exists and is not valid.
    #[error("{path} is not valid: {source}")]
    InvalidLinks {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        source: curvyo_account_core::links_file::LinksFileError,
    },
    /// The settings to write are out of range; nothing was written.
    #[error(transparent)]
    Setting(#[from] SettingsError),
}

/// What the files hold.
#[derive(Debug, Default)]
pub struct Loaded {
    /// The instance settings.
    pub settings: InstanceSettings,
    /// The accounts.
    pub accounts: Accounts,
    /// The sessions, ended ones included.
    pub sessions: Sessions,
}

/// Serialises the audit appends of the hub and the accounts task: one line is one write, and two
/// lines never interleave.
static AUDIT_APPEND: Mutex<()> = Mutex::new(());

pub(crate) fn dir_of(root: &Path) -> PathBuf {
    root.join(ACCOUNTS_DIR)
}

/// Removes the leftover temporary file of a crashed write.
pub(crate) fn remove_leftover(dir: &Path, name: &str) -> Result<(), StoreError> {
    let temp = dir.join(format!("{name}{TEMP_SUFFIX}"));
    match fs::remove_file(&temp) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io_err("remove", &temp)(e)),
    }
}

/// The text of `name` under `dir`, `None` when there is no such file.
pub(crate) fn read_text(dir: &Path, name: &str) -> Result<Option<(PathBuf, String)>, StoreError> {
    let path = dir.join(name);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Some((path, text))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io_err("read", &path)(e)),
    }
}

/// Everything under `root`; the defaults and no sessions when there is no file. Leftover
/// temporary files of crashed writes are removed.
///
/// # Errors
/// `Store` for a read that fails, `Invalid` and `InvalidSessions` for a file that is not valid.
pub fn load(root: &Path) -> Result<Loaded, SettingsStoreError> {
    let dir = dir_of(root);
    remove_leftover(&dir, ACCOUNTS_FILE)?;
    remove_leftover(&dir, SESSIONS_FILE)?;
    let mut loaded = Loaded::default();
    if let Some((path, text)) = read_text(&dir, ACCOUNTS_FILE)? {
        let file = decode(&text).map_err(|source| SettingsStoreError::Invalid { path, source })?;
        loaded.settings = file.settings;
        loaded.accounts = file.accounts;
    }
    if let Some((path, text)) = read_text(&dir, SESSIONS_FILE)? {
        loaded.sessions = decode_sessions(&text)
            .map_err(|source| SettingsStoreError::InvalidSessions { path, source })?;
    }
    Ok(loaded)
}

/// The settings under `root`; the defaults when there is no file.
///
/// # Errors
/// As `load`.
pub fn load_settings(root: &Path) -> Result<InstanceSettings, SettingsStoreError> {
    Ok(load(root)?.settings)
}

/// Writes the settings and accounts, synced before it returns. The directory is created (and its
/// creation synced) at the first write; an `accounts/` or `accounts.json` of slice a4 gets its
/// modes now.
///
/// # Errors
/// `Setting` for an out-of-range value (nothing is written), `Store` for a failing write.
pub fn save_file(root: &Path, file: &AccountsFile) -> Result<(), SettingsStoreError> {
    file.settings.validate()?;
    let dir = ensure_dir(root)?;
    replace_private(&dir, ACCOUNTS_FILE, encode(file).as_bytes())?;
    Ok(())
}

/// Writes `settings` and keeps the accounts the file holds.
///
/// # Errors
/// As `save_file`, and the errors of reading the file's accounts.
pub fn save_settings(root: &Path, settings: &InstanceSettings) -> Result<(), SettingsStoreError> {
    let accounts = load(root)?.accounts;
    save_file(
        root,
        &AccountsFile {
            settings: *settings,
            accounts,
        },
    )
}

/// Writes the sessions, synced before it returns.
///
/// # Errors
/// `Store` for a failing write.
pub fn save_sessions(root: &Path, sessions: &Sessions) -> Result<(), StoreError> {
    let dir = ensure_dir(root)?;
    replace_private(&dir, SESSIONS_FILE, encode_sessions(sessions).as_bytes())
}

/// Appends one audit line (which ends in `\n`) in one write and syncs it. The file is opened
/// for every line, so the operator rotates it by renaming it. A tail without a final newline (a
/// torn write) gets one first, so the torn bytes stay visible.
///
/// # Errors
/// `Store` for a failing open, write or sync; nothing is changed by the caller then.
pub fn append_audit(root: &Path, line: &str) -> Result<(), StoreError> {
    // invariant: the guard protects no data, so a panic elsewhere leaves nothing to poison.
    let _one_at_a_time = AUDIT_APPEND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = ensure_dir(root)?;
    let path = dir.join(AUDIT_FILE);
    let existed = path.exists();
    let mut options = OpenOptions::new();
    options.read(true).append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, FILE_MODE);
    let mut file = options.open(&path).map_err(io_err("open", &path))?;
    let torn = tail_is_torn(&mut file).map_err(io_err("read", &path))?;
    let mut bytes = Vec::with_capacity(line.len() + 1);
    if torn {
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(line.as_bytes());
    file.write_all(&bytes).map_err(io_err("write", &path))?;
    file.sync_data().map_err(io_err("sync", &path))?;
    if !existed {
        sync_dir(&dir)?;
    }
    Ok(())
}

/// Whether the file is not empty and does not end in a newline.
fn tail_is_torn(file: &mut File) -> io::Result<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(false);
    }
    let mut last = [0_u8; 1];
    file.seek(SeekFrom::End(-1))?;
    file.read_exact(&mut last)?;
    Ok(last[0] != b'\n')
}

/// `accounts/`, created with mode `0700` at the first write (and its creation synced); an
/// existing one gets that mode.
pub(crate) fn ensure_dir(root: &Path) -> Result<PathBuf, StoreError> {
    let dir = dir_of(root);
    if dir.is_dir() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&dir)
                .map_err(io_err("stat", &dir))?
                .permissions()
                .mode();
            if mode & 0o777 != DIR_MODE {
                fs::set_permissions(&dir, fs::Permissions::from_mode(DIR_MODE))
                    .map_err(io_err("chmod", &dir))?;
            }
        }
        return Ok(dir);
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, DIR_MODE);
    builder.create(&dir).map_err(io_err("create", &dir))?;
    sync_dir(root)?;
    Ok(dir)
}

/// Replaces `dir/name` by `bytes` through a new temporary file of mode `0600`: a leftover
/// temporary file is removed first, so a wider old one is never reused; synced, renamed, the
/// directory synced.
pub(crate) fn replace_private(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), StoreError> {
    remove_leftover(dir, name)?;
    let temp = dir.join(format!("{name}{TEMP_SUFFIX}"));
    let target = dir.join(name);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, FILE_MODE);
    let mut file = options.open(&temp).map_err(io_err("create", &temp))?;
    file.write_all(bytes).map_err(io_err("write", &temp))?;
    file.sync_all().map_err(io_err("sync", &temp))?;
    drop(file);
    fs::rename(&temp, &target).map_err(io_err("rename", &temp))?;
    sync_dir(dir)
}

/// The relay's quotas for `settings`.
#[must_use]
pub fn quotas_of(settings: &InstanceSettings) -> Quotas {
    Quotas {
        room: Bytes(settings.room_quota.0),
        total: settings.total_quota.map(|total| Bytes(total.0)),
    }
}

#[cfg(test)]
mod tests {
    use curvyo_account_core::{Bytes as Amount, SettingKey};

    use super::*;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn a_missing_file_means_the_defaults_and_start_writes_nothing() {
        let root = dir();
        assert_eq!(
            load_settings(root.path()).unwrap(),
            InstanceSettings::default()
        );
        assert!(!root.path().join(ACCOUNTS_DIR).exists());
    }

    /// The file is the golden text of `curvyo-account-core`, and a write replaces the old one.
    #[test]
    fn settings_are_written_as_the_golden_text_and_read_back() {
        let root = dir();
        save_settings(root.path(), &InstanceSettings::default()).unwrap();
        let path = root.path().join(ACCOUNTS_DIR).join(ACCOUNTS_FILE);
        let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-account-core/tests/fixtures/accounts_v1_b2_defaults.json");
        assert_eq!(fs::read(&path).unwrap(), fs::read(golden).unwrap());
        let next = InstanceSettings::default()
            .with(SettingKey::TotalQuota, Some(Amount(9_000_000_000)))
            .unwrap();
        save_settings(root.path(), &next).unwrap();
        assert_eq!(load_settings(root.path()).unwrap(), next);
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [ACCOUNTS_FILE], "no temporary file is left");
    }

    #[test]
    fn a_damaged_file_stops_the_start_and_a_temporary_leftover_is_removed() {
        let root = dir();
        save_settings(root.path(), &InstanceSettings::default()).unwrap();
        let accounts = root.path().join(ACCOUNTS_DIR);
        let temp = accounts.join(format!("{ACCOUNTS_FILE}{TEMP_SUFFIX}"));
        fs::write(&temp, "half a wri").unwrap();
        load_settings(root.path()).unwrap();
        assert!(!temp.exists());
        fs::write(accounts.join(ACCOUNTS_FILE), "{").unwrap();
        assert!(matches!(
            load_settings(root.path()),
            Err(SettingsStoreError::Invalid { .. })
        ));
    }

    #[test]
    fn an_out_of_range_setting_writes_nothing() {
        let root = dir();
        let settings = InstanceSettings {
            room_quota: Amount(5),
            ..InstanceSettings::default()
        };
        assert!(matches!(
            save_settings(root.path(), &settings),
            Err(SettingsStoreError::Setting(SettingsError::QuotaTooSmall))
        ));
        assert!(!root.path().join(ACCOUNTS_DIR).exists());
    }

    #[test]
    fn the_settings_become_the_relays_quotas() {
        let settings = InstanceSettings {
            room_quota: Amount(3_000_000),
            total_quota: Some(Amount(7_000_000)),
            ..InstanceSettings::default()
        };
        assert_eq!(
            quotas_of(&settings),
            Quotas {
                room: Bytes(3_000_000),
                total: Some(Bytes(7_000_000))
            }
        );
        assert_eq!(quotas_of(&InstanceSettings::default()), Quotas::default());
    }

    /// The two accounts of the golden file survive a write and a read, and the sessions file is
    /// the golden text.
    #[test]
    fn accounts_and_sessions_are_written_as_the_golden_texts_and_read_back() {
        let root = dir();
        let golden =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../curvyo-account-core/tests/fixtures");
        let accounts = fs::read_to_string(golden.join("accounts_v1_b2_two_accounts.json")).unwrap();
        let file = decode(&accounts).unwrap();
        save_file(root.path(), &file).unwrap();
        let dir_path = root.path().join(ACCOUNTS_DIR);
        assert_eq!(
            fs::read_to_string(dir_path.join(ACCOUNTS_FILE)).unwrap(),
            accounts
        );
        let sessions = fs::read_to_string(golden.join("sessions_v1_two.json")).unwrap();
        let read = decode_sessions(&sessions).unwrap();
        save_sessions(root.path(), &read).unwrap();
        assert_eq!(
            fs::read_to_string(dir_path.join(SESSIONS_FILE)).unwrap(),
            sessions
        );
        let loaded = load(root.path()).unwrap();
        assert_eq!((loaded.accounts, loaded.sessions), (file.accounts, read));
        assert_eq!(loaded.settings, file.settings);
    }

    /// `save_settings` changes the settings and keeps the accounts the file holds.
    #[test]
    fn saving_settings_keeps_the_accounts() {
        let root = dir();
        let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-account-core/tests/fixtures/accounts_v1_b2_two_accounts.json");
        let file = decode(&fs::read_to_string(golden).unwrap()).unwrap();
        save_file(root.path(), &file).unwrap();
        let next = InstanceSettings::default()
            .with(SettingKey::TotalQuota, Some(Amount(9_000_000_000)))
            .unwrap();
        save_settings(root.path(), &next).unwrap();
        let loaded = load(root.path()).unwrap();
        assert_eq!(loaded.settings, next);
        assert_eq!(loaded.accounts, file.accounts);
    }

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    /// Data format 3: `accounts/` is `0700`, the three files `0600`; a leftover temporary file of
    /// a wider mode is removed first and never reused.
    #[cfg(unix)]
    #[test]
    fn the_files_have_their_modes_and_a_wider_leftover_is_not_reused() {
        use std::os::unix::fs::PermissionsExt;
        let root = dir();
        let accounts = root.path().join(ACCOUNTS_DIR);
        fs::create_dir(&accounts).unwrap();
        fs::set_permissions(&accounts, fs::Permissions::from_mode(0o755)).unwrap();
        for name in [ACCOUNTS_FILE, SESSIONS_FILE] {
            let leftover = accounts.join(format!("{name}{TEMP_SUFFIX}"));
            fs::write(&leftover, "old").unwrap();
            fs::set_permissions(&leftover, fs::Permissions::from_mode(0o666)).unwrap();
        }
        save_file(root.path(), &AccountsFile::default()).unwrap();
        save_sessions(root.path(), &Sessions::default()).unwrap();
        append_audit(root.path(), "a\n").unwrap();
        assert_eq!(mode(&accounts), 0o700);
        for name in [ACCOUNTS_FILE, SESSIONS_FILE, AUDIT_FILE] {
            assert_eq!(mode(&accounts.join(name)), 0o600, "{name}");
        }
        let mut names: Vec<_> = fs::read_dir(&accounts)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [ACCOUNTS_FILE, AUDIT_FILE, SESSIONS_FILE],
            "no temporary file is left"
        );
    }

    /// The audit log is appended line by line; a torn tail without a newline gets one first, so
    /// the torn bytes stay visible.
    #[test]
    fn audit_lines_are_appended_and_a_torn_tail_is_ended_first() {
        let root = dir();
        append_audit(root.path(), "one\n").unwrap();
        append_audit(root.path(), "two\n").unwrap();
        let log = root.path().join(ACCOUNTS_DIR).join(AUDIT_FILE);
        assert_eq!(fs::read_to_string(&log).unwrap(), "one\ntwo\n");
        fs::OpenOptions::new()
            .append(true)
            .open(&log)
            .unwrap()
            .write_all(b"to")
            .unwrap();
        append_audit(root.path(), "three\n").unwrap();
        assert_eq!(fs::read_to_string(&log).unwrap(), "one\ntwo\nto\nthree\n");
    }

    #[test]
    fn a_damaged_sessions_file_stops_the_start() {
        let root = dir();
        save_sessions(root.path(), &Sessions::default()).unwrap();
        fs::write(root.path().join(ACCOUNTS_DIR).join(SESSIONS_FILE), "{").unwrap();
        assert!(matches!(
            load(root.path()),
            Err(SettingsStoreError::InvalidSessions { .. })
        ));
    }
}
