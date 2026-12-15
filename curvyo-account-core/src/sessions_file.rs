//! The text of `accounts/sessions.json` (ADR k68q note 2026-12-14): pretty JSON, two-space
//! indent, a final newline, the sessions sorted by hash.

use serde::Deserialize;

use crate::ids::{AccountId, TokenHash};
use crate::session::{Session, SessionKind, Sessions};
use crate::time::UnixTime;

/// The file's `format` number.
pub const SESSIONS_FORMAT: u32 = 1;

/// Why a sessions file is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SessionsFileError {
    /// Not JSON of this file's shape, an unknown key, or a value this build does not read.
    #[error("the sessions file is damaged: {0}")]
    Damaged(String),
    /// A `format` this build does not read.
    #[error("the sessions file has format {0}, this build reads {SESSIONS_FORMAT}")]
    Format(u32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    hash: String,
    account: String,
    kind: String,
    created: u64,
    last_use: u64,
    admin_until: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    sessions: Vec<Record>,
}

/// The file's text for `sessions`, written by hand so that every byte is in this function.
#[must_use]
pub fn encode(sessions: &Sessions) -> String {
    let records: Vec<String> = sessions
        .iter()
        .map(|s| {
            let until = s
                .admin_until
                .map_or_else(|| "null".to_owned(), |t| t.0.to_string());
            format!(
                "    {{\n      \"hash\": \"{}\",\n      \"account\": \"{}\",\n      \"kind\": \"{}\",\n      \"created\": {},\n      \"last_use\": {},\n      \"admin_until\": {until}\n    }}",
                s.hash, s.account, s.kind.word(), s.created.0, s.last_use.0
            )
        })
        .collect();
    let list = if records.is_empty() {
        "[]".to_owned()
    } else {
        format!("[\n{}\n  ]", records.join(",\n"))
    };
    format!("{{\n  \"format\": {SESSIONS_FORMAT},\n  \"sessions\": {list}\n}}\n")
}

/// The sessions in a file's text; ended ones are still in (the caller drops them).
///
/// # Errors
/// See [`SessionsFileError`]: an unknown or missing key, another `format`, a `kind` other than `browser` or `app`, admin rights on an app session, a hash or an
/// account that is not hex, twice the same hash.
pub fn decode(text: &str) -> Result<Sessions, SessionsFileError> {
    let damaged = |what: &str| SessionsFileError::Damaged(format!("a session's {what}"));
    let file: File =
        serde_json::from_str(text).map_err(|e| SessionsFileError::Damaged(e.to_string()))?;
    if file.format != SESSIONS_FORMAT {
        return Err(SessionsFileError::Format(file.format));
    }
    let mut sessions = Sessions::default();
    for record in file.sessions {
        let kind = SessionKind::parse(&record.kind).ok_or_else(|| damaged("kind"))?;
        if kind == SessionKind::App && record.admin_until.is_some() {
            return Err(damaged("admin_until (an app session has none)"));
        }
        let session = Session {
            hash: TokenHash::parse(&record.hash).ok_or_else(|| damaged("hash"))?,
            account: AccountId::parse(&record.account).ok_or_else(|| damaged("account"))?,
            kind,
            created: UnixTime(record.created),
            last_use: UnixTime(record.last_use),
            admin_until: record.admin_until.map(UnixTime),
        };
        if !sessions.restore(session) {
            return Err(damaged("hash (twice)"));
        }
    }
    Ok(sessions)
}
