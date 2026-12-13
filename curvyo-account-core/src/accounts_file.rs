//! The text of `accounts/accounts.json` (ADR k68q note 2026-12-13): pretty JSON with two-space
//! indent and a final newline, holding the instance settings and an empty accounts list.

use serde::Deserialize;

use crate::settings::{InstanceSettings, SettingsError};

/// The file's `format` number; it stays 1 when slice b adds accounts and settings, each read with
/// its default when absent.
pub const ACCOUNTS_FORMAT: u32 = 1;

/// Why a file is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AccountsFileError {
    /// Not JSON of this file's shape: damaged, or an unknown key.
    #[error("the accounts file is damaged: {0}")]
    Damaged(String),
    /// A `format` this build does not read.
    #[error("the accounts file has format {0}, this build reads {ACCOUNTS_FORMAT}")]
    Format(u32),
    /// An account in the list: this build holds settings only, so such a file belongs to a newer
    /// one (data directory format 3, ADR rz9m note 2026-12-13).
    #[error("the accounts file lists accounts, which this build does not read")]
    Accounts,
    /// A setting out of range.
    #[error("the accounts file holds an invalid setting: {0}")]
    Setting(#[from] SettingsError),
}

/// The file as stored; the list is never read in a4, only counted.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    settings: InstanceSettings,
    accounts: Vec<serde_json::Value>,
}

/// The file's text for `settings`: pretty JSON, two-space indent, final newline, written by hand
/// so that every byte is in this function.
#[must_use]
pub fn encode(settings: &InstanceSettings) -> String {
    let total = settings
        .total_quota
        .map_or_else(|| "null".to_owned(), |total| total.0.to_string());
    format!(
        "{{\n  \"format\": {ACCOUNTS_FORMAT},\n  \"settings\": {{\n    \"room_quota\": {},\n    \"total_quota\": {total}\n  }},\n  \"accounts\": []\n}}\n",
        settings.room_quota.0
    )
}

/// The settings in a file's text.
///
/// # Errors
/// See [`AccountsFileError`]: an unknown key, a missing key, a `format` other than
/// [`ACCOUNTS_FORMAT`], a non-empty `accounts` list or a quota below the minimum.
pub fn decode(text: &str) -> Result<InstanceSettings, AccountsFileError> {
    let file: File =
        serde_json::from_str(text).map_err(|e| AccountsFileError::Damaged(e.to_string()))?;
    if file.format != ACCOUNTS_FORMAT {
        return Err(AccountsFileError::Format(file.format));
    }
    if !file.accounts.is_empty() {
        return Err(AccountsFileError::Accounts);
    }
    file.settings.validate()?;
    Ok(file.settings)
}
