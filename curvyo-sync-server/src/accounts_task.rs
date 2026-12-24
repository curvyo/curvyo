//! The one task that owns the account state (ADR k68q note 2026-12-14, ADR 1zr0 note
//! 2026-12-14): the settings, the accounts, the sessions, the transactions, the throttle and the
//! refused sign-ins, and the files they are kept in. Everything that changes them is a message to it, so no two changes race.
//!
//! It runs on a blocking thread like the hub, over a bounded inbox (`ACCOUNTS_INBOX`): a route
//! that finds it full answers 503 instead of queueing without limit. The task waits on the hub
//! (a gate to put in force, a count to read); **the hub never waits on the task**, or the two
//! would deadlock. A settings change is written to the files first
//! (the audit line before it), then the quotas go to the hub and the login in force to the
//! well-known document; a failed write changes nothing and answers `store`.

use std::path::PathBuf;
use std::sync::Arc;

use curvyo_account_core::app_code::AppCodes;
use curvyo_account_core::audit::{self, Actor, Event};
use curvyo_account_core::confirmed::Confirmations;
use curvyo_account_core::refused::RefusedList;
use curvyo_account_core::throttle::Throttle;
use curvyo_account_core::transaction::Transactions;
use curvyo_account_core::{
    AccountId, AccountStatus, AccountsFile, AdminNames, Effective, Login, ProviderId, SessionToken,
    Sessions, SettingKey, SettingValue, UnixTime, effective_login,
};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};

use crate::accounts_browser::{Answer, Call};
use crate::accounts_signin::Message;
use crate::accounts_store::{self, Loaded, quotas_of};
use crate::admin_wire::{AccountRow, ErrorWord, IdentityRow, Reply, Request, RoomCounts};
use crate::admin_wire_pages::accounts_page;
use crate::clock;
use crate::hub::ToHub;
use crate::log::Log;
use crate::login_gate::{gate_of, owner_quotas};
use crate::metrics::Counters;
use crate::oidc_registry::Registry;

/// How many messages wait for the accounts task at most; a route that finds the inbox full
/// answers 503 `busy` with `Retry-After: 1` (the callback redirects with `incomplete`). The
/// admin socket waits for room.
pub(crate) const ACCOUNTS_INBOX: usize = 1_024;

/// What the rest of the server tells the task.
pub(crate) enum ToAccounts {
    /// The operator's admin socket asks; the answer goes back on `reply`.
    Admin {
        /// What is asked.
        request: Request,
        /// Where the answer goes.
        reply: oneshot::Sender<Reply>,
    },
    /// A sign-in route asks.
    SignIn(Message),
    /// An `/api/admin/*` route asks for a session's admin; the answer is `None` unless that
    /// session holds admin rights now (the route then answers the 404 of an unknown path).
    Browser {
        /// The session cookie.
        token: SessionToken,
        /// What is asked, or the answer the route already knows (a CSRF refusal, a bad body).
        call: Result<Call, Answer>,
        /// Where the answer goes.
        reply: oneshot::Sender<Option<Answer>>,
    },
}

/// What the task knows of the configuration, fixed at start.
pub(crate) struct Setup {
    /// The data directory.
    pub(crate) data: PathBuf,
    /// The `[[oidc]]` ids, in file order.
    pub(crate) providers: Vec<ProviderId>,
    /// The `[[admin]]` entries.
    pub(crate) admins: AdminNames,
    /// Whether `public_url` is `https`.
    pub(crate) https: bool,
    /// The providers, read when login is turned on.
    pub(crate) registry: Arc<Registry>,
    /// The runtime the task waits on while it reads them.
    pub(crate) runtime: Handle,
    /// The metrics' counters; the task counts sign-ins (criterion 98).
    pub(crate) counters: Arc<Counters>,
}

