//! What an admin in the browser can ask of the accounts task (ADR k68q note 2026-12-14 (b2),
//! decisions 3 and 7, criterion 37): the same acts as the operator's socket, answered as JSON.
//!
//! Every call is checked against the session's admin rights **at that request**; without them
//! the task answers `None` and the route answers the 404 of a path that does not exist. Nothing
//! here adds a provider or an admin: both are read only, from the configuration file.

use curvyo_account_core::audit::Actor;
use curvyo_account_core::{
    AccountId, Bytes, Reference, SessionKind, SessionToken, SettingKey, SettingValue,
};
use serde_json::{Value, json};

use crate::accounts_task::AccountsTask;
use crate::admin_wire::{AccountRow, ErrorWord, Reply};
use crate::admin_wire_accounts::{effective_json, settings_json};
use crate::clock;

/// What an admin asks.
pub(crate) enum Call {
    /// The settings, the login in force, the room counts, the providers and the admins.
    Overview,
    /// Every account with what its rooms add up to.
    Accounts,
    /// The rooms linked to one account, the disable warning.
    Rooms(AccountId),
    /// The refused sign-ins of the last 24 hours.
    Identities,
    /// One setting.
    Settings {
        key: SettingKey,
        value: SettingValue,
    },
    /// One act on one account.
    Account { account: AccountId, action: Action },
    /// Allow the refused sign-in with this reference.
    Allow(Reference),
}

/// What is done to an account.
pub(crate) enum Action {
    Disable,
    Enable,
    Quota(Option<Bytes>),
    /// Delete, with the typed display name.
    Delete(String),
}

/// An HTTP status and its JSON body.
pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) body: Value,
}

impl Answer {
    pub(crate) fn ok(body: Value) -> Self {
        Self { status: 200, body }
    }

    /// A refusal: 400 with `{"error": <word>}`, or 500 for a store that failed.
    pub(crate) fn error(word: &str) -> Self {
        let status = if word == "store" { 500 } else { 400 };
        Self {
            status,
            body: json!({"error": word}),
        }
    }

    /// The 404 of a path that does not exist.
    pub(crate) fn not_found() -> Self {
        Self {
            status: 404,
            body: json!({"error": "not-found"}),
        }
    }
}

impl AccountsTask {
    /// The answer to one call of the session `token`, `None` when that session holds no admin
    /// rights now. `call` already holds the answer when the route refused the request before
    /// (no CSRF proof, a body that is not one): it is given only to an admin.
    pub(crate) fn browser(
        &mut self,
        token: &SessionToken,
        call: Result<Call, Answer>,
    ) -> Option<Answer> {
        let admin = self.admin_account(token)?;
        Some(match call {
            Err(answer) => answer,
            Ok(call) => self.call(admin, call),
        })
    }

    /// The enabled account whose live session `token` holds admin rights now.
    fn admin_account(&self, token: &SessionToken) -> Option<AccountId> {
        let now = clock::now();
        let session = self.sessions.live(&token.hash(), now)?;
        if session.kind != SessionKind::Browser || !session.admin(now, self.started) {
            return None;
        }
        self.file
            .accounts
            .get(&session.account)
            .filter(|a| a.enabled())
            .map(|a| a.id)
    }

    fn call(&mut self, admin: AccountId, call: Call) -> Answer {
        let by = Actor::Account(admin);
        match call {
            Call::Overview => Answer::ok(self.overview()),
            Call::Accounts => Answer::ok(self.accounts_json(admin)),
            Call::Rooms(id) => self.rooms_json(id),
            Call::Identities => Answer::ok(self.identities_json()),
            Call::Settings { key, value } => match self.settings_set(key, value, by) {
                Reply::Settings {
                    settings,
                    effective,
                    unreachable,
                    rooms,
                } => {
                    let mut body =
                        settings_body(&settings_json(&settings), &effective_json(effective));
                    body["rooms"] = json!(rooms);
                    if let Some(unreachable) = unreachable {
                        body["unreachable"] = json!(unreachable);
                    }
                    Answer::ok(body)
                }
                Reply::Error(word) => Answer::error(word.word()),
                _ => Answer::error("store"),
            },
            Call::Account { account, action } => self.account_action(admin, account, action),
            Call::Allow(reference) => match self.allow(reference, by) {
                Ok(created) => {
                    Answer::ok(json!({"ok": true, "account": created.account.to_string()}))
                }
                Err(word) => Answer::error(word.word()),
            },
        }
    }

    fn account_action(&mut self, admin: AccountId, id: AccountId, action: Action) -> Answer {
        let by = Actor::Account(admin);
        let Some(account) = self.file.accounts.get(&id) else {
            return Answer::error(ErrorWord::UnknownAccount.word());
        };
        // An admin ends his own account with "Delete my account" (fresh sign-in, typed name),
        // not here; disabling himself would lock him out until the operator's `admin enable`.
        if id == admin && matches!(action, Action::Disable | Action::Delete(_)) {
            return Answer::error("own-account");
        }
        let reply = match action {
            Action::Disable => self.account_disable(id, by),
            Action::Enable => self.account_enable(id, by),
            Action::Quota(quota) => self.account_quota(id, quota, by),
            Action::Delete(typed) => {
                if typed != account.display_name {
                    return Answer::error("name");
                }
                return match self.delete_account(id, by) {
                    Ok(done) if done.complete() => {
                        Answer::ok(json!({"ok": true, "rooms": done.rooms, "bytes": done.bytes}))
                    }
                    Ok(done) => Answer {
                        status: 500,
                        body: json!({"error": "store", "failed": done.unfinished()}),
                    },
                    Err(word) => Answer::error(word.word()),
                };
            }
        };
        match reply {
            Reply::Disabled { changed, .. } | Reply::Enabled { changed, .. } => {
                Answer::ok(json!({"ok": true, "changed": changed}))
            }
            Reply::Quota { quota, .. } => Answer::ok(json!({"ok": true, "quota": quota})),
            Reply::Error(word) => Answer::error(word.word()),
            _ => Answer::error("store"),
        }
    }

