//! The settings locks the hub holds for its connector (ADR xw54).

use curvyo_connector_core::{
    ClientKind, ConnectorMachine, ErrorCode, LockChange, LockEntry, MAX_LOCKS, Message, Peer,
    SettingKey, SettingLock, SettingResult, SettingWrite, WriteOutcome, lock_change, out_of_range,
    same,
};
use std::collections::BTreeMap;
use time::OffsetDateTime;

use super::{Hub, HubMode, Inner};
use crate::admin_log::AdminEvent;
use crate::job_log::log_time;

/// Where a connection comes from, as the lock rule needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    /// What the client said it is in `Hello`.
    pub kind: ClientKind,
    /// The connection is from the connector's own host.
    pub local: bool,
}

impl Default for Origin {
    /// An app on another computer: the most restricted origin.
    fn default() -> Self {
        Self {
            kind: ClientKind::App,
            local: false,
        }
    }
}

impl Inner {
    /// The locks in force.
    pub(super) fn locks(&self) -> &BTreeMap<SettingKey, LockEntry> {
        self.setup
            .as_ref()
            .map_or(&self.foreground_locks, |m| &m.locks)
    }

    /// The locks as the messages carry them, by key.
    pub(super) fn lock_list(&self) -> Vec<SettingLock> {
        self.locks()
            .iter()
            .map(|(key, entry)| SettingLock {
                key: key.clone(),
                by: entry.by.clone(),
                at: entry.at.clone(),
            })
            .collect()
    }
}

fn error(code: ErrorCode, text: impl Into<String>) -> Message {
    Message::Error {
        code,
        message: text.into(),
    }
}

