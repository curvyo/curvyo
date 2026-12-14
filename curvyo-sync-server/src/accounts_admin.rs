//! The operator's account commands over the admin socket: disable, enable and the quota of one
//! account (ADR k68q note 2026-12-14 (b2), criteria 21 and 34).
//!
//! Each change appends its audit line first and changes nothing when that fails; the files are
//! written on a copy and put in force only when both went through. A disable ends the account's
//! sessions, then the hub closes its connections (`put_gate`).

use curvyo_account_core::audit::{Actor, Event};
use curvyo_account_core::{
    AccountId, AccountStatus, Accounts, AccountsFile, Bytes, QUOTA_MIN, Sessions,
};

use crate::accounts_store;
use crate::accounts_task::AccountsTask;
use crate::admin_wire::{ErrorWord, Reply};
use crate::clock;

impl AccountsTask {
    /// Disables `id`; answers the rooms it now refuses.
    pub(crate) fn account_disable(&mut self, id: AccountId) -> Reply {
        let Some(account) = self.file.accounts.get(&id) else {
            return Reply::Error(ErrorWord::UnknownAccount);
        };
        let name = account.display_name.clone();
        if account.status != AccountStatus::Enabled {
            return Reply::Disabled {
                changed: false,
                account: id.to_string(),
                name,
                rooms: Vec::new(),
            };
        }
        let mut accounts = self.file.accounts.clone();
        if let Some(a) = accounts.get_mut(&id) {
            a.status = AccountStatus::Disabled;
        }
        let mut sessions = self.sessions.clone();
        sessions.remove_account(&id);
        let event = Event::AccountDisabled {
            account: id,
            by: Actor::Operator,
        };
        if !self.commit(&event, accounts, Some(sessions)) {
            return Reply::Error(ErrorWord::Store);
        }
        // The online count is taken before the gate closes the account's connections.
        let rooms = self.account_rooms(id);
        self.put_gate();
        Reply::Disabled {
            changed: true,
            account: id.to_string(),
            name,
            rooms,
        }
    }

    /// Enables `id` again; its sessions do not come back, its rooms open at once.
    pub(crate) fn account_enable(&mut self, id: AccountId) -> Reply {
        let Some(account) = self.file.accounts.get(&id) else {
            return Reply::Error(ErrorWord::UnknownAccount);
        };
        let name = account.display_name.clone();
        let changed = account.status == AccountStatus::Disabled;
        if changed {
            let mut accounts = self.file.accounts.clone();
            if let Some(a) = accounts.get_mut(&id) {
                a.status = AccountStatus::Enabled;
            }
            let event = Event::AccountEnabled {
                account: id,
                by: Actor::Operator,
            };
            if !self.commit(&event, accounts, None) {
                return Reply::Error(ErrorWord::Store);
            }
            self.put_gate();
        }
        Reply::Enabled {
            changed,
            account: id.to_string(),
            name,
        }
    }

    /// Sets or clears the quota of `id`: at least 1 MB, counted over all its linked rooms.
    pub(crate) fn account_quota(&mut self, id: AccountId, quota: Option<Bytes>) -> Reply {
        let Some(account) = self.file.accounts.get(&id) else {
            return Reply::Error(ErrorWord::UnknownAccount);
        };
        if quota.is_some_and(|q| q < QUOTA_MIN) {
            return Reply::Error(ErrorWord::Invalid);
        }
        let name = account.display_name.clone();
        if account.quota != quota {
            let mut accounts = self.file.accounts.clone();
            if let Some(a) = accounts.get_mut(&id) {
                a.quota = quota;
            }
            let event = Event::AccountQuota {
                account: id,
                by: Actor::Operator,
            };
            if !self.commit(&event, accounts, None) {
                return Reply::Error(ErrorWord::Store);
            }
            self.put_gate();
        }
        Reply::Quota {
            account: id.to_string(),
            name,
            quota: quota.map(|q| q.0),
        }
    }

    /// The audit line of `event`, then `accounts` (and `sessions` when they changed) on disk; the
    /// state in memory changes only when all of it went through.
    fn commit(&mut self, event: &Event, accounts: Accounts, sessions: Option<Sessions>) -> bool {
        let line = curvyo_account_core::audit::line(clock::now(), event);
        let written = accounts_store::append_audit(&self.setup.data, &line)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                let file = AccountsFile {
                    settings: self.file.settings,
                    accounts: accounts.clone(),
                };
                accounts_store::save_file(&self.setup.data, &file).map_err(|e| e.to_string())
            })
            .and_then(|()| match &sessions {
                Some(sessions) => accounts_store::save_sessions(&self.setup.data, sessions)
                    .map_err(|e| e.to_string()),
                None => Ok(()),
            });
        if let Err(e) = written {
            self.log
                .line(&format!("the accounts could not be written: {e}"));
            return false;
        }
        self.file.accounts = accounts;
        if let Some(sessions) = sessions {
            self.sessions = sessions;
        }
        true
    }
}
