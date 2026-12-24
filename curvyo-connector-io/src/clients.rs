//! `clients.json`: the paired clients, each by name, role and the SHA-256 of its token, never the
//! token, with the token's issue date and a successor waiting for its first use (format 3,
//! `specs/yccg-cloud` criterion 80). Format 1 (slice 2) reads with every client as a member,
//! format 1 and 2 without issue dates; [`Clients::upgrade`] writes them as format 3.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use curvyo_connector_core::Role;

use crate::identity::{make_dir, write_private};
use crate::token::Token;

mod tokens;
pub use tokens::{Login, token_age};

/// The file name in the state directory.
pub const CLIENTS_FILE: &str = "clients.json";
const FORMAT: u32 = 3;
/// A token expires this many days after its issue (criterion 80).
pub const TOKEN_LIFETIME_DAYS: i64 = 90;
/// A token this many days old is renewed at its next `Auth` (criterion 80).
pub const TOKEN_RENEW_AFTER_DAYS: i64 = 45;

/// A client's role as the file spells it (lower case, ADR 0071).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileRole {
    /// An owner.
    Owner,
    /// A member.
    Member,
}

impl From<FileRole> for Role {
    fn from(role: FileRole) -> Self {
        match role {
            FileRole::Owner => Role::Owner,
            FileRole::Member => Role::Member,
        }
    }
}

impl From<Role> for FileRole {
    fn from(role: Role) -> Self {
        match role {
            Role::Owner => FileRole::Owner,
            Role::Member => FileRole::Member,
        }
    }
}

/// One paired client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientRecord {
    /// The name it is recorded under.
    pub name: String,
    /// Its role.
    pub role: FileRole,
    /// SHA-256 of its token, 64 lower-case hex characters.
    pub token_sha256: String,
    /// When it paired, RFC 3339 UTC.
    pub paired_at: String,
    /// When the current token was made, RFC 3339 UTC; `None` only in a format 1 or 2 file before
    /// [`Clients::upgrade`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issued: Option<String>,
    /// SHA-256 of the successor token sent by `TokenRenewed`, until it is used once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_sha256: Option<String>,
    /// When the successor was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_issued: Option<String>,
    /// The device-group member id this client gave at `Auth` (slice d2c); absent on the LAN.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<String>,
    /// The id of the `[[inputs]]` entry this client is the input hook of (ADR 2sak): the
    /// connector reads the client's kind from here, never from what it greets with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
}

#[derive(Serialize)]
struct File {
    format: u32,
    clients: Vec<ClientRecord>,
}

/// A record as read: format 1 has no role.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadRecord {
    name: String,
    #[serde(default)]
    role: Option<FileRole>,
    token_sha256: String,
    paired_at: String,
    #[serde(default)]
    issued: Option<String>,
    #[serde(default)]
    next_sha256: Option<String>,
    #[serde(default)]
    next_issued: Option<String>,
    #[serde(default)]
    member: Option<String>,
    #[serde(default)]
    hook: Option<String>,
}

#[derive(Deserialize)]
struct ReadFile {
    format: u32,
    clients: Vec<ReadRecord>,
}

/// Why the list could not be read or written; every message names the file.
#[derive(Debug, thiserror::Error)]
pub enum ClientsError {
    /// Reading or writing failed.
    #[error("{}: {source}", .path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The file is not a list this build wrote.
    #[error("{}: damaged ({reason})", .path.display())]
    Damaged {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        reason: String,
    },
}

/// The list of paired apps in one state directory. It re-reads the file on every call, so a
/// `--revoke` from another process counts at once.
#[derive(Debug, Clone)]
pub struct Clients {
    path: PathBuf,
}

impl Clients {
    /// The list in `dir`; the file is made at the first pairing.
    #[must_use]
    pub fn new(dir: &Path) -> Self {
        Self {
            path: dir.join(CLIENTS_FILE),
        }
    }

