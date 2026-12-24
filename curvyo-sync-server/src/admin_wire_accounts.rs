//! The account parts of the admin socket's messages: the rows of `accounts` and `identities`,
//! the settings of the login and the effective login (ADR 1zr0 note 2026-12-14 decision 5).

use curvyo_account_core::{
    Bytes, Day, Effective, InstanceSettings, Login, LoginOff, SettingKey, SettingValue, UnixTime,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::admin_wire::ErrorWord;

/// One line of `accounts`: what the operator sees of an account (no e-mail, group or token).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AccountRow {
    /// The 32 lowercase hex digits of the id.
    pub(crate) account: String,
    /// The provider id.
    pub(crate) provider: String,
    /// The display name.
    pub(crate) name: String,
    /// The day of the first sign-in, `YYYY-MM-DD`.
    pub(crate) created: String,
    /// The day of the latest sign-in.
    pub(crate) last_sign_in: String,
    /// Whether an `[[admin]]` subject entry names it or a live session holds admin rights.
    pub(crate) admin: bool,
    /// The live sessions.
    pub(crate) sessions: u64,
    /// `enabled`, `disabled` or `deleting`.
    #[serde(default)]
    pub(crate) status: String,
    /// The account's quota in bytes; none is unlimited.
    #[serde(default)]
    pub(crate) quota: Option<u64>,
    /// The rooms linked to it.
    #[serde(default)]
    pub(crate) rooms: u64,
    /// The bytes those store.
    #[serde(default)]
    pub(crate) bytes: u64,
}

/// How many rooms there are and how many have no account (`settings`, `settings-set login`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RoomCounts {
    /// Every room.
    pub(crate) total: u64,
    /// The rooms linked to no account.
    pub(crate) unlinked: u64,
    /// The bytes those store.
    pub(crate) unlinked_bytes: u64,
}

/// One room of an account that is disabled, as the operator's warning lists it: ids, sizes and
/// counts only, no name of a document or a device (none exists on the server).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LinkedRoom {
    /// The 32 lowercase hex digits of the id.
    pub(crate) room: String,
    /// The bytes it stores.
    pub(crate) bytes: u64,
    /// The newest modification time of its files, Unix seconds; 0 when unknown.
    pub(crate) last_write: u64,
    /// The members of its keyring.
    pub(crate) members: u64,
    /// The connections admitted to it now.
    pub(crate) online: u64,
    /// The display names of the other accounts whose device group shares a member with it.
    pub(crate) also_used_by: Vec<String>,
    /// The members of its keyring that no linked device group lists.
    #[serde(default)]
    pub(crate) without_account: u64,
    /// A connector's room: online since when, or offline; none for any other room (criterion
    /// 87).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) connector: Option<crate::admin_wire::ConnectorSeen>,
}

/// One backup record linked to an account, as the operator's view lists it: its id and size,
/// nothing of its content (sealed, the server cannot read it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LinkedBackup {
    /// The 32 lowercase hex digits of the record's id.
    pub(crate) id: String,
    /// The bytes it stores.
    pub(crate) bytes: u64,
}

/// One line of `identities`: a refused sign-in of the last 24 hours.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IdentityRow {
    /// When, in Unix seconds.
    pub(crate) time: u64,
    /// The provider id.
    pub(crate) provider: String,
    /// The 4 characters the person was shown.
    #[serde(rename = "ref")]
    pub(crate) reference: String,
    /// `no-account`, `email-domain`, `group` or `full`.
    pub(crate) reason: String,
    /// The display name the identity would have had.
    pub(crate) name: String,
    /// The provider's `sub`.
    pub(crate) subject: String,
}

/// The login of a word.
pub(crate) fn login_from_word(word: &str) -> Option<Login> {
    [Login::Off, Login::Optional, Login::Required]
        .into_iter()
        .find(|login| login.word() == word)
}

