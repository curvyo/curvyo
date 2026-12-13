//! The admin socket's messages: one JSON line each way (ADR 1zr0 note 2026-12-13 decision 5).

use curvyo_account_core::{Bytes, InstanceSettings, SettingKey};
use curvyo_sync_core::RoomId;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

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
    /// The command is not one of the four.
    UnknownCommand,
}

impl ErrorWord {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::UnknownRoom => "unknown-room",
            Self::Invalid => "invalid",
            Self::Store => "store",
            Self::UnknownCommand => "unknown-command",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        [
            Self::UnknownRoom,
            Self::Invalid,
            Self::Store,
            Self::UnknownCommand,
        ]
        .into_iter()
        .find(|e| e.word() == word)
    }
}

/// One request: `rooms`, `delete-room`, `settings` or `settings-set`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Request {
    /// List the rooms.
    Rooms,
    /// Delete one room.
    DeleteRoom(RoomId),
    /// Read the instance settings.
    Settings,
    /// Set (or, with `None`, unset) one setting.
    SettingsSet {
        key: SettingKey,
        value: Option<Bytes>,
    },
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
            "delete-room" => {
                let object = only(object, &["command", "room"])?;
                let room = object.get("room").and_then(Value::as_str);
                room.and_then(room_from_hex)
                    .map(Self::DeleteRoom)
                    .ok_or(ErrorWord::Invalid)
            }
            "settings-set" => {
                let object = only(object, &["command", "key", "value"])?;
                let key = match object.get("key").and_then(Value::as_str) {
                    Some("room_quota") => SettingKey::RoomQuota,
                    Some("total_quota") => SettingKey::TotalQuota,
                    _ => return Err(ErrorWord::Invalid),
                };
                let value = match object.get("value") {
                    Some(Value::Null) => None,
                    Some(number) => Some(Bytes(number.as_u64().ok_or(ErrorWord::Invalid)?)),
                    None => return Err(ErrorWord::Invalid),
                };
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
            Self::DeleteRoom(room) => json!({"command": "delete-room", "room": room_hex(room)}),
            Self::SettingsSet { key, value } => {
                let key = match key {
                    SettingKey::RoomQuota => "room_quota",
                    SettingKey::TotalQuota => "total_quota",
                };
                json!({"command": "settings-set", "key": key, "value": value.map(|b| b.0)})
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
    Settings(InstanceSettings),
    Error(ErrorWord),
}

/// `{"room_quota":n,"total_quota":n|null}`, in this order.
fn settings_json(settings: &InstanceSettings) -> String {
    let total = settings
        .total_quota
        .map_or_else(|| "null".to_owned(), |b| b.0.to_string());
    format!(
        r#"{{"room_quota":{},"total_quota":{total}}}"#,
        settings.room_quota.0
    )
}

impl Reply {
    /// The reply as its one line, its keys in the order of the ADR.
    pub(crate) fn to_line(&self) -> String {
        match self {
            Self::Rooms(rooms) => format!(
                r#"{{"ok":true,"rooms":{}}}"#,
                serde_json::to_string(rooms).unwrap_or_else(|_| "[]".to_owned())
            ),
            Self::Deleted { bytes } => format!(r#"{{"ok":true,"bytes":{bytes}}}"#),
            Self::Settings(settings) => {
                format!(r#"{{"ok":true,"settings":{}}}"#, settings_json(settings))
            }
            Self::Error(word) => format!(r#"{{"ok":false,"error":"{}"}}"#, word.word()),
        }
    }

    /// Reads a reply line; `None` for text that is not one.
    pub(crate) fn parse(line: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(line).ok()?;
        let object = value.as_object()?;
        if object.get("ok")?.as_bool()? {
            if let Some(rooms) = object.get("rooms") {
                return serde_json::from_value(rooms.clone()).ok().map(Self::Rooms);
            }
            if let Some(bytes) = object.get("bytes") {
                return Some(Self::Deleted {
                    bytes: bytes.as_u64()?,
                });
            }
            let settings = object.get("settings")?.as_object()?;
            let total = settings.get("total_quota")?;
            return Some(Self::Settings(InstanceSettings {
                room_quota: Bytes(settings.get("room_quota")?.as_u64()?),
                total_quota: match total {
                    Value::Null => None,
                    other => Some(Bytes(other.as_u64()?)),
                },
            }));
        }
        ErrorWord::from_word(object.get("error")?.as_str()?).map(Self::Error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: RoomId = RoomId([0xab; 16]);
    const HEX: &str = "abababababababababababababababab";

    /// The wire of ADR 1zr0's note, line by line.
    #[test]
    fn requests_parse_as_the_adr_spells_them() {
        assert_eq!(Request::parse(r#"{"command":"rooms"}"#), Ok(Request::Rooms));
        assert_eq!(
            Request::parse(r#"{"command":"settings"}"#),
            Ok(Request::Settings)
        );
        assert_eq!(
            Request::parse(&format!(r#"{{"command":"delete-room","room":"{HEX}"}}"#)),
            Ok(Request::DeleteRoom(ROOM))
        );
        assert_eq!(
            Request::parse(r#"{"command":"settings-set","key":"room_quota","value":5000000000}"#),
            Ok(Request::SettingsSet {
                key: SettingKey::RoomQuota,
                value: Some(Bytes(5_000_000_000))
            })
        );
        assert_eq!(
            Request::parse(r#"{"command":"settings-set","key":"total_quota","value":null}"#),
            Ok(Request::SettingsSet {
                key: SettingKey::TotalQuota,
                value: None
            })
        );
    }

    #[test]
    fn anything_else_is_invalid_or_an_unknown_command() {
        for bad in [
            "",
            "not json",
            "[]",
            "{}",
            r#"{"command":5}"#,
            r#"{"command":"rooms","x":1}"#,
            r#"{"command":"delete-room"}"#,
            r#"{"command":"delete-room","room":"AB"}"#,
            r#"{"command":"delete-room","room":"ABABABABABABABABABABABABABABABAB"}"#,
            r#"{"command":"settings-set","key":"room_quota"}"#,
            r#"{"command":"settings-set","key":"login","value":1}"#,
            r#"{"command":"settings-set","key":"room_quota","value":-1}"#,
            r#"{"command":"settings-set","key":"room_quota","value":"5GB"}"#,
        ] {
            assert_eq!(Request::parse(bad), Err(ErrorWord::Invalid), "{bad}");
        }
        assert_eq!(
            Request::parse(r#"{"command":"identities"}"#),
            Err(ErrorWord::UnknownCommand)
        );
    }

    #[test]
    fn requests_survive_their_own_line() {
        for request in [
            Request::Rooms,
            Request::Settings,
            Request::DeleteRoom(ROOM),
            Request::SettingsSet {
                key: SettingKey::TotalQuota,
                value: Some(Bytes(9)),
            },
            Request::SettingsSet {
                key: SettingKey::TotalQuota,
                value: None,
            },
        ] {
            assert_eq!(Request::parse(&request.to_line()), Ok(request));
        }
    }

    /// The exact reply lines, with their field names and order.
    #[test]
    fn replies_are_the_adrs_lines() {
        let row = RoomRow {
            room: HEX.to_owned(),
            bytes: 7,
            records: 3,
            devices: 2,
            last_activity: 1_800_000_000,
        };
        let rooms = Reply::Rooms(vec![row]);
        assert_eq!(
            rooms.to_line(),
            format!(
                r#"{{"ok":true,"rooms":[{{"room":"{HEX}","bytes":7,"records":3,"devices":2,"last_activity":1800000000}}]}}"#
            )
        );
        assert_eq!(
            Reply::Deleted { bytes: 9 }.to_line(),
            r#"{"ok":true,"bytes":9}"#
        );
        assert_eq!(
            Reply::Settings(InstanceSettings::default()).to_line(),
            r#"{"ok":true,"settings":{"room_quota":2000000000,"total_quota":null}}"#
        );
        assert_eq!(
            Reply::Error(ErrorWord::UnknownRoom).to_line(),
            r#"{"ok":false,"error":"unknown-room"}"#
        );
        for reply in [
            rooms,
            Reply::Deleted { bytes: 9 },
            Reply::Settings(InstanceSettings {
                room_quota: Bytes(4_000_000),
                total_quota: Some(Bytes(8_000_000)),
            }),
            Reply::Error(ErrorWord::Store),
        ] {
            assert_eq!(Reply::parse(&reply.to_line()), Some(reply));
        }
        assert_eq!(Reply::parse("{"), None);
    }
}
