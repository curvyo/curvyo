//! The text of `accounts/accounts.json` (ADR k68q notes 2026-12-13 and 2026-12-14): pretty JSON
//! with two-space indent and a final newline, holding the instance settings and the accounts.

use serde::Deserialize;

use crate::account::{ACCOUNTS_MAX, Account, AccountStatus, Accounts};
use crate::claims::{NAME_BYTES_MAX, NAME_CHARS_MAX};
use crate::ids::{AccountId, ProviderId};
use crate::settings::{Bytes, InstanceSettings, QUOTA_MIN, SettingsError};
use crate::time::Day;

/// The file's `format` number; it stays 1 when slice b adds accounts and settings, each read with
/// its default when absent.
pub const ACCOUNTS_FORMAT: u32 = 1;

/// Why a file is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AccountsFileError {
    /// Not JSON of this file's shape: damaged, an unknown key, or a value this build does not read.
    #[error("the accounts file is damaged: {0}")]
    Damaged(String),
    /// A `format` this build does not read.
    #[error("the accounts file has format {0}, this build reads {ACCOUNTS_FORMAT}")]
    Format(u32),
    /// A setting out of range.
    #[error("the accounts file holds an invalid setting: {0}")]
    Setting(#[from] SettingsError),
}

/// What the file holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccountsFile {
    /// The instance settings.
    pub settings: InstanceSettings,
    /// The accounts.
    pub accounts: Accounts,
}

/// One account as stored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    provider: String,
    issuer: String,
    subject: String,
    display_name: String,
    created: String,
    last_sign_in: String,
    #[serde(default)]
    quota: Option<Bytes>,
    #[serde(default)]
    status: Option<String>,
}

/// The file as stored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    settings: InstanceSettings,
    accounts: Vec<Record>,
}

/// A string as JSON text.
fn json(text: &str) -> String {
    // invariant: serializing a `&str` cannot fail; the fallback is the empty string.
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned())
}

/// The file's text: pretty JSON, two-space indent, final newline, the accounts sorted by id,
/// written by hand so that every byte is in this function. Every key is written, in the order of
/// ADR k68q note 2026-12-14 (b2).
#[must_use]
pub fn encode(file: &AccountsFile) -> String {
    let settings = &file.settings;
    let total = settings
        .total_quota
        .map_or_else(|| "null".to_owned(), |total| total.0.to_string());
    let grace_end = settings
        .grace_end
        .map_or_else(|| "null".to_owned(), |end| end.0.to_string());
    let records: Vec<String> = file
        .accounts
        .iter()
        .map(|a| {
            format!(
                "    {{\n      \"id\": \"{}\",\n      \"provider\": {},\n      \"issuer\": {},\n      \"subject\": {},\n      \"display_name\": {},\n      \"created\": \"{}\",\n      \"last_sign_in\": \"{}\",\n      \"quota\": {},\n      \"status\": \"{}\"\n    }}",
                a.id,
                json(a.provider.as_str()),
                json(&a.issuer),
                json(&a.subject),
                json(&a.display_name),
                a.created,
                a.last_sign_in,
                a.quota
                    .map_or_else(|| "null".to_owned(), |quota| quota.0.to_string()),
                a.status.word()
            )
        })
        .collect();
    let list = if records.is_empty() {
        "[]".to_owned()
    } else {
        format!("[\n{}\n  ]", records.join(",\n"))
    };
    format!(
        "{{\n  \"format\": {ACCOUNTS_FORMAT},\n  \"settings\": {{\n    \"room_quota\": {},\n    \"total_quota\": {total},\n    \"login\": \"{}\",\n    \"grace_days\": {},\n    \"grace_end\": {grace_end},\n    \"create_on_first_login\": {}\n  }},\n  \"accounts\": {list}\n}}\n",
        settings.room_quota.0,
        settings.login.word(),
        settings.grace_days,
        settings.create_on_first_login
    )
}

/// The settings and accounts in a file's text.
///
/// # Errors
/// See [`AccountsFileError`]: an unknown or missing key, a grace end that is set while login is
/// not `required` or missing while it is, a `format` other than [`ACCOUNTS_FORMAT`], a quota below
/// the minimum (an account's too), an account record that is not valid, twice the same id or
/// identity, or more than [`ACCOUNTS_MAX`] accounts.
pub fn decode(text: &str) -> Result<AccountsFile, AccountsFileError> {
    let file: File =
        serde_json::from_str(text).map_err(|e| AccountsFileError::Damaged(e.to_string()))?;
    if file.format != ACCOUNTS_FORMAT {
        return Err(AccountsFileError::Format(file.format));
    }
    file.settings.validate()?;
    let mut accounts = Accounts::default();
    for record in file.accounts {
        let damaged = |what: &str| AccountsFileError::Damaged(format!("an account's {what}"));
        if record.display_name.chars().count() > NAME_CHARS_MAX
            || record.display_name.len() > NAME_BYTES_MAX
        {
            return Err(damaged("display name"));
        }
        let account = Account {
            id: AccountId::parse(&record.id).ok_or_else(|| damaged("id"))?,
            provider: ProviderId::new(&record.provider).ok_or_else(|| damaged("provider"))?,
            issuer: record.issuer,
            subject: record.subject,
            display_name: record.display_name,
            created: Day::parse(&record.created).ok_or_else(|| damaged("created day"))?,
            last_sign_in: Day::parse(&record.last_sign_in)
                .ok_or_else(|| damaged("last sign-in day"))?,
            quota: record.quota,
            status: match record.status {
                None => AccountStatus::Enabled,
                Some(word) => AccountStatus::from_word(&word).ok_or_else(|| damaged("status"))?,
            },
        };
        if account.quota.is_some_and(|quota| quota < QUOTA_MIN) {
            return Err(SettingsError::QuotaTooSmall.into());
        }
        accounts
            .insert(account)
            .map_err(|e| AccountsFileError::Damaged(e.to_string()))?;
    }
    debug_assert!(accounts.len() <= ACCOUNTS_MAX);
    Ok(AccountsFile {
        settings: file.settings,
        accounts,
    })
}