    /// Every paired app, oldest first; none when there is no file yet.
    ///
    /// # Errors
    /// [`ClientsError`] for an unreadable or damaged file.
    pub fn list(&self) -> Result<Vec<ClientRecord>, ClientsError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => {
                return Err(ClientsError::Io {
                    path: self.path.clone(),
                    source,
                });
            }
        };
        let damaged = |reason: String| ClientsError::Damaged {
            path: self.path.clone(),
            reason,
        };
        let file: ReadFile = serde_json::from_slice(&bytes).map_err(|e| damaged(e.to_string()))?;
        if file.format > FORMAT {
            return Err(damaged(format!(
                "format {}, written by a newer connector",
                file.format
            )));
        }
        if file.format == 0 {
            return Err(damaged("format 0".to_owned()));
        }
        file.clients
            .into_iter()
            .map(|r| {
                let role = match (file.format, r.role) {
                    (1, None) => FileRole::Member,
                    (2 | FORMAT, Some(role)) => role,
                    _ => return Err(damaged(format!("the role of {}", r.name))),
                };
                let issued = match (file.format, r.issued) {
                    (1 | 2, None) => None,
                    (FORMAT, Some(issued)) => Some(issued),
                    _ => return Err(damaged(format!("the issue date of {}", r.name))),
                };
                Ok(ClientRecord {
                    name: r.name,
                    role,
                    token_sha256: r.token_sha256,
                    paired_at: r.paired_at,
                    issued,
                    next_sha256: r.next_sha256,
                    next_issued: r.next_issued,
                    member: r.member,
                    hook: r.hook,
                })
            })
            .collect()
    }

    fn save(&self, clients: Vec<ClientRecord>) -> Result<(), ClientsError> {
        let io = |source| ClientsError::Io {
            path: self.path.clone(),
            source,
        };
        if let Some(dir) = self.path.parent() {
            make_dir(dir).map_err(io)?;
        }
        let text = serde_json::to_vec_pretty(&File {
            format: FORMAT,
            clients,
        })
        .map_err(|e| ClientsError::Damaged {
            path: self.path.clone(),
            reason: e.to_string(),
        })?;
        write_private(&self.path, &text).map_err(io)
    }

    /// Adds a client; one of the same name is replaced (addendum D7).
    ///
    /// # Errors
    /// [`ClientsError`].
    pub fn add(
        &self,
        name: &str,
        role: Role,
        token_sha256: &str,
        paired_at: OffsetDateTime,
    ) -> Result<(), ClientsError> {
        let mut clients = self.list()?;
        clients.retain(|c| c.name != name);
        let at = paired_at.format(&Rfc3339).unwrap_or_default();
        clients.push(ClientRecord {
            name: name.to_owned(),
            role: role.into(),
            token_sha256: token_sha256.to_owned(),
            paired_at: at.clone(),
            issued: Some(at),
            next_sha256: None,
            next_issued: None,
            member: None,
            hook: None,
        });
        self.save(clients)
    }

    /// Records the input hook `id` under `name` with a new token; the role of the hook's earlier
    /// record stays (an owner changed it to member to refuse its jogs), a first one is an owner.
    ///
    /// # Errors
    /// [`ClientsError`].
    pub fn mint_hook(
        &self,
        id: &str,
        name: &str,
        token_sha256: &str,
        paired_at: OffsetDateTime,
    ) -> Result<(), ClientsError> {
        let mut clients = self.list()?;
        let role = clients
            .iter()
            .find(|c| c.name == name && c.hook.as_deref() == Some(id))
            .map_or(FileRole::Owner, |c| c.role);
        clients.retain(|c| c.name != name);
        let at = paired_at.format(&Rfc3339).unwrap_or_default();
        clients.push(ClientRecord {
            name: name.to_owned(),
            role,
            token_sha256: token_sha256.to_owned(),
            paired_at: at.clone(),
            issued: Some(at),
            next_sha256: None,
            next_issued: None,
            member: None,
            hook: Some(id.to_owned()),
        });
        self.save(clients)
    }

    /// Removes the app called `name`; false when there is none.
    ///
    /// # Errors
    /// [`ClientsError`].
    pub fn remove(&self, name: &str) -> Result<bool, ClientsError> {
        let mut clients = self.list()?;
        let before = clients.len();
        clients.retain(|c| c.name != name);
        if clients.len() == before {
            return Ok(false);
        }
        self.save(clients)?;
        Ok(true)
    }

    /// Removes every owner: a setup starts from a list without owners (addendum D6).
    ///
    /// # Errors
    /// [`ClientsError`].
    pub fn drop_owners(&self) -> Result<(), ClientsError> {
        let mut clients = self.list()?;
        let before = clients.len();
        clients.retain(|c| c.role != FileRole::Owner);
        if clients.len() == before {
            return Ok(());
        }
        self.save(clients)
    }

    /// The client `token` belongs to (name and role).
    ///
    /// # Errors
    /// [`ClientsError`] for a damaged list.
    pub fn find(&self, token: &str) -> Result<Option<ClientRecord>, ClientsError> {
        let Some(token) = Token::from_hex(token) else {
            return Ok(None);
        };
        let hash = token.sha256_hex();
        let mut found = None;
        for client in self.list()? {
            if same(client.token_sha256.as_bytes(), hash.as_bytes()) {
                found = Some(client);
            }
        }
        Ok(found)
    }

    /// Whether `token` (64 hex characters) belongs to a paired app. The hash is compared with
    /// every entry in constant time.
    ///
    /// # Errors
    /// [`ClientsError`].
    pub fn accepts(&self, token: &str) -> Result<bool, ClientsError> {
        let Some(token) = Token::from_hex(token) else {
            return Ok(false);
        };
        let hash = token.sha256_hex();
        let found = self.list()?.iter().fold(false, |found, c| {
            same(c.token_sha256.as_bytes(), hash.as_bytes()) | found
        });
        Ok(found)
    }

    /// The name of the app `token` belongs to, for the log (`specs/0127` G33).
    ///
    /// # Errors
    /// [`ClientsError`] for a damaged list.
    pub fn name_of(&self, token: &str) -> Result<Option<String>, ClientsError> {
        let Some(token) = Token::from_hex(token) else {
            return Ok(None);
        };
        let hash = token.sha256_hex();
        Ok(self
            .list()?
            .into_iter()
            .find(|c| same(c.token_sha256.as_bytes(), hash.as_bytes()))
            .map(|c| c.name))
    }
}

