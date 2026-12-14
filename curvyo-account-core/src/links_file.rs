//! The text of `accounts/links.json` (ADR k68q note 2026-12-14 (b2), ADR rz9m note): which room is
//! linked to which account, pretty JSON with two-space indent and a final newline, sorted by room.
//!
//! The relay (the hub) owns the file; this module is only its text.

use std::collections::BTreeSet;
use std::fmt;

use serde::Deserialize;

use crate::ids::{AccountId, hex, unhex};

/// The file's `format` number.
pub const LINKS_FORMAT: u32 = 1;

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
    /// The account's device group room (at most one per account).
    Group,
    /// Any other room of the account.
    Room,
}

impl LinkKind {
    /// The word of the file and the audit log.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Group => "group",
            Self::Room => "room",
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
    /// Group or plain room.
    pub kind: LinkKind,
}

/// Why a links file is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinksFileError {
    /// Not JSON of this file's shape, an unknown key, or a value this build does not read.
    #[error("the links file is damaged: {0}")]
    Damaged(String),
    /// A `format` this build does not read.
    #[error("the links file has format {0}, this build reads {LINKS_FORMAT}")]
    Format(u32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    room: String,
    account: String,
    kind: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    links: Vec<Record>,
}

/// The file's text, the links sorted by room, written by hand so that every byte is here.
#[must_use]
pub fn encode(links: &[Link]) -> String {
    let mut sorted = links.to_vec();
    sorted.sort_by_key(|l| l.room);
    let records: Vec<String> = sorted
        .iter()
        .map(|l| {
            format!(
                "    {{ \"room\": \"{}\", \"account\": \"{}\", \"kind\": \"{}\" }}",
                l.room,
                l.account,
                l.kind.word()
            )
        })
        .collect();
    let list = if records.is_empty() {
        "[]".to_owned()
    } else {
        format!("[\n{}\n  ]", records.join(",\n"))
    };
    format!("{{\n  \"format\": {LINKS_FORMAT},\n  \"links\": {list}\n}}\n")
}

/// The links in a file's text, sorted by room.
///
/// # Errors
/// See [`LinksFileError`]: an unknown or missing key, another `format` or `kind`, a room or an
/// account that is not hex, a room twice, or two `group` links of one account.
pub fn decode(text: &str) -> Result<Vec<Link>, LinksFileError> {
    let damaged = |what: &str| LinksFileError::Damaged(format!("a link's {what}"));
    let file: File =
        serde_json::from_str(text).map_err(|e| LinksFileError::Damaged(e.to_string()))?;
    if file.format != LINKS_FORMAT {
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
                _ => return Err(damaged("kind")),
            },
        };
        if !rooms.insert(link.room) {
            return Err(damaged("room (twice)"));
        }
        if link.kind == LinkKind::Group && !groups.insert(link.account) {
            return Err(damaged("account (two group rooms)"));
        }
        links.push(link);
    }
    links.sort_by_key(|l| l.room);
    Ok(links)
}
