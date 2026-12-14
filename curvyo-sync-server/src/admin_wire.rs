//! The admin socket's messages: one JSON line each way (ADR 1zr0 note 2026-12-13 decision 5).

use curvyo_account_core::{Effective, InstanceSettings, Login, SettingKey, SettingValue};
use curvyo_sync_core::RoomId;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub(crate) use crate::admin_wire_accounts::{AccountRow, IdentityRow};
use crate::admin_wire_accounts::{
    effective_json, parse_effective, parse_key, parse_settings, parse_value, settings_json,
    value_json,
};
use crate::store::{room_from_hex, room_hex};

/// The most bytes of a request line; a longer one is `invalid`.
pub(crate) const REQUEST_MAX: usize = 64 * 1024;

/// Why a request failed: the word of `{"ok":false,"error":"<word>"}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErrorWord {
    /// No room has that id.
    UnknownRoom,
    /// The request is not one the server understands, or a value is out of range.
    Invalid,
    /// The server could not write what the request changes; nothing was changed.
    Store,
    /// The command is not one the server knows.
    UnknownCommand,
    /// Login cannot be turned on: no `[[oidc]]` provider is configured.
    NoProvider,
    /// Login cannot be turned on: `public_url` is missing or not `https`.
    NoHttps,
}

impl ErrorWord {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::UnknownRoom => "unknown-room",
            Self::Invalid => "invalid",
            Self::Store => "store",
            Self::UnknownCommand => "unknown-command",
            Self::NoProvider => "no-provider",
            Self::NoHttps => "no-https",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        [
            Self::UnknownRoom,
            Self::Invalid,
            Self::Store,
            Self::UnknownCommand,
            Self::NoProvider,
            Self::NoHttps,
        ]
        .into_iter()
        .find(|e| e.word() == word)
    }
}

/// One request: `rooms`, `delete-room`, `settings`, `settings-set`, `accounts` or `identities`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Request {
    /// List the rooms.
    Rooms,
    /// Delete one room.
    DeleteRoom(RoomId),
    /// Read the instance settings.
    Settings,
    /// Set one setting.
    SettingsSet {
        key: SettingKey,
        value: SettingValue,
    },
    /// List the accounts.
    Accounts,
    /// List the refused sign-ins of the last 24 hours.
    Identities,
}

impl Request {
    /// Whether the hub (the relay's owner) answers it; the accounts task answers the rest.
    pub(crate) fn for_hub(self) -> bool {
        matches!(self, Self::Rooms | Self::DeleteRoom(_))
    }
}

/// The request's object when it holds only `allowed` keys.
fn only<'a>(
    object: &'a Map<String, Value>,
    allowed: &[&str],
) -> Result<&'a Map<String, Value>, ErrorWord> {
    if object.keys().all(|k| allowed.contains(&k.as_str())) {
        Ok(object)
    } else {
        Err(ErrorWord::Invalid)
    }
}

impl Request {
    /// Reads one request line.
    ///
    /// # Errors
    /// `UnknownCommand` for a well-formed request with another command; `Invalid` for anything
    /// else that is not a request.
    pub(crate) fn parse(line: &str) -> Result<Self, ErrorWord> {
        let value: Value = serde_json::from_str(line).map_err(|_| ErrorWord::Invalid)?;
        let object = value.as_object().ok_or(ErrorWord::Invalid)?;
        let command = object
            .get("command")
            .and_then(Value::as_str)
            .ok_or(ErrorWord::Invalid)?;
        match command {
            "rooms" => only(object, &["command"]).map(|_| Self::Rooms),
            "settings" => only(object, &["command"]).map(|_| Self::Settings),
            "accounts" => only(object, &["command"]).map(|_| Self::Accounts),
            "identities" => only(object, &["command"]).map(|_| Self::Identities),
            "delete-room" => {
                let object = only(object, &["command", "room"])?;
                let room = object.get("room").and_then(Value::as_str);
                room.and_then(room_from_hex)
                    .map(Self::DeleteRoom)
                    .ok_or(ErrorWord::Invalid)
            }
            "settings-set" => {
                let object = only(object, &["command", "key", "value"])?;
                let key = parse_key(object.get("key").and_then(Value::as_str))?;
                let value = parse_value(key, object.get("value"))?;
                Ok(Self::SettingsSet { key, value })
            }
            _ => Err(ErrorWord::UnknownCommand),
        }
    }