    /// `GET /api/admin/overview`.
    fn overview(&self) -> Value {
        let mut body = settings_body(
            &settings_json(&self.file.settings),
            &effective_json(self.effective_now()),
        );
        body["rooms"] = json!(self.room_counts());
        body["providers"] = json!(
            self.setup
                .registry
                .configs()
                .map(|c| json!({
                    "id": c.id.as_str(),
                    "name": c.name,
                    "issuer": c.issuer,
                    "email_domain": c.email_domain,
                    "allow_group": c.allow_group,
                    "ready": self.setup.registry.is_ready(&c.id),
                }))
                .collect::<Vec<_>>()
        );
        body["admins"] = json!(
            self.setup
                .admins
                .0
                .iter()
                .map(|entry| match entry {
                    curvyo_account_core::AdminName::Subject { provider, subject } => {
                        json!({"provider": provider.as_str(), "subject": subject})
                    }
                    curvyo_account_core::AdminName::Group { provider, group } => {
                        json!({"provider": provider.as_str(), "group": group})
                    }
                })
                .collect::<Vec<_>>()
        );
        body
    }

    /// `GET /api/admin/accounts`: by name, then id.
    fn accounts_json(&self, admin: AccountId) -> Value {
        let mut rows: Vec<AccountRow> = self.account_rows();
        rows.sort_by(|a, b| a.name.cmp(&b.name).then(a.account.cmp(&b.account)));
        let accounts: Vec<Value> = rows
            .into_iter()
            .map(|row| {
                let provider = curvyo_account_core::ProviderId::new(&row.provider)
                    .and_then(|id| self.setup.registry.config(&id).map(|c| c.name.clone()))
                    .unwrap_or(row.provider);
                json!({
                    "account": row.account,
                    "name": row.name,
                    "provider": provider,
                    "created": row.created,
                    "last_sign_in": row.last_sign_in,
                    "admin": row.admin,
                    "own": row.account == admin.to_string(),
                    "rooms": row.rooms,
                    "bytes": row.bytes,
                    "quota": row.quota,
                    "status": row.status,
                    "sessions": row.sessions,
                })
            })
            .collect();
        json!({ "accounts": accounts })
    }

    /// `GET /api/admin/rooms?account=`: the biggest first, ids cut to 8 hex digits; then the
    /// account's backup records, id (8 hex digits) and size only.
    fn rooms_json(&self, id: AccountId) -> Answer {
        if self.file.accounts.get(&id).is_none() {
            return Answer::error(ErrorWord::UnknownAccount.word());
        }
        let rooms: Vec<Value> = self
            .account_rooms(id)
            .into_iter()
            .map(|room| {
                let mut row = json!({
                    "room": room.room.get(..8).unwrap_or(&room.room),
                    "bytes": room.bytes,
                    "last_write": (room.last_write != 0)
                        .then(|| curvyo_account_core::UnixTime(room.last_write).day().to_string()),
                    "members": room.members,
                    "online": room.online,
                    "also_used_by": room.also_used_by,
                    "members_without_account": room.without_account,
                });
                // Only a connector's room carries the key (criterion 87, UX notes 23.1).
                if let (Some(seen), Some(fields)) = (room.connector, row.as_object_mut()) {
                    fields.insert("connector".to_owned(), json!(seen));
                }
                row
            })
            .collect();
        let backups: Vec<Value> = self
            .account_backups(id)
            .into_iter()
            .map(|backup| {
                json!({"id": backup.id.get(..8).unwrap_or(&backup.id), "bytes": backup.bytes})
            })
            .collect();
        Answer::ok(json!({ "rooms": rooms, "backups": backups }))
    }

    /// `GET /api/admin/identities`: the refused sign-ins, without the provider's subject.
    fn identities_json(&self) -> Value {
        match self.identities() {
            Reply::Identities {
                login,
                started,
                rows,
            } => json!({
                "login": login.word(),
                "started": started,
                "identities": rows
                    .into_iter()
                    .map(|r| json!({"time": r.time, "provider": r.provider, "ref": r.reference,
                        "reason": r.reason, "name": r.name}))
                    .collect::<Vec<_>>(),
            }),
            _ => json!({"identities": []}),
        }
    }
}

/// `{"settings": .., "effective_login": ..}` from the socket's two texts.
fn settings_body(settings: &str, effective: &str) -> Value {
    json!({
        "settings": serde_json::from_str::<Value>(settings).unwrap_or(Value::Null),
        "effective_login": serde_json::from_str::<Value>(effective).unwrap_or(Value::Null),
    })
}
