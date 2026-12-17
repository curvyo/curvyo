//! The fresh acts on an account's old cloud space as the accounts task carries them out for the
//! person in the browser (criterion 32d, architect b4b pass 3.1 to 3.3).
//!
//! Both start like Delete my account: a browser session of an enabled account and the typed
//! display name, then a fresh sign-in at the provider. The callback acts only when `auth_time` is
//! within 300 s and the identity is the account's; otherwise it writes `fresh-signin-refused`
//! and changes nothing.
//!
//! Start over: the quota headroom again, then the hub marks every current link old (its line
//! `start-over` first, then `accounts/links.json` once). Delete old cloud space: the line
//! `old-space-deleted`, each old room deleted by the hub (its tombstone the commit point; one
//! already gone counts as done), then the old backup records. A failure leaves the rest old,
//! listed and counted; pressing again deletes it (no `deleting` status, no resume at start).

use std::net::IpAddr;

use curvyo_account_core::audit::{DeleteRefusal, Event, FreshAct};
use curvyo_account_core::start_over::start_over_full;
use curvyo_account_core::{AccountId, Bytes, ProviderId, SessionKind, SessionToken};
use tokio::sync::oneshot::{self, Sender};

use crate::accounts_delete::{Fresh, Who};
use crate::accounts_task::AccountsTask;
use crate::admin_wire::{ErrorWord, Reply};
use crate::hub::{AccountUsage, OldSpaceAsk, OldSpaceRooms, ToHub};

/// What the start of a fresh act finds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OldSpaceStart {
    /// No browser session of an enabled account.
    SignedOut,
    /// The typed name is not the display name.
    Name,
    /// Nothing to act on: no link at all (Start over) or no old link (Delete old cloud space).
    None,
    /// Start over only: the quota leaves less than the headroom.
    Full,
    /// The hub did not answer.
    Busy,
    /// Send the person to the provider for a fresh sign-in.
    Go {
        account: AccountId,
        provider: ProviderId,
    },
}

/// How a fresh act ended after the sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OldSpaceAnswer {
    /// Started over, or the old space is deleted.
    Done,
    /// The person signed in as another identity.
    OtherAccount,
    /// The provider did not sign the person in again just now.
    NotFresh,
    /// Start over only: the quota leaves less than the headroom.
    Full,
    /// Something could not be written or deleted.
    Failed,
}

/// The fresh sign-in of a Start over or a Delete old cloud space came back.
pub(crate) struct OldSpaceConfirm {
    pub(crate) act: FreshAct,
    pub(crate) account: AccountId,
    pub(crate) provider: ProviderId,
    pub(crate) source: IpAddr,
    pub(crate) who: Who,
    pub(crate) reply: Sender<OldSpaceAnswer>,
}

impl AccountsTask {
    /// The start of `act`: a browser session, the typed display name, something to act on and,
    /// for Start over, the headroom.
    pub(crate) fn old_space_start(
        &mut self,
        act: FreshAct,
        token: &SessionToken,
        typed: &str,
    ) -> OldSpaceStart {
        let Some((info, account)) = self.me(token, SessionKind::Browser) else {
            return OldSpaceStart::SignedOut;
        };
        if typed != info.display_name {
            return OldSpaceStart::Name;
        }
        let Some(usage) = self.usage(account) else {
            return OldSpaceStart::Busy;
        };
        let nothing = match act {
            FreshAct::StartOver => {
                usage.rooms == 0 && usage.backups.is_empty() && usage.old.is_none()
            }
            FreshAct::DeleteOld => usage.old.is_none(),
        };
        if nothing {
            return OldSpaceStart::None;
        }
        if act == FreshAct::StartOver && self.full(account, &usage) {
            return OldSpaceStart::Full;
        }
        OldSpaceStart::Go {
            account,
            provider: info.provider,
        }
    }