    /// The request as the line the command sends.
    pub(crate) fn to_line(self) -> String {
        match self {
            Self::Rooms => json!({"command": "rooms"}),
            Self::Settings => json!({"command": "settings"}),
            Self::Accounts => json!({"command": "accounts"}),
            Self::Identities => json!({"command": "identities"}),
            Self::DeleteRoom(room) => json!({"command": "delete-room", "room": room_hex(room)}),
            Self::SettingsSet { key, value } => {
                json!({"command": "settings-set", "key": key.word(), "value": value_json(value)})
            }
        }
        .to_string()
    }
}

/// One line of `rooms`: what the operator sees of a room, and nothing a name or a content could
/// ride in on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RoomRow {
    /// The 32 lowercase hex digits of the id.
    pub(crate) room: String,
    /// The bytes the room stores (`RoomLog::stored_bytes`).
    pub(crate) bytes: u64,
    /// The live records.
    pub(crate) records: u64,
    /// The members of the room's keyring.
    pub(crate) devices: u64,
    /// The newest modification time of the room's files, Unix seconds; 0 when unknown.
    pub(crate) last_activity: u64,
}

/// What the server answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reply {
    Rooms(Vec<RoomRow>),
    /// A room was deleted; the bytes it stored.
    Deleted {
        bytes: u64,
    },
    /// The settings and the login in force; `unreachable` names the providers that could not be
    /// read when login was turned on (`None` for every other answer).
    Settings {
        settings: InstanceSettings,
        effective: Effective,
        unreachable: Option<Vec<String>>,
    },
    Accounts(Vec<AccountRow>),
    Identities {
        /// The login in force.
        login: Login,
        /// When the server started, Unix seconds.
        started: u64,
        rows: Vec<IdentityRow>,
    },
    Error(ErrorWord),
}

impl Reply {
    /// The reply as its one line, its keys in the order of the ADR.
    pub(crate) fn to_line(&self) -> String {
        match self {
            Self::Rooms(rooms) => format!(r#"{{"ok":true,"rooms":{}}}"#, list(rooms)),
            Self::Deleted { bytes } => format!(r#"{{"ok":true,"bytes":{bytes}}}"#),
            Self::Settings {
                settings,
                effective,
                unreachable,
            } => {
                let unreachable = unreachable.as_ref().map_or_else(String::new, |ids| {
                    format!(r#","unreachable":{}"#, list(ids))
                });
                format!(
                    r#"{{"ok":true,"settings":{},"effective_login":{}{unreachable}}}"#,
                    settings_json(settings),
                    effective_json(*effective)
                )
            }
            Self::Accounts(rows) => format!(r#"{{"ok":true,"accounts":{}}}"#, list(rows)),
            Self::Identities {
                login,
                started,
                rows,
            } => format!(
                r#"{{"ok":true,"login":"{}","started":{started},"identities":{}}}"#,
                login.word(),
                list(rows)
            ),
            Self::Error(word) => format!(r#"{{"ok":false,"error":"{}"}}"#, word.word()),
        }
    }

    /// Reads a reply line; `None` for text that is not one.
    pub(crate) fn parse(line: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(line).ok()?;
        let object = value.as_object()?;
        if !object.get("ok")?.as_bool()? {
            return ErrorWord::from_word(object.get("error")?.as_str()?).map(Self::Error);
        }
        let rows = |key: &str| object.get(key).cloned();
        if let Some(rooms) = rows("rooms") {
            return serde_json::from_value(rooms).ok().map(Self::Rooms);
        }
        if let Some(accounts) = rows("accounts") {
            return serde_json::from_value(accounts).ok().map(Self::Accounts);
        }
        if let Some(identities) = rows("identities") {
            let login = match object.get("login")?.as_str()? {
                "off" => Login::Off,
                "optional" => Login::Optional,
                _ => return None,
            };
            return Some(Self::Identities {
                login,
                started: object.get("started")?.as_u64()?,
                rows: serde_json::from_value(identities).ok()?,
            });
        }
        if let Some(bytes) = object.get("bytes") {
            return Some(Self::Deleted {
                bytes: bytes.as_u64()?,
            });
        }
        Some(Self::Settings {
            settings: parse_settings(object)?,
            effective: parse_effective(object)?,
            unreachable: match object.get("unreachable") {
                None => None,
                Some(ids) => Some(serde_json::from_value(ids.clone()).ok()?),
            },
        })
    }
}

/// A list as its JSON text (a list of rows or ids cannot fail to serialize).
fn list<T: Serialize>(items: &T) -> String {
    serde_json::to_string(items).unwrap_or_else(|_| "[]".to_owned())
}

#[cfg(test)]
#[path = "admin_wire_tests.rs"]
mod tests;
