//! The instance settings on disk: `accounts/accounts.json` under the data directory, written by a
//! synced temporary file and a rename (ADR 1zr0 note 2026-12-13 decision 4, ADR k68q note
//! 2026-12-13).
//!
//! The file's text is `curvyo-account-core`'s. A missing file means the defaults; it is created
//! at the first settings change, never at start.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use curvyo_account_core::{AccountsFileError, InstanceSettings, SettingsError, decode, encode};
use curvyo_sync_core::{Bytes, Quotas};

use crate::store::{StoreError, TEMP_SUFFIX, io_err, replace, sync_dir};

/// The directory under the data directory.
pub const ACCOUNTS_DIR: &str = "accounts";
/// The file in it.
pub const ACCOUNTS_FILE: &str = "accounts.json";

/// Why the settings cannot be read or written.
#[derive(Debug, thiserror::Error)]
pub enum SettingsStoreError {
    /// The filesystem refused an operation.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The file exists and is not a valid accounts file; the server does not start on it, so a
    /// quota is never silently dropped.
    #[error("{path} is not valid: {source}")]
    Invalid {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        source: AccountsFileError,
    },
    /// The settings to write are out of range; nothing was written.
    #[error(transparent)]
    Setting(#[from] SettingsError),
}

/// The settings under `root`; the defaults when there is no file. A leftover temporary file of a
/// crashed write is removed.
///
/// # Errors
/// `Store` for a read that fails, `Invalid` for a file that is not valid.
pub fn load_settings(root: &Path) -> Result<InstanceSettings, SettingsStoreError> {
    let dir = root.join(ACCOUNTS_DIR);
    let temp = dir.join(format!("{ACCOUNTS_FILE}{TEMP_SUFFIX}"));
    match fs::remove_file(&temp) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(io_err("remove", &temp)(e).into()),
    }
    let path = dir.join(ACCOUNTS_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(InstanceSettings::default()),
        Err(e) => return Err(io_err("read", &path)(e).into()),
    };
    decode(&text).map_err(|source| SettingsStoreError::Invalid { path, source })
}

/// Writes `settings` under `root`, synced before it returns: the old file or the new one, never a
/// mix. The directory is created (and its creation synced) at the first write.
///
/// # Errors
/// `Setting` for an out-of-range value (nothing is written), `Store` for a failing write.
pub fn save_settings(root: &Path, settings: &InstanceSettings) -> Result<(), SettingsStoreError> {
    settings.validate()?;
    let dir = root.join(ACCOUNTS_DIR);
    if !dir.is_dir() {
        fs::create_dir(&dir).map_err(io_err("create", &dir))?;
        sync_dir(root)?;
    }
    replace(&dir, ACCOUNTS_FILE, encode(settings).as_bytes())?;
    Ok(())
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
            .join("../curvyo-account-core/tests/fixtures/accounts_v1_settings.json");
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
}
