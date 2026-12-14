//! The one task that owns the account state (ADR k68q note 2026-12-14, ADR 1zr0 note
//! 2026-12-14): the settings, the accounts, the sessions, the transactions, the throttle and the
//! refused sign-ins, and the files they are kept in. Everything that changes them is a message to it, so no two changes race.
//!
//! It runs on a blocking thread like the hub. A settings change is written to the files first
//! (the audit line before it), then the quotas go to the hub and the login in force to the
//! well-known document; a failed write changes nothing and answers `store`.

use std::path::PathBuf;
use std::sync::Arc;

use curvyo_account_core::audit::{self, Event};
use curvyo_account_core::refused::RefusedList;
use curvyo_account_core::throttle::Throttle;
use curvyo_account_core::transaction::Transactions;
use curvyo_account_core::{
    AccountsFile, AdminNames, Effective, Login, ProviderId, Sessions, SettingKey, SettingValue,
    UnixTime, effective_login,
};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};

use crate::accounts_signin::Message;
use crate::accounts_store::{self, Loaded, quotas_of};
use crate::admin_wire::{AccountRow, ErrorWord, IdentityRow, Reply, Request};
use crate::clock;
use crate::hub::ToHub;
use crate::log::Log;
use crate::oidc_registry::Registry;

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
}

/// The account state and what it needs to act.
pub(crate) struct AccountsTask {
    pub(crate) setup: Setup,
    pub(crate) file: AccountsFile,
    pub(crate) sessions: Sessions,
    pub(crate) refused: RefusedList,
    pub(crate) transactions: Transactions,
    pub(crate) throttle: Throttle,
    pub(crate) started: UnixTime,
    hub: mpsc::UnboundedSender<ToHub>,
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
            loaded
                .accounts
                .get(id)
                .is_some_and(|a| setup.providers.contains(&a.provider))
        });
        changed += sessions.end_admin_rights();
        if changed > 0
            && let Err(e) = accounts_store::save_sessions(&setup.data, &sessions)
        {
            log.line(&format!("the sessions file could not be rewritten: {e}"));
        }
        let task = Self {
            file: AccountsFile {
                settings: loaded.settings,
                accounts: loaded.accounts,
            },
            sessions,
            refused: RefusedList::default(),
            transactions: Transactions::default(),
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

    fn effective_now(&self) -> Effective {
        effective_login(
            self.file.settings.login,
            self.setup.providers.len(),
            self.setup.https,
        )
    }

    /// Handles messages until every sender is gone. Blocking: run it on its own thread.
    pub(crate) fn run(mut self, mut inbox: mpsc::UnboundedReceiver<ToAccounts>) {
        while let Some(message) = inbox.blocking_recv() {
            match message {
                ToAccounts::Admin { request, reply } => {
                    // A closed reply channel is a command that gave up; the change stands.
                    let _ = reply.send(self.admin(request));
                }
                ToAccounts::SignIn(message) => self.sign_in_message(message),
            }
        }
    }

    fn admin(&mut self, request: Request) -> Reply {
        match request {
            Request::Settings => self.settings_reply(None),
            Request::SettingsSet { key, value } => self.settings_set(key, value),
            Request::Accounts => Reply::Accounts(self.account_rows()),
            Request::Identities => self.identities(),
            Request::Rooms | Request::DeleteRoom(_) => Reply::Error(ErrorWord::UnknownCommand),
        }
    }

    fn settings_reply(&self, unreachable: Option<Vec<String>>) -> Reply {
        Reply::Settings {
            settings: self.file.settings,
            effective: self.effective_now(),
            unreachable,
        }
    }

    /// A settings change, validated, then written (the audit line first), then in force; a
    /// failed write changes nothing.
    fn settings_set(&mut self, key: SettingKey, value: SettingValue) -> Reply {
        if value == SettingValue::Login(Login::Optional) {
            let wanted = effective_login(
                Login::Optional,
                self.setup.providers.len(),
                self.setup.https,
            );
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
        let Ok(next) = self.file.settings.set(key, value) else {
            return Reply::Error(ErrorWord::Invalid);
        };
        if let Err(e) = self.write_settings(key, next) {
            self.log
                .line(&format!("the instance settings could not be written: {e}"));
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
        let turned_on = value == SettingValue::Login(Login::Optional);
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
    ) -> Result<(), String> {
        let line = audit::line(clock::now(), &Event::SettingsSet { key });
        accounts_store::append_audit(&self.setup.data, &line).map_err(|e| e.to_string())?;
        let file = AccountsFile {
            settings: next,
            accounts: self.file.accounts.clone(),
        };
        accounts_store::save_file(&self.setup.data, &file).map_err(|e| e.to_string())
    }

    /// The accounts by creation day, then id.
    fn account_rows(&self) -> Vec<AccountRow> {
        let now = clock::now();
        let mut accounts: Vec<_> = self.file.accounts.iter().collect();
        accounts.sort_by_key(|a| a.created);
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
                }
            })
            .collect()
    }

    fn identities(&self) -> Reply {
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
