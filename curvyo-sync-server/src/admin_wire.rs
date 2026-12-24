//! The admin socket's messages: one JSON line each way (ADR 1zr0 note 2026-12-13 decision 5).

use curvyo_account_core::{
    AccountId, Bytes, Effective, InstanceSettings, Login, Reference, SettingKey, SettingValue,
};
use curvyo_sync_core::RoomId;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub(crate) use crate::admin_wire_accounts::{
    AccountRow, IdentityRow, LinkedBackup, LinkedRoom, RoomCounts,
};
use crate::admin_wire_accounts::{
    effective_json, login_from_word, parse_effective, parse_key, parse_settings, parse_value,
    settings_json, value_json,
};
pub(crate) use crate::admin_wire_pages::{AccountCursor, RoomCursor};
use crate::store::{room_from_hex, room_hex};

/// The most bytes of a request line; a longer one is `invalid`. A reply line is bounded by
/// `admin_wire_pages::REPLY_MAX`.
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
    /// No account has that id.
    UnknownAccount,
    /// A grace end was set while login is not required.
    NotRequired,
    /// A grace end before today.
    DayInThePast,
    /// No refused sign-in of the last 24 hours has that reference.
    UnknownRef,
    /// The refusal came from the provider's e-mail domain or group filter, which Allow keeps.
    Filtered,
    /// The refusal was for a disabled account: the way back is enabling it.
    DisabledAccount,
    /// The cloud holds as many accounts as it may.
    Full,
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
            Self::UnknownAccount => "unknown-account",
            Self::NotRequired => "not-required",
            Self::DayInThePast => "day-in-the-past",
            Self::UnknownRef => "unknown-ref",
            Self::Filtered => "filtered",
            Self::DisabledAccount => "disabled",
            Self::Full => "full",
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
            Self::UnknownAccount,
            Self::NotRequired,
            Self::DayInThePast,
            Self::UnknownRef,
            Self::Filtered,
            Self::DisabledAccount,
            Self::Full,
        ]
        .into_iter()
        .find(|e| e.word() == word)
    }
}

/// One request: `rooms`, `delete-room`, `settings`, `settings-set`, `accounts`, `identities`,
/// `account-disable`, `account-enable`, `account-quota`, `account-rooms`, `account-delete` or
/// `allow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Request {
    /// List the rooms: the first page (`admin_wire_pages.rs`).
    Rooms,
    /// The page of rooms after a cursor.
    RoomsAfter(RoomCursor),
    /// Delete one room.
    DeleteRoom(RoomId),
    /// Read the instance settings.
    Settings,
    /// Set one setting.
    SettingsSet {
        key: SettingKey,
        value: SettingValue,
    },
    /// List the accounts: the first page.
    Accounts,
    /// The page of accounts after a cursor.
    AccountsAfter(AccountCursor),
    /// List the refused sign-ins of the last 24 hours.
    Identities,
    /// Disable an account.
    AccountDisable(AccountId),
    /// Enable an account again.
    AccountEnable(AccountId),
    /// Set or clear an account's quota.
    AccountQuota {
        account: AccountId,
        quota: Option<Bytes>,
    },
    /// List the rooms an account's deletion would delete; nothing is changed.
    AccountRooms(AccountId),
    /// Delete an account and its rooms.
    AccountDelete(AccountId),
    /// Allow the refused sign-in with this reference.
    Allow(Reference),
}

