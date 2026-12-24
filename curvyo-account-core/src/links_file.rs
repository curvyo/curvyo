//! The text of `accounts/links.json` (ADR k68q note 2026-12-14 (b2), ADR rz9m note): which room is
//! linked to which account, pretty JSON with two-space indent and a final newline, sorted by room.
//!
//! The file also lists backup records under an account (`backups`, ADR k68q note 2026-12-15):
//! a record id and an account, nothing of the record. A file without the key reads as none, and
//! none is written without the key, so a file of rooms alone keeps its bytes.
//!
//! A link of the account's old cloud space (criterion 32d, architect b4b pass 1.1) carries
//! `"old": true` after its other keys; the key is written only when true, so a file without old
//! links keeps its bytes, and `"old": false` and `"old": null` are damaged files.
//!
//! Format 2 (yccg-cloud adrs.md §d.2.1) adds the kind word `"machine"`: a connector's machine room
//! whose proven members act for the account. A file is written as 2 only when it holds a machine
//! link, so a file without one keeps format 1 and its bytes; format 1 never holds `machine`.
//!
//! The relay (the hub) owns the file; this module is only its text.

use std::collections::BTreeSet;
use std::fmt;

use serde::Deserialize;

use crate::ids::{AccountId, hex, unhex};

/// The newest `format` number this build reads and writes: 2, the format of a file that holds a
/// machine link.
pub const LINKS_FORMAT: u32 = 2;
/// The `format` number of a file without a machine link, written so that it keeps its bytes.
pub const LINKS_FORMAT_ROOMS: u32 = 1;

/// A backup record as the account files name it: its 16-byte id, 32 lower-case hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BackupRef(pub [u8; 16]);

impl BackupRef {
    /// The record id of 32 lower-case hex digits; `None` for anything else.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        unhex(text).map(Self)
    }
}

impl fmt::Display for BackupRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hex(&self.0))
    }
}

/// A room as the account files name it: 16 bytes, 32 lower-case hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoomRef(pub [u8; 16]);

impl RoomRef {
    /// The room of 32 lower-case hex digits; `None` for anything else.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        unhex(text).map(Self)
    }
}

impl fmt::Display for RoomRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hex(&self.0))
    }
}

/// What a link makes of the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    /// A device group room of the account: at most one current per account, any number old.
    Group,
    /// Any other room of the account.
    Room,
    /// A connector's machine room of the account (format 2 only): its proven members are admitted
    /// acting for the account.
    Machine,
}

impl LinkKind {
    /// The word of the file and the audit log.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Group => "group",
            Self::Room => "room",
            Self::Machine => "machine",
        }
    }
}

/// One link: `room` counts against `account`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    /// The room.
    pub room: RoomRef,
    /// The account.
    pub account: AccountId,
    /// Group, plain room or machine room.
    pub kind: LinkKind,
    /// Whether the link belongs to the account's old cloud space (set aside by Start over).
    pub old: bool,
}

/// One backup record listed under `account`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupLink {
    /// The record.
    pub backup: BackupRef,
    /// The account.
    pub account: AccountId,
    /// Whether the link belongs to the account's old cloud space.
    pub old: bool,
}

/// Everything the file holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinksFile {
    /// The room links, sorted by room.
    pub rooms: Vec<Link>,
    /// The backup links, sorted by record.
    pub backups: Vec<BackupLink>,
}