/// The value of a `settings-set` request for `key`; `Invalid` for a value that is none of its
/// kind.
pub(crate) fn parse_value(
    key: SettingKey,
    value: Option<&Value>,
) -> Result<SettingValue, ErrorWord> {
    let value = value.ok_or(ErrorWord::Invalid)?;
    match key {
        SettingKey::RoomQuota | SettingKey::TotalQuota => match value {
            Value::Null => Ok(SettingValue::Quota(None)),
            number => Ok(SettingValue::Quota(Some(Bytes(
                number.as_u64().ok_or(ErrorWord::Invalid)?,
            )))),
        },
        SettingKey::Login => value
            .as_str()
            .and_then(login_from_word)
            .map(SettingValue::Login)
            .ok_or(ErrorWord::Invalid),
        SettingKey::GraceDays => value
            .as_u64()
            .and_then(|days| u16::try_from(days).ok())
            .map(SettingValue::Days)
            .ok_or(ErrorWord::Invalid),
        SettingKey::GraceEnd => value
            .as_str()
            .and_then(Day::parse)
            .map(SettingValue::Day)
            .ok_or(ErrorWord::Invalid),
        SettingKey::CreateOnFirstLogin => value
            .as_bool()
            .map(SettingValue::Flag)
            .ok_or(ErrorWord::Invalid),
    }
}

/// The key of a `settings-set` request.
pub(crate) fn parse_key(word: Option<&str>) -> Result<SettingKey, ErrorWord> {
    [
        SettingKey::RoomQuota,
        SettingKey::TotalQuota,
        SettingKey::Login,
        SettingKey::CreateOnFirstLogin,
        SettingKey::GraceDays,
        SettingKey::GraceEnd,
    ]
    .into_iter()
    .find(|key| Some(key.word()) == word)
    .ok_or(ErrorWord::Invalid)
}

/// The value as the request line carries it.
pub(crate) fn value_json(value: SettingValue) -> Value {
    match value {
        SettingValue::Quota(quota) => quota.map_or(Value::Null, |b| Value::from(b.0)),
        SettingValue::Login(login) => Value::from(login.word()),
        SettingValue::Flag(flag) => Value::from(flag),
        SettingValue::Days(days) => Value::from(days),
        SettingValue::Day(day) => Value::from(day.to_string()),
    }
}

/// `{"room_quota":n,"total_quota":n|null,"login":"..","grace_days":n,"grace_end":n|null,
/// "create_on_first_login":bool}`, in this order (`grace_end` in Unix seconds).
pub(crate) fn settings_json(settings: &InstanceSettings) -> String {
    let total = settings
        .total_quota
        .map_or_else(|| "null".to_owned(), |b| b.0.to_string());
    let end = settings
        .grace_end
        .map_or_else(|| "null".to_owned(), |t| t.0.to_string());
    format!(
        r#"{{"room_quota":{},"total_quota":{total},"login":"{}","grace_days":{},"grace_end":{end},"create_on_first_login":{}}}"#,
        settings.room_quota.0,
        settings.login.word(),
        settings.grace_days,
        settings.create_on_first_login
    )
}

/// `{"login":"..","off_because":null|"no-provider"|"no-https"}`.
pub(crate) fn effective_json(effective: Effective) -> String {
    let because = effective
        .off_because
        .map_or_else(|| "null".to_owned(), |why| format!("\"{}\"", why.word()));
    format!(
        r#"{{"login":"{}","off_because":{because}}}"#,
        effective.login.word()
    )
}

/// The settings of a reply line.
pub(crate) fn parse_settings(object: &serde_json::Map<String, Value>) -> Option<InstanceSettings> {
    let settings = object.get("settings")?.as_object()?;
    let login = login_from_word(settings.get("login")?.as_str()?)?;
    Some(InstanceSettings {
        room_quota: Bytes(settings.get("room_quota")?.as_u64()?),
        total_quota: match settings.get("total_quota")? {
            Value::Null => None,
            other => Some(Bytes(other.as_u64()?)),
        },
        login,
        grace_days: u16::try_from(settings.get("grace_days")?.as_u64()?).ok()?,
        grace_end: match settings.get("grace_end")? {
            Value::Null => None,
            other => Some(UnixTime(other.as_u64()?)),
        },
        create_on_first_login: settings.get("create_on_first_login")?.as_bool()?,
    })
}

/// The effective login of a reply line.
pub(crate) fn parse_effective(object: &serde_json::Map<String, Value>) -> Option<Effective> {
    let effective = object.get("effective_login")?.as_object()?;
    let login = login_from_word(effective.get("login")?.as_str()?)?;
    let off_because = match effective.get("off_because")? {
        Value::Null => None,
        Value::String(word) if word == "no-provider" => Some(LoginOff::NoProvider),
        Value::String(word) if word == "no-https" => Some(LoginOff::NoHttps),
        _ => return None,
    };
    Some(Effective { login, off_because })
}