impl Request {
    /// Whether the hub (the relay's owner) answers it; the accounts task answers the rest.
    pub(crate) fn for_hub(self) -> bool {
        matches!(
            self,
            Self::Rooms | Self::RoomsAfter(_) | Self::DeleteRoom(_)
        )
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
            "rooms" => crate::admin_wire_pages::parse_rooms(object),
            "settings" => only(object, &["command"]).map(|_| Self::Settings),
            "accounts" => crate::admin_wire_pages::parse_accounts(object),
            "identities" => only(object, &["command"]).map(|_| Self::Identities),
            "delete-room" => {
                let object = only(object, &["command", "room"])?;
                let room = object.get("room").and_then(Value::as_str);
                room.and_then(room_from_hex)
                    .map(Self::DeleteRoom)
                    .ok_or(ErrorWord::Invalid)
            }
            "account-disable" | "account-enable" => {
                let object = only(object, &["command", "account"])?;
                let account = account_of(object.get("account"))?;
                Ok(if command == "account-disable" {
                    Self::AccountDisable(account)
                } else {
                    Self::AccountEnable(account)
                })
            }
            "account-quota" => {
                let object = only(object, &["command", "account", "quota"])?;
                let account = account_of(object.get("account"))?;
                let quota = match object.get("quota").ok_or(ErrorWord::Invalid)? {
                    Value::Null => None,
                    number => Some(Bytes(number.as_u64().ok_or(ErrorWord::Invalid)?)),
                };
                Ok(Self::AccountQuota { account, quota })
            }
            "settings-set" => {
                let object = only(object, &["command", "key", "value"])?;
                let key = parse_key(object.get("key").and_then(Value::as_str))?;
                let value = parse_value(key, object.get("value"))?;
                Ok(Self::SettingsSet { key, value })
            }
            other => crate::admin_wire_account_acts::parse(other, object)
                .unwrap_or(Err(ErrorWord::UnknownCommand)),
        }
    }

    /// The request as the line the command sends.
    pub(crate) fn to_line(self) -> String {
        if let Some(line) = crate::admin_wire_account_acts::line(&self)
            .or_else(|| crate::admin_wire_pages::line(&self))
        {
            return line.to_string();
        }
        match self {
            Self::Rooms => json!({"command": "rooms"}),
            Self::Settings => json!({"command": "settings"}),
            Self::Accounts => json!({"command": "accounts"}),
            Self::Identities => json!({"command": "identities"}),
            Self::DeleteRoom(room) => json!({"command": "delete-room", "room": room_hex(room)}),
            Self::SettingsSet { key, value } => {
                json!({"command": "settings-set", "key": key.word(), "value": value_json(value)})
            }
            Self::AccountDisable(account) => {
                json!({"command": "account-disable", "account": account.to_string()})
            }
            Self::AccountEnable(account) => {
                json!({"command": "account-enable", "account": account.to_string()})
            }
            Self::AccountQuota { account, quota } => json!({
                "command": "account-quota",
                "account": account.to_string(),
                "quota": quota.map(|q| q.0)
            }),
            Self::RoomsAfter(_)
            | Self::AccountsAfter(_)
            | Self::AccountRooms(_)
            | Self::AccountDelete(_)
            | Self::Allow(_) => Value::Null,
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
    /// The account the room is linked to, 32 hex digits; none for an unlinked room.
    #[serde(default)]
    pub(crate) account: Option<String>,
    /// Whether the room is that account's device group.
    #[serde(default)]
    pub(crate) group: bool,
    /// A connector's room: whether its connector is online and since when; none for any other
    /// room (criterion 87).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) connector: Option<ConnectorSeen>,
}

/// What the operator sees of a connector's room (`specs/yccg-cloud` adrs.md §d.2.13): nothing
/// but whether its connector is online and since when.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ConnectorSeen {
    /// Online since this Unix second (the connection's `Serving`, right after its admission).
    OnlineSince(u64),
    /// No connection of the connector is admitted.
    Offline,
}