impl Clients {
    /// Binds `name` to the device-group member id it gave at `Auth` (`specs/yccg-cloud`
    /// §d.2.6): when the machine room's keyring removes that member, this pairing ends too.
    /// Nothing is written when it is already bound so.
    ///
    /// # Errors
    /// [`ClientsError`].
    pub fn set_member(&self, name: &str, member: &str) -> Result<(), ClientsError> {
        let mut clients = self.list()?;
        let mut changed = false;
        for client in clients.iter_mut().filter(|c| c.name == name) {
            if client.member.as_deref() != Some(member) {
                client.member = Some(member.to_owned());
                changed = true;
            }
        }
        if changed { self.save(clients) } else { Ok(()) }
    }

    /// Stores `next_sha256` as the successor of `name`'s token, made at `now`.
    ///
    /// # Errors
    /// [`ClientsError`].
    pub fn set_next(
        &self,
        name: &str,
        next_sha256: &str,
        now: OffsetDateTime,
    ) -> Result<(), ClientsError> {
        let mut clients = self.list()?;
        for client in clients.iter_mut().filter(|c| c.name == name) {
            client.next_sha256 = Some(next_sha256.to_owned());
            client.next_issued = Some(now.format(&Rfc3339).unwrap_or_default());
        }
        self.save(clients)
    }

    /// Rotate credentials: every token removed but the input hooks' (they never leave the host
    /// and are made new at each start, **Proposal**); the removed clients, oldest first.
    ///
    /// # Errors
    /// [`ClientsError`].
    pub fn remove_all(&self) -> Result<Vec<ClientRecord>, ClientsError> {
        let (kept, removed): (Vec<_>, Vec<_>) =
            self.list()?.into_iter().partition(|c| c.hook.is_some());
        self.save(kept)?;
        Ok(removed)
    }
}

/// Equality of two byte strings of public length without an early exit.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && std::hint::black_box(a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y))) == 0
}

#[cfg(test)]
mod tests;
