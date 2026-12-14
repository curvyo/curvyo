//! The account parts of the admin socket's messages: the rows of `accounts` and `identities`,
//! the settings of the login and the effective login (ADR 1zr0 note 2026-12-14 decision 5).

use curvyo_account_core::{
    Bytes, Effective, InstanceSettings, Login, LoginOff, SettingKey, SettingValue,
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

/// The value of a `settings-set` request for `key`; `None` for a value that is none of its kind
/// (`required` is one: it comes with slice b2).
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
        SettingKey::Login => match value.as_str() {
            Some("off") => Ok(SettingValue::Login(Login::Off)),
            Some("optional") => Ok(SettingValue::Login(Login::Optional)),
            _ => Err(ErrorWord::Invalid),
        },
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
    }
}

/// `{"room_quota":n,"total_quota":n|null,"login":"..","create_on_first_login":bool}`, in this
/// order.
pub(crate) fn settings_json(settings: &InstanceSettings) -> String {
    let total = settings
        .total_quota
        .map_or_else(|| "null".to_owned(), |b| b.0.to_string());
    format!(
        r#"{{"room_quota":{},"total_quota":{total},"login":"{}","create_on_first_login":{}}}"#,
        settings.room_quota.0,
        settings.login.word(),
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
    let login = match settings.get("login")?.as_str()? {
        "off" => Login::Off,
        "optional" => Login::Optional,
        _ => return None,
    };
    Some(InstanceSettings {
        room_quota: Bytes(settings.get("room_quota")?.as_u64()?),
        total_quota: match settings.get("total_quota")? {
            Value::Null => None,
            other => Some(Bytes(other.as_u64()?)),
        },
        login,
        create_on_first_login: settings.get("create_on_first_login")?.as_bool()?,
    })
}

/// The effective login of a reply line.
pub(crate) fn parse_effective(object: &serde_json::Map<String, Value>) -> Option<Effective> {
    let effective = object.get("effective_login")?.as_object()?;
    let login = match effective.get("login")?.as_str()? {
        "off" => Login::Off,
        "optional" => Login::Optional,
        _ => return None,
    };
    let off_because = match effective.get("off_because")? {
        Value::Null => None,
        Value::String(word) if word == "no-provider" => Some(LoginOff::NoProvider),
        Value::String(word) if word == "no-https" => Some(LoginOff::NoHttps),
        _ => return None,
    };
    Some(Effective { login, off_because })
}