/// The account state and what it needs to act.
pub(crate) struct AccountsTask {
    pub(crate) setup: Setup,
    pub(crate) file: AccountsFile,
    pub(crate) sessions: Sessions,
    pub(crate) refused: RefusedList,
    pub(crate) transactions: Transactions,
    /// The fresh acts confirmed and not used yet: in memory only, gone at a restart.
    pub(crate) confirmations: Confirmations,
    pub(crate) app_codes: AppCodes,
    pub(crate) throttle: Throttle,
    pub(crate) started: UnixTime,
    pub(crate) hub: mpsc::UnboundedSender<ToHub>,
    effective: watch::Sender<Effective>,
    pub(crate) log: Log,
}

impl AccountsTask {
    /// The task over what the files held at the start; it publishes the login in force.
    pub(crate) fn new(
        setup: Setup,
        loaded: Loaded,
        hub: mpsc::UnboundedSender<ToHub>,
        effective: watch::Sender<Effective>,
        log: Log,
    ) -> Self {
        let now = clock::now();
        let mut sessions = loaded.sessions;
        // At load, ended sessions go, so do the sessions of an account whose provider the config
        // no longer lists, and every admin right ends (a restart's, whatever the clock says); the
        // file follows when any went.
        let mut changed = sessions.drop_ended(now);
        changed += sessions.retain_accounts(|id| {
            loaded.accounts.get(id).is_some_and(|a| {
                setup.providers.contains(&a.provider) && a.status != AccountStatus::Deleting
            })
        });
        changed += sessions.end_admin_rights(now);
        if changed > 0
            && let Err(e) = accounts_store::save_sessions(&setup.data, &sessions)
        {
            log.error(
                "sessions-write-failed",
                &format!("the sessions file could not be rewritten: {e}"),
            );
        }
        let task = Self {
            file: AccountsFile {
                settings: loaded.settings,
                accounts: loaded.accounts,
            },
            sessions,
            refused: RefusedList::default(),
            transactions: Transactions::default(),
            confirmations: Confirmations::default(),
            app_codes: AppCodes::default(),
            throttle: Throttle::default(),
            started: now,
            hub,
            effective,
            log,
            setup,
        };
        task.effective.send_replace(task.effective_now());
        task
    }

    pub(crate) fn effective_now(&self) -> Effective {
        effective_login(
            self.file.settings.login,
            self.setup.providers.len(),
            self.setup.https,
        )
    }

    /// Handles messages until every sender is gone. Blocking: run it on its own thread.
    pub(crate) fn run(mut self, mut inbox: mpsc::Receiver<ToAccounts>) {
        // The hub runs already: the deletions a crash interrupted are finished first.
        self.resume_deletions();
        while let Some(message) = inbox.blocking_recv() {
            match message {
                ToAccounts::Admin { request, reply } => {
                    // A closed reply channel is a command that gave up; the change stands.
                    let _ = reply.send(self.admin(request));
                }
                ToAccounts::SignIn(message) => self.sign_in_message(message),
                ToAccounts::Browser { token, call, reply } => {
                    let _ = reply.send(self.browser(&token, call));
                }
            }
        }
    }

    fn admin(&mut self, request: Request) -> Reply {
        match request {
            Request::Settings => self.settings_reply(None),
            Request::SettingsSet { key, value } => self.settings_set(key, value, Actor::Operator),
            Request::Accounts => Reply::Accounts(accounts_page(self.account_rows(), None)),
            Request::AccountsAfter(cursor) => {
                Reply::Accounts(accounts_page(self.account_rows(), Some(cursor)))
            }
            Request::Identities => self.identities(),
            Request::AccountDisable(id) => self.account_disable(id, Actor::Operator),
            Request::AccountEnable(id) => self.account_enable(id, Actor::Operator),
            Request::AccountQuota { account, quota } => {
                self.account_quota(account, quota, Actor::Operator)
            }
            Request::AccountRooms(id) => self.operator_rooms(id),
            Request::AccountDelete(id) => self.operator_delete(id),
            Request::Allow(reference) => match self.allow(reference, Actor::Operator) {
                Ok(created) => Reply::Allowed {
                    account: created.account.to_string(),
                    name: created.name,
                    provider: created.provider.to_string(),
                },
                Err(word) => Reply::Error(word),
            },
            Request::Rooms | Request::RoomsAfter(_) | Request::DeleteRoom(_) => {
                Reply::Error(ErrorWord::UnknownCommand)
            }
        }
    }