impl ConnectorSeen {
    /// The relay's presence of a room as the admin texts carry it.
    pub(crate) fn of(presence: Option<curvyo_sync_core::ConnectorPresence>) -> Option<Self> {
        presence.map(|p| match p {
            curvyo_sync_core::ConnectorPresence::Online { since } => {
                Self::OnlineSince(since.unix_seconds())
            }
            curvyo_sync_core::ConnectorPresence::Offline => Self::Offline,
        })
    }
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
        /// The room counts, for `settings` and for `settings-set login`.
        rooms: Option<RoomCounts>,
    },
    /// An account was disabled (or was already); the rooms it now refuses.
    Disabled {
        changed: bool,
        account: String,
        name: String,
        rooms: Vec<LinkedRoom>,
    },
    /// An account was enabled (or was not disabled).
    Enabled {
        changed: bool,
        account: String,
        name: String,
    },
    /// An account's quota is now this.
    Quota {
        account: String,
        name: String,
        quota: Option<u64>,
    },
    /// The rooms an account's deletion would delete.
    AccountRooms {
        account: String,
        name: String,
        rooms: Vec<LinkedRoom>,
        /// The backup records linked to it (ids and sizes), which its deletion deletes too.
        backups: Vec<LinkedBackup>,
    },
    /// An account was deleted: its rooms and bytes and the backup records; `failed` rooms or
    /// backups could not be deleted, and the account then stays.
    AccountDeleted {
        account: String,
        name: String,
        rooms: u64,
        bytes: u64,
        backups: u64,
        failed: u64,
    },
    /// A refused sign-in was allowed: the account that was created.
    Allowed {
        account: String,
        name: String,
        provider: String,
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
        if let Some(line) = crate::admin_wire_account_acts::reply_line(self) {
            return line;
        }
        match self {
            Self::Rooms(rooms) => format!(r#"{{"ok":true,"rooms":{}}}"#, list(rooms)),
            Self::Deleted { bytes } => format!(r#"{{"ok":true,"bytes":{bytes}}}"#),
            Self::Settings {
                settings,
                effective,
                unreachable,
                rooms,
            } => {
                let unreachable = unreachable.as_ref().map_or_else(String::new, |ids| {
                    format!(r#","unreachable":{}"#, list(ids))
                });
                let rooms = rooms
                    .as_ref()
                    .map_or_else(String::new, |rooms| format!(r#","rooms":{}"#, list(rooms)));
                format!(
                    r#"{{"ok":true,"settings":{},"effective_login":{}{unreachable}{rooms}}}"#,
                    settings_json(settings),
                    effective_json(*effective)
                )
            }
            Self::Disabled {
                changed,
                account,
                name,
                rooms,
            } => json!({"ok": true, "result": "disabled", "changed": changed, "account": account,
                "name": name, "rooms": rooms})
            .to_string(),
            Self::Enabled {
                changed,
                account,
                name,
            } => json!({"ok": true, "result": "enabled", "changed": changed, "account": account,
                "name": name})
            .to_string(),
            Self::Quota {
                account,
                name,
                quota,
            } => json!({"ok": true, "result": "quota", "account": account, "name": name,
                "quota": quota})
            .to_string(),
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
            // Written by `admin_wire_account_acts`, which `to_line` asks first.
            Self::AccountRooms { .. } | Self::AccountDeleted { .. } | Self::Allowed { .. } => {
                String::new()
            }
        }
    }

    /// Reads a reply line; `None` for text that is not one.
    pub(crate) fn parse(line: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(line).ok()?;
        let object = value.as_object()?;
        if !object.get("ok")?.as_bool()? {
            return ErrorWord::from_word(object.get("error")?.as_str()?).map(Self::Error);
        }
        if let Some(result) = object.get("result").and_then(Value::as_str) {
            return parse_result(result, object);
        }
        // A settings reply has a `rooms` of its own (the counts), so it is told apart first.
        if object.contains_key("settings") {
            return parse_settings_reply(object);
        }
        let rows = |key: &str| object.get(key).cloned();
        if let Some(rooms) = rows("rooms") {
            return serde_json::from_value(rooms).ok().map(Self::Rooms);
        }
        if let Some(accounts) = rows("accounts") {
            return serde_json::from_value(accounts).ok().map(Self::Accounts);
        }
        if let Some(identities) = rows("identities") {
            let login = login_from_word(object.get("login")?.as_str()?)?;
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
        None
    }
}

/// A settings reply's fields.
fn parse_settings_reply(object: &Map<String, Value>) -> Option<Reply> {
    Some(Reply::Settings {
        settings: parse_settings(object)?,
        effective: parse_effective(object)?,
        unreachable: match object.get("unreachable") {
            None => None,
            Some(ids) => Some(serde_json::from_value(ids.clone()).ok()?),
        },
        rooms: match object.get("rooms") {
            None => None,
            Some(rooms) => Some(serde_json::from_value(rooms.clone()).ok()?),
        },
    })
}

/// The account of a request's `account` value: 32 lower-case hex digits.
fn account_of(value: Option<&Value>) -> Result<AccountId, ErrorWord> {
    value
        .and_then(Value::as_str)
        .and_then(AccountId::parse)
        .ok_or(ErrorWord::Invalid)
}

/// The replies that name their kind in `result`.
fn parse_result(result: &str, object: &Map<String, Value>) -> Option<Reply> {
    let text = |key: &str| Some(object.get(key)?.as_str()?.to_owned());
    let (account, name) = (text("account")?, text("name")?);
    match result {
        "account-rooms" | "account-deleted" | "allowed" => {
            crate::admin_wire_account_acts::parse_result(result, object)
        }
        "disabled" => Some(Reply::Disabled {
            changed: object.get("changed")?.as_bool()?,
            account,
            name,
            rooms: serde_json::from_value(object.get("rooms")?.clone()).ok()?,
        }),
        "enabled" => Some(Reply::Enabled {
            changed: object.get("changed")?.as_bool()?,
            account,
            name,
        }),
        "quota" => Some(Reply::Quota {
            account,
            name,
            quota: match object.get("quota")? {
                Value::Null => None,
                other => Some(other.as_u64()?),
            },
        }),
        _ => None,
    }
}

/// A list as its JSON text (a list of rows or ids cannot fail to serialize).
fn list<T: Serialize>(items: &T) -> String {
    serde_json::to_string(items).unwrap_or_else(|_| "[]".to_owned())
}

#[cfg(test)]
#[path = "admin_wire_tests.rs"]
mod tests;
