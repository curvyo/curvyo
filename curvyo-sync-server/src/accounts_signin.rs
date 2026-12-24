//! The accounts task's handling of the messages of sign-in (ADR k68q note 2026-12-14 decisions 1, 3,
//! 4, 5 and 9): the messages of the sign-in routes, the starts, the callbacks and the throttle.
//!
//! Every change that is also an audited event appends its audit line first and changes nothing
//! when that fails; a change is built on a copy and put in force only after its files are written.

use std::net::IpAddr;

use curvyo_account_core::audit::{self, Event, Failure, FreshAct, Limit};
use curvyo_account_core::claims::{Claims, Filters};
use curvyo_account_core::throttle::{Gate, Start};
use curvyo_account_core::transaction::{Intent, Transaction};
use curvyo_account_core::{
    AccountId, AdminState, ProviderId, Reference, Secret, SessionKind, SessionToken, Source,
    TokenHash, TransactionId, UnixTime,
};
use tokio::sync::oneshot::Sender;

use crate::accounts_app::Redeem;
use crate::accounts_delete::{Confirm, DeleteStart};
use crate::accounts_old_space::{OldSpaceConfirm, OldSpaceStart};
use crate::accounts_sessions::{Revoke, SessionRow};
use crate::accounts_store;
use crate::accounts_task::AccountsTask;
use crate::clock;
use crate::forwarded::source_bytes;

/// What the sign-in routes ask of the accounts task; the answer goes back on `reply`.
pub(crate) enum Message {
    /// A sign-in start of `source`.
    Start {
        source: IpAddr,
        reply: Sender<StartAnswer>,
    },
    /// A transaction that was started, to be kept.
    Begin {
        id: TransactionId,
        transaction: Box<Transaction>,
        reply: Sender<bool>,
    },
    /// A callback arrived: the gate of the throttle, then the transaction of the cookie.
    Callback {
        source: IpAddr,
        id: Option<TransactionId>,
        reply: Sender<CallbackAnswer>,
    },
    /// A callback ended without a sign-in; `counted` failures go to the throttle.
    Failed {
        source: IpAddr,
        provider: Option<ProviderId>,
        reason: Failure,
        counted: bool,
        reply: Sender<()>,
    },
    /// A verified ID token's claims.
    Verified {
        sign_in: Box<SignIn>,
        reply: Sender<SignInAnswer>,
    },
    /// Who a session token of this channel names.
    Me {
        token: SessionToken,
        kind: SessionKind,
        reply: Sender<Option<MeInfo>>,
    },
    /// A person asks to delete their own account: a live session and the typed name.
    DeleteStart {
        token: SessionToken,
        name: String,
        reply: Sender<DeleteStart>,
    },
    /// The fresh sign-in of a deletion came back.
    DeleteConfirm(Confirm),
    /// A person asks to start over, to delete the old cloud space or to start in this browser: a
    /// browser session and, for the first two, the typed name.
    OldSpaceStart {
        act: FreshAct,
        token: SessionToken,
        name: Option<String>,
        reply: Sender<OldSpaceStart>,
    },
    /// The fresh sign-in of one of these acts came back.
    OldSpaceConfirm(OldSpaceConfirm),
    /// A page asks whether its browser session confirmed `act`: `true` once, `None` without a live
    /// session of an enabled account (`POST /api/account/confirmed`).
    Confirmed {
        act: FreshAct,
        token: SessionToken,
        reply: Sender<Option<bool>>,
    },
    /// The enabled account a live session token of this channel names (`POST /api/ticket`,
    /// `GET /api/account`).
    Session {
        token: SessionToken,
        kind: SessionKind,
        reply: Sender<Option<AccountId>>,
    },
    /// Sign out of one session or of all of the account's.
    SignOut {
        token: SessionToken,
        kind: SessionKind,
        everywhere: bool,
        source: IpAddr,
        reply: Sender<bool>,
    },
    /// A desktop redeems a one-time code (`POST /api/oidc/redeem`).
    Redeem(Redeem),
    /// The caller's sessions (`GET /api/sessions`).
    Sessions {
        token: SessionToken,
        kind: SessionKind,
        reply: Sender<Option<Vec<SessionRow>>>,
    },
    /// The caller ends one of its account's sessions (`POST /api/sessions/revoke`).
    Revoke(Revoke),
}

/// The answer to a start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartAnswer {
    /// Go ahead.
    Go,
    /// Too many starts: wait this many seconds.
    Wait(u64),
}

/// The answer to a callback's arrival.
pub(crate) enum CallbackAnswer {
    /// The source is blocked: refuse it, wait this many seconds; what the sign-in was for, when
    /// its transaction is still there.
    Blocked(u64, Intent),
    /// The cookie names no live transaction.
    NoTransaction,
    /// The transaction, which is used up now.
    Taken(Box<Transaction>),
}

/// A verified ID token and where it came from.
pub(crate) struct SignIn {
    pub(crate) provider: ProviderId,
    pub(crate) issuer: String,
    pub(crate) filters: Filters,
    pub(crate) claims: Claims,
    pub(crate) source: IpAddr,
    /// The session the browser held at the start; it ends when the new one is stored.
    pub(crate) replaces: Option<TokenHash>,
    /// The S256 challenge of a desktop's sign-in: a one-time code is issued instead of a session.
    pub(crate) app: Option<[u8; 32]>,
}