    fn settings_reply(&self, unreachable: Option<Vec<String>>) -> Reply {
        Reply::Settings {
            settings: self.file.settings,
            effective: self.effective_now(),
            unreachable,
            rooms: self.room_counts(),
        }
    }

    /// The rooms there are and those without an account, asked of the hub; none when it is gone.
    pub(crate) fn room_counts(&self) -> Option<RoomCounts> {
        let (reply, answer) = oneshot::channel();
        self.hub.send(ToHub::RoomCounts { reply }).ok()?;
        answer.blocking_recv().ok()
    }

    /// Puts the login rule now in force in the relay: who may act, and the account quotas. The
    /// relay closes what the gate refuses before this returns, so a disable ends its connections
    /// within a second. A hub that is gone has nothing to tell.
    pub(crate) fn put_gate(&self) {
        let (done, ack) = oneshot::channel();
        let sent = self.hub.send(ToHub::SetGate {
            gate: gate_of(
                self.effective_now(),
                &self.file.settings,
                &self.file.accounts,
            ),
            quotas: owner_quotas(&self.file.accounts),
            done,
        });
        if sent.is_ok() {
            let _ = ack.blocking_recv();
        }
    }

    /// The rooms of an account as the hub lists them, with the names of the accounts that share a
    /// member with each.
    pub(crate) fn account_rooms(&self, account: AccountId) -> Vec<crate::admin_wire::LinkedRoom> {
        let (reply, answer) = oneshot::channel();
        if self
            .hub
            .send(ToHub::AccountRooms { account, reply })
            .is_err()
        {
            return Vec::new();
        }
        let views = answer.blocking_recv().unwrap_or_default();
        views
            .into_iter()
            .map(|view| crate::admin_wire::LinkedRoom {
                room: crate::store::room_hex(view.room),
                bytes: view.bytes,
                last_write: view.last_write,
                members: view.members,
                online: view.online,
                also_used_by: view
                    .sharing
                    .iter()
                    .filter_map(|id| self.file.accounts.get(id))
                    .map(|a| a.display_name.clone())
                    .collect(),
                without_account: view.without_account,
                connector: view.connector,
            })
            .collect()
    }

    /// The rooms and bytes linked to each account, asked of the hub; empty when it is gone.
    pub(crate) fn account_totals(&self) -> std::collections::BTreeMap<AccountId, (u64, u64)> {
        let (reply, answer) = oneshot::channel();
        if self.hub.send(ToHub::AccountTotals { reply }).is_err() {
            return std::collections::BTreeMap::new();
        }
        answer.blocking_recv().unwrap_or_default()
    }