    /// The fresh sign-in came back: act only when it is fresh and the account's own identity.
    pub(crate) fn old_space_confirmed(&mut self, confirm: OldSpaceConfirm) {
        let answer = self.old_space_act(&confirm);
        let _ = confirm.reply.send(answer);
    }

    fn old_space_act(&mut self, confirm: &OldSpaceConfirm) -> OldSpaceAnswer {
        let id = confirm.account;
        let reason = match self.fresh_refusal(id, confirm.who.clone()) {
            Fresh::Disabled => return OldSpaceAnswer::Failed,
            Fresh::Confirmed => None,
            Fresh::Refused(reason) => Some(reason),
        };
        if let Some(reason) = reason {
            self.audit(&Event::FreshSigninRefused {
                act: confirm.act,
                account: id,
                provider: confirm.provider.clone(),
                source: confirm.source,
                reason,
            });
            return match reason {
                DeleteRefusal::NotFresh => OldSpaceAnswer::NotFresh,
                DeleteRefusal::OtherAccount => OldSpaceAnswer::OtherAccount,
            };
        }
        match confirm.act {
            FreshAct::StartOver => self.start_over(id),
            FreshAct::DeleteOld => self.delete_old_space(id),
        }
    }

    /// Start over's steps 1 (the headroom) to 3.
    fn start_over(&mut self, id: AccountId) -> OldSpaceAnswer {
        let Some(usage) = self.usage(id) else {
            return OldSpaceAnswer::Failed;
        };
        if self.full(id, &usage) {
            return OldSpaceAnswer::Full;
        }
        let (reply, answer) = oneshot::channel();
        let asked = ToHub::OldSpace(OldSpaceAsk::StartOver { account: id, reply });
        if self.hub.send(asked).is_err() {
            return OldSpaceAnswer::Failed;
        }
        match answer.blocking_recv() {
            Ok(Some(_)) => OldSpaceAnswer::Done,
            _ => OldSpaceAnswer::Failed,
        }
    }

    /// Delete old cloud space's steps 1 to 5.
    fn delete_old_space(&mut self, id: AccountId) -> OldSpaceAnswer {
        let (reply, answer) = oneshot::channel();
        let asked = ToHub::OldSpace(OldSpaceAsk::Rooms { account: id, reply });
        if self.hub.send(asked).is_err() {
            return OldSpaceAnswer::Failed;
        }
        let Ok(OldSpaceRooms { rooms, backups }) = answer.blocking_recv() else {
            return OldSpaceAnswer::Failed;
        };
        if rooms.is_empty() && backups == 0 {
            return OldSpaceAnswer::Done;
        }
        let event = Event::OldSpaceDeleted {
            account: id,
            rooms: rooms.len() as u64,
            backups,
        };
        if !self.audit(&event) {
            return OldSpaceAnswer::Failed;
        }
        let mut failed = false;
        for room in rooms {
            match self.delete_room(room) {
                Some(Reply::Deleted { .. } | Reply::Error(ErrorWord::UnknownRoom)) => {}
                _ => failed = true,
            }
        }
        let (reply, answer) = oneshot::channel();
        let asked = ToHub::OldSpace(OldSpaceAsk::DeleteBackups { account: id, reply });
        let deleted = self.hub.send(asked).is_ok() && matches!(answer.blocking_recv(), Ok(Some(_)));
        if failed || !deleted {
            OldSpaceAnswer::Failed
        } else {
            OldSpaceAnswer::Done
        }
    }

    /// What the hub holds for `account`; `None` when it is gone.
    fn usage(&self, account: AccountId) -> Option<AccountUsage> {
        let (reply, answer) = oneshot::channel();
        self.hub.send(ToHub::AccountUsage { account, reply }).ok()?;
        answer.blocking_recv().ok()
    }

    /// Whether the account's quota leaves less than the headroom for a Start over.
    fn full(&self, account: AccountId, usage: &AccountUsage) -> bool {
        let quota = self.file.accounts.get(&account).and_then(|a| a.quota);
        start_over_full(quota, Bytes(usage.bytes))
    }
}