/// Why a links file is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinksFileError {
    /// Not JSON of this file's shape, an unknown key, or a value this build does not read.
    #[error("the links file is damaged: {0}")]
    Damaged(String),
    /// A `format` this build does not read.
    #[error("the links file has format {0}, this build reads 1 and {LINKS_FORMAT}")]
    Format(u32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    room: String,
    account: String,
    kind: String,
    #[serde(default, deserialize_with = "present_flag")]
    old: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BackupRecord {
    backup: String,
    account: String,
    #[serde(default, deserialize_with = "present_flag")]
    old: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    links: Vec<Record>,
    #[serde(default)]
    backups: Vec<BackupRecord>,
}

/// The file's text for room links alone.
#[must_use]
pub fn encode(links: &[Link]) -> String {
    encode_file(&LinksFile {
        rooms: links.to_vec(),
        backups: Vec::new(),
    })
}

/// The file's text, the links sorted by room and by record, written by hand so that every byte
/// is here; the `backups` key only when there is a backup link; format 2 only when a link is a
/// machine link.
#[must_use]
pub fn encode_file(file: &LinksFile) -> String {
    let mut sorted = file.rooms.clone();
    sorted.sort_by_key(|l| l.room);
    let records: Vec<String> = sorted
        .iter()
        .map(|l| {
            format!(
                "    {{ \"room\": \"{}\", \"account\": \"{}\", \"kind\": \"{}\"{} }}",
                l.room,
                l.account,
                l.kind.word(),
                old_key(l.old)
            )
        })
        .collect();
    let list = if records.is_empty() {
        "[]".to_owned()
    } else {
        format!("[\n{}\n  ]", records.join(",\n"))
    };
    let mut backups = file.backups.clone();
    backups.sort_by_key(|l| l.backup);
    let tail = if backups.is_empty() {
        String::new()
    } else {
        let lines: Vec<String> = backups
            .iter()
            .map(|l| {
                format!(
                    "    {{ \"backup\": \"{}\", \"account\": \"{}\"{} }}",
                    l.backup,
                    l.account,
                    old_key(l.old)
                )
            })
            .collect();
        format!(",\n  \"backups\": [\n{}\n  ]", lines.join(",\n"))
    };
    let format = if file.rooms.iter().any(|l| l.kind == LinkKind::Machine) {
        LINKS_FORMAT
    } else {
        LINKS_FORMAT_ROOMS
    };
    format!("{{\n  \"format\": {format},\n  \"links\": {list}{tail}\n}}\n")
}

/// The `old` key of a link of the old cloud space; nothing for a current one.
fn old_key(old: bool) -> &'static str {
    if old { ", \"old\": true" } else { "" }
}

/// A key that is there must be a bool: `null` is damaged like `false` (an absent key is `None`).
fn present_flag<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<bool>, D::Error> {
    bool::deserialize(deserializer).map(Some)
}

/// The flag of a record's `old` key: absent is current, `true` old, `false` damaged.
fn old_flag(old: Option<bool>) -> Result<bool, LinksFileError> {
    match old {
        None => Ok(false),
        Some(true) => Ok(true),
        Some(false) => Err(LinksFileError::Damaged("a link's old (false)".to_owned())),
    }
}

/// The links in a file's text, sorted by room.
///
/// # Errors
/// See [`LinksFileError`]: an unknown or missing key, another `format` or `kind` (`machine` in a
/// format 1 file), a room or an
/// account that is not hex, a room twice, `"old": false`, or two current `group` links of one
/// account.
pub fn decode(text: &str) -> Result<Vec<Link>, LinksFileError> {
    decode_file(text).map(|file| file.rooms)
}

/// The room and backup links in a file's text, each sorted.
///
/// # Errors
/// As [`decode`], and a backup record that is not hex or is listed twice.
pub fn decode_file(text: &str) -> Result<LinksFile, LinksFileError> {
    let damaged = |what: &str| LinksFileError::Damaged(format!("a link's {what}"));
    let file: File =
        serde_json::from_str(text).map_err(|e| LinksFileError::Damaged(e.to_string()))?;
    if !(LINKS_FORMAT_ROOMS..=LINKS_FORMAT).contains(&file.format) {
        return Err(LinksFileError::Format(file.format));
    }
    let mut links = Vec::new();
    let mut rooms = BTreeSet::new();
    let mut groups = BTreeSet::new();
    for record in file.links {
        let link = Link {
            room: RoomRef::parse(&record.room).ok_or_else(|| damaged("room"))?,
            account: AccountId::parse(&record.account).ok_or_else(|| damaged("account"))?,
            kind: match record.kind.as_str() {
                "group" => LinkKind::Group,
                "room" => LinkKind::Room,
                "machine" if file.format >= LINKS_FORMAT => LinkKind::Machine,
                _ => return Err(damaged("kind")),
            },
            old: old_flag(record.old)?,
        };
        if !rooms.insert(link.room) {
            return Err(damaged("room (twice)"));
        }
        if link.kind == LinkKind::Group && !link.old && !groups.insert(link.account) {
            return Err(damaged("account (two group rooms)"));
        }
        links.push(link);
    }
    links.sort_by_key(|l| l.room);
    let mut backups = Vec::new();
    let mut seen = BTreeSet::new();
    for record in file.backups {
        let link = BackupLink {
            backup: BackupRef::parse(&record.backup).ok_or_else(|| damaged("backup"))?,
            account: AccountId::parse(&record.account).ok_or_else(|| damaged("account"))?,
            old: old_flag(record.old)?,
        };
        if !seen.insert(link.backup) {
            return Err(damaged("backup (twice)"));
        }
        backups.push(link);
    }
    backups.sort_by_key(|l| l.backup);
    Ok(LinksFile {
        rooms: links,
        backups,
    })
}