    /// A settings change, validated, then written (the audit line first), then in force; a
    /// failed write changes nothing.
    pub(crate) fn settings_set(
        &mut self,
        key: SettingKey,
        value: SettingValue,
        by: Actor,
    ) -> Reply {
        if let SettingValue::Login(wanted @ (Login::Optional | Login::Required)) = value {
            let wanted = effective_login(wanted, self.setup.providers.len(), self.setup.https);
            match wanted.off_because {
                Some(curvyo_account_core::LoginOff::NoProvider) => {
                    return Reply::Error(ErrorWord::NoProvider);
                }
                Some(curvyo_account_core::LoginOff::NoHttps) => {
                    return Reply::Error(ErrorWord::NoHttps);
                }
                None => {}
            }
        }
        let next = match self.file.settings.set(key, value, clock::now()) {
            Ok(next) => next,
            Err(curvyo_account_core::SettingsError::NotRequired) => {
                return Reply::Error(ErrorWord::NotRequired);
            }
            Err(curvyo_account_core::SettingsError::DayInThePast) => {
                return Reply::Error(ErrorWord::DayInThePast);
            }
            Err(_) => return Reply::Error(ErrorWord::Invalid),
        };
        if let Err(e) = self.write_settings(key, next, by) {
            self.log.error(
                "settings-write-failed",
                &format!("the instance settings could not be written: {e}"),
            );
            return Reply::Error(ErrorWord::Store);
        }
        let previous_quotas = quotas_of(&self.file.settings);
        self.file.settings = next;
        if quotas_of(&next) != previous_quotas {
            let (done, ack) = oneshot::channel();
            let sent = self.hub.send(ToHub::SetQuotas {
                quotas: quotas_of(&next),
                done,
            });
            if sent.is_ok() {
                let _ = ack.blocking_recv();
            }
        }
        self.effective.send_replace(self.effective_now());
        self.put_gate();
        let turned_on = matches!(
            value,
            SettingValue::Login(Login::Optional | Login::Required)
        );
        // Every provider not read yet is read once before the answer, which names those that
        // cannot be reached (criterion 110).
        let unreachable = turned_on.then(|| {
            self.setup
                .runtime
                .block_on(self.setup.registry.discover_pending())
        });
        self.settings_reply(unreachable)
    }

    /// The audit line, then `accounts.json` with `next`; the old settings stay in memory until
    /// both are on disk.
    fn write_settings(
        &self,
        key: SettingKey,
        next: curvyo_account_core::InstanceSettings,
        by: Actor,
    ) -> Result<(), String> {
        let line = audit::line(clock::now(), &Event::SettingsSet { key, by });
        accounts_store::append_audit(&self.setup.data, &line).map_err(|e| e.to_string())?;
        let file = AccountsFile {
            settings: next,
            accounts: self.file.accounts.clone(),
        };
        accounts_store::save_file(&self.setup.data, &file).map_err(|e| e.to_string())
    }

    /// The accounts by creation day, then id.
    pub(crate) fn account_rows(&self) -> Vec<AccountRow> {
        let now = clock::now();
        let totals = self.account_totals();
        let mut accounts: Vec<_> = self.file.accounts.iter().collect();
        accounts.sort_by_key(|a| (a.created, a.id.0));
        accounts
            .into_iter()
            .map(|a| {
                let admin = self.setup.admins.names_subject(&a.provider, &a.subject)
                    || self
                        .sessions
                        .of(&a.id, now)
                        .any(|s| s.admin(now, self.started));
                AccountRow {
                    account: a.id.to_string(),
                    provider: a.provider.to_string(),
                    name: a.display_name.clone(),
                    created: a.created.to_string(),
                    last_sign_in: a.last_sign_in.to_string(),
                    admin,
                    sessions: self.sessions.count(&a.id, now) as u64,
                    status: a.status.word().to_owned(),
                    quota: a.quota.map(|q| q.0),
                    rooms: totals.get(&a.id).map_or(0, |t| t.0),
                    bytes: totals.get(&a.id).map_or(0, |t| t.1),
                }
            })
            .collect()
    }

    pub(crate) fn identities(&self) -> Reply {
        let now = clock::now();
        Reply::Identities {
            login: self.effective_now().login,
            started: self.started.0,
            rows: self
                .refused
                .list(now)
                .into_iter()
                .map(|r| IdentityRow {
                    time: r.time.0,
                    provider: r.provider.to_string(),
                    reference: r.reference.to_string(),
                    reason: r.reason.word().to_owned(),
                    name: r.display_name.clone(),
                    subject: r.subject.clone(),
                })
                .collect(),
        }
    }
}