/// The keys of an admin log subject: the names, or "all, n keys".
fn subject(keys: &[SettingKey], all: bool) -> String {
    if all {
        format!("all, {} keys", keys.len())
    } else {
        keys.iter()
            .map(SettingKey::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl Hub {
    /// Whether the access table's role step applies: foreground mode has no roles.
    pub(super) fn role_of(&self, peer: &Peer) -> Option<curvyo_connector_core::Role> {
        (!self.common.is_foreground()).then_some(peer.role)
    }

    /// The rows of a write that are not locked, and the locked keys; the order of the request is
    /// kept in `order` so the answer can name every row.
    pub(super) fn split_locked(inner: &Inner, rows: Vec<SettingWrite>) -> Split {
        let locks = inner.locks();
        let order: Vec<SettingKey> = rows.iter().map(|r| r.key.clone()).collect();
        let (locked, rest): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .partition(|row| locks.contains_key(&row.key));
        let mut refused = Vec::new();
        let mut unchanged = Vec::new();
        let mut open = Vec::new();
        for row in rest {
            let Some(why) = out_of_range(&row.key, &row.value) else {
                open.push(row);
                continue;
            };
            // A value outside the range that the last read table already holds: the row keeps
            // it, so it is neither refused nor sent (the table may be older than the machine's,
            // so an unchecked value never reaches the controller).
            let kept = inner
                .known
                .get(&row.key)
                .is_some_and(|now| same(now, &row.value.as_text()));
            if kept {
                unchanged.push(row.key);
            } else {
                refused.push((row.key, why));
            }
        }
        Split {
            order,
            locked: locked.into_iter().map(|row| row.key).collect(),
            refused,
            unchanged,
            open,
        }
    }

    /// `LockSettings`: the keys, or every key of the last table read, are locked for this
    /// machine; held in `connector.toml` when configured.
    pub fn lock_settings(
        &self,
        keys: Vec<SettingKey>,
        all: bool,
        peer: &Peer,
        origin: Origin,
    ) -> Message {
        self.change_locks(LockChange::Add, keys, all, peer, origin)
    }

    /// `UnlockSettings`: the keys, or every lock, are lifted; only from `curvyoctl` on the host.
    pub fn unlock_settings(
        &self,
        keys: Vec<SettingKey>,
        all: bool,
        peer: &Peer,
        origin: Origin,
    ) -> Message {
        self.change_locks(LockChange::Remove, keys, all, peer, origin)
    }

    /// `GetSettingsLocks`: every lock, and how many keys the last read table had.
    #[must_use]
    pub fn settings_locks(&self) -> Message {
        locks_message(&self.lock())
    }

    fn change_locks(
        &self,
        change: LockChange,
        keys: Vec<SettingKey>,
        all: bool,
        peer: &Peer,
        origin: Origin,
    ) -> Message {
        // A lock is a change of the configuration, whose lock comes before the machine's.
        let _one_at_a_time = match self.common.begin_change() {
            Ok(turn) => turn,
            Err(refused) => {
                return Message::Error {
                    code: refused.code,
                    message: refused.text,
                };
            }
        };
        let mut inner = self.lock();
        let role = self.role_of(peer);
        if let Err(code) = lock_change(change, role, origin.kind, origin.local) {
            return self.lock_refusal(code);
        }
        let mut locks = inner.locks().clone();
        let touched = match Self::touched_keys(&inner, change, keys, all) {
            Ok(touched) => touched,
            Err(message) => return *message,
        };
        match change {
            LockChange::Add => {
                let entry = LockEntry {
                    by: Some(peer.name.clone()),
                    at: Some(log_time(OffsetDateTime::now_utc())),
                };
                for key in &touched {
                    locks.entry(key.clone()).or_insert_with(|| entry.clone());
                }
            }
            LockChange::Remove => {
                for key in &touched {
                    locks.remove(key);
                }
            }
        }
        if locks.len() > MAX_LOCKS {
            return error(
                ErrorCode::Malformed,
                format!("At most {MAX_LOCKS} settings are locked."),
            );
        }
        if let Err(message) = self.store_locks(&mut inner, locks) {
            return *message;
        }
        let subject = subject(&touched, all);
        let event = match change {
            LockChange::Add => AdminEvent::SettingsLocked {
                keys: subject,
                local: origin.local,
            },
            LockChange::Remove => AdminEvent::SettingsUnlocked {
                keys: subject,
                local: origin.local,
            },
        };
        self.common.append_admin(&peer.name, &event);
        locks_message(&inner)
    }

    /// The keys a call names: the ones given, or with `all` every key of the last table read
    /// (locking) or every lock held (lifting).
    fn touched_keys(
        inner: &Inner,
        change: LockChange,
        keys: Vec<SettingKey>,
        all: bool,
    ) -> Result<Vec<SettingKey>, Box<Message>> {
        match (all, change) {
            (true, LockChange::Add) if inner.known.is_empty() => Err(Box::new(error(
                ErrorCode::NotRead,
                "The settings were not read yet: read them first, then lock.",
            ))),
            (true, LockChange::Add) => Ok(inner.known.iter().map(|(key, _)| key.clone()).collect()),
            (true, LockChange::Remove) => Ok(inner.locks().keys().cloned().collect()),
            (false, _) if keys.is_empty() => Err(Box::new(error(
                ErrorCode::Malformed,
                "Name the settings, or say all.",
            ))),
            (false, _) => Ok(keys),
        }
    }

    /// The refusal of a lock call, in words that name what to do.
    fn lock_refusal(&self, code: ErrorCode) -> Message {
        match code {
            ErrorCode::UnlockLocalOnly => error(
                code,
                format!(
                    "Locks are lifted only on the connector's host ({}): run `curvyoctl settings \
                     unlock` there, or edit connector.toml.",
                    self.common.name()
                ),
            ),
            ErrorCode::LockedAtConnector => error(
                code,
                "Locks are set and lifted at the connector, not from the app: use `curvyoctl \
                 settings lock` or `unlock`.",
            ),
            other => crate::hub::Refused::fixed(other).message(),
        }
    }

    /// Holds `locks`: written into `connector.toml` first when configured, so a failed write
    /// changes nothing.
    fn store_locks(
        &self,
        inner: &mut Inner,
        locks: BTreeMap<SettingKey, LockEntry>,
    ) -> Result<(), Box<Message>> {
        let (Some(mut config), Some(setup)) = (self.common.config(), inner.setup.clone()) else {
            inner.foreground_locks = locks;
            return Ok(());
        };
        let Some(at) = config.machines.iter().position(|m| m.id == setup.id) else {
            // Removed while the call waited.
            return Err(Box::new(
                crate::hub::Refused::fixed(ErrorCode::UnknownMachine).message(),
            ));
        };
        config.machines[at] = ConnectorMachine { locks, ..setup };
        if let Err(e) = self.common.store(&mut config) {
            let _ = inner.notices.send_at(
                curvyo_connector_core::LogLevel::Error,
                format!("Cannot write the locks: {e}"),
            );
            return Err(Box::new(error(
                ErrorCode::WrongState,
                "The locks were not written.",
            )));
        }
        inner.setup = Some(config.machines[at].clone());
        self.common.set_mode(HubMode::Configured(Box::new(config)));
        Ok(())
    }
}

fn locks_message(inner: &Inner) -> Message {
    Message::SettingsLocks {
        locks: inner.lock_list(),
        known: u32::try_from(inner.known.len()).unwrap_or(u32::MAX),
    }
}

/// A write split by the locks.
pub(super) struct Split {
    /// Every key of the request, in its order.
    pub(super) order: Vec<SettingKey>,
    /// The keys that are locked.
    pub(super) locked: Vec<SettingKey>,
    /// The keys whose value is outside the key's range, with the range in words; never sent.
    pub(super) refused: Vec<(SettingKey, String)>,
    /// The keys whose value is outside the range but already held; never sent.
    pub(super) unchanged: Vec<SettingKey>,
    /// The rows that may go to the controller.
    pub(super) open: Vec<SettingWrite>,
}

impl Split {
    /// One result per row of the request, in its order: `Locked` for a locked key, `Refused` with
    /// the range for a value outside it, `Unchanged` for one already held, else the
    /// controller's result (`NotSent` when it gave none).
    pub(super) fn merge(&self, mut results: Vec<SettingResult>) -> Vec<SettingResult> {
        self.order
            .iter()
            .map(|key| {
                if self.locked.contains(key) {
                    SettingResult {
                        key: key.clone(),
                        outcome: WriteOutcome::Locked,
                    }
                } else if let Some((_, text)) = self.refused.iter().find(|(k, _)| k == key) {
                    SettingResult {
                        key: key.clone(),
                        outcome: WriteOutcome::Refused { text: text.clone() },
                    }
                } else if self.unchanged.contains(key) {
                    SettingResult {
                        key: key.clone(),
                        outcome: WriteOutcome::Unchanged,
                    }
                } else if let Some(at) = results.iter().position(|r| &r.key == key) {
                    results.remove(at)
                } else {
                    SettingResult {
                        key: key.clone(),
                        outcome: WriteOutcome::NotSent,
                    }
                }
            })
            .collect()
    }
}