/// The answer to a verified sign-in.
pub(crate) enum SignInAnswer {
    /// Signed in: the session's token, for the cookie.
    Signed(SessionToken),
    /// Signed in for a desktop: the one-time code.
    Code(Secret),
    /// Refused by policy; the person is given this reference.
    Refused(Reference),
    /// Nothing was stored or the draw of randomness failed: try again.
    Incomplete,
}

/// What `/api/me` shows of a session.
pub(crate) struct MeInfo {
    pub(crate) display_name: String,
    pub(crate) provider: ProviderId,
    pub(crate) admin: AdminState,
}

fn source_of(address: IpAddr) -> Source {
    Source(source_bytes(address))
}

impl AccountsTask {
    /// Handles one sign-in message.
    pub(crate) fn sign_in_message(&mut self, message: Message) {
        // A closed reply channel is a request that gave up; what was decided stands.
        match message {
            Message::Start { source, reply } => {
                let _ = reply.send(self.start(source));
            }
            Message::Begin {
                id,
                transaction,
                reply,
            } => {
                let stored = self
                    .transactions
                    .insert(&id, *transaction, clock::now())
                    .is_ok();
                let _ = reply.send(stored);
            }
            Message::Callback { source, id, reply } => {
                let _ = reply.send(self.callback(source, id.as_ref()));
            }
            Message::Failed {
                source,
                provider,
                reason,
                counted,
                reply,
            } => {
                self.failed(source, provider, reason, counted);
                let _ = reply.send(());
            }
            Message::Verified { sign_in, reply } => {
                let _ = reply.send(self.verified(*sign_in));
            }
            Message::Me { token, kind, reply } => {
                let _ = reply.send(self.me(&token, kind).map(|(info, _)| info));
            }
            Message::DeleteStart { token, name, reply } => {
                let _ = reply.send(self.delete_start(&token, &name));
            }
            Message::DeleteConfirm(confirm) => self.delete_confirmed(confirm),
            Message::OldSpaceStart {
                act,
                token,
                name,
                reply,
            } => {
                let _ = reply.send(self.old_space_start(act, &token, name.as_deref()));
            }
            Message::OldSpaceConfirm(confirm) => self.old_space_confirmed(confirm),
            Message::Confirmed { act, token, reply } => {
                let signed_in = self.me(&token, SessionKind::Browser).is_some();
                let taken =
                    signed_in.then(|| self.confirmations.take(&token.hash(), act, clock::now()));
                let _ = reply.send(taken);
            }
            Message::Session { token, kind, reply } => {
                let _ = reply.send(self.me(&token, kind).map(|(_, account)| account));
            }
            Message::SignOut {
                token,
                kind,
                everywhere,
                source,
                reply,
            } => {
                let _ = reply.send(self.sign_out(&(token, kind), everywhere, source));
            }
            Message::Redeem(redeem) => self.redeem(redeem),
            Message::Sessions { token, kind, reply } => {
                let _ = reply.send(self.sessions_list(&token, kind));
            }
            Message::Revoke(revoke) => self.revoke(revoke),
        }
    }

    /// Appends the audit line of `event`; a failure is logged and reported.
    pub(crate) fn audit(&self, event: &Event) -> bool {
        self.setup.counters.audited(event);
        let line = audit::line(clock::now(), event);
        match accounts_store::append_audit(&self.setup.data, &line) {
            Ok(()) => true,
            Err(e) => {
                self.log.error(
                    "audit-write-failed",
                    &format!("the audit log could not be written: {e}"),
                );
                false
            }
        }
    }

    fn start(&mut self, source: IpAddr) -> StartAnswer {
        match self.throttle.start(source_of(source), clock::now()) {
            Start::Allowed => StartAnswer::Go,
            Start::Wait { wait, first } => {
                if first {
                    self.audit(&Event::SigninThrottled {
                        source,
                        reason: Limit::Starts,
                    });
                    self.log.warn(
                        "signin-limited",
                        "sign-in attempts limited for one address; its failures are in \
                         accounts/audit.log",
                    );
                }
                StartAnswer::Wait(wait.0)
            }
        }
    }

    /// Whether `source` is blocked by the callback gate: the wait in seconds. The first refusal of
    /// a block is audited and logged.
    pub(crate) fn blocked(&mut self, source: IpAddr, now: UnixTime) -> Option<u64> {
        let Gate::Blocked { wait, first } = self.throttle.gate(source_of(source), now) else {
            return None;
        };
        if first {
            self.audit(&Event::SigninThrottled {
                source,
                reason: Limit::Callbacks,
            });
            self.log.warn(
                "signin-limited",
                "sign-in attempts limited for one address; its failures are in \
                 accounts/audit.log",
            );
        }
        Some(wait.0)
    }

    fn callback(&mut self, source: IpAddr, id: Option<&TransactionId>) -> CallbackAnswer {
        let now = clock::now();
        if let Some(wait) = self.blocked(source, now) {
            let intent = id.and_then(|id| self.transactions.intent(id, now));
            return CallbackAnswer::Blocked(wait, intent.unwrap_or(Intent::SignIn));
        }
        if let Some(transaction) = id.and_then(|id| self.transactions.take(id, now)) {
            return CallbackAnswer::Taken(Box::new(transaction));
        }
        self.failed(source, None, Failure::NoTransaction, true);
        CallbackAnswer::NoTransaction
    }

    pub(crate) fn failed(
        &mut self,
        source: IpAddr,
        provider: Option<ProviderId>,
        reason: Failure,
        counted: bool,
    ) {
        if counted {
            self.throttle.failed(source_of(source), clock::now());
        }
        self.audit(&Event::SigninFailed {
            provider,
            source,
            reason,
        });
    }
}
