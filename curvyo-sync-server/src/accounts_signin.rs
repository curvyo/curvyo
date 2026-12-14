//! The accounts task's handling of the messages of sign-in (ADR k68q note 2026-12-14 decisions 1, 3,
//! 4, 5 and 9): the starts, the callbacks, a verified token, `/api/me` and sign-out.
//!
//! Every change that is also an audited event appends its audit line first and changes nothing
//! when that fails; a change is built on a copy and put in force only after its files are written.

use std::net::IpAddr;

use curvyo_account_core::audit::{self, Event, Failure, Limit};
use curvyo_account_core::claims::{self, Claims, Filters};
use curvyo_account_core::refused::Reason;
use curvyo_account_core::signin::{self, Decision};
use curvyo_account_core::throttle::{Gate, Start};
use curvyo_account_core::transaction::Transaction;
use curvyo_account_core::{
    Account, AccountId, ProviderId, Reference, Secret, Session, SessionToken, Source, TokenHash,
    TransactionId, UnixTime,
};
use tokio::sync::oneshot::Sender;

use crate::accounts_store;
use crate::accounts_task::AccountsTask;
use crate::clock;
use crate::entropy;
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
    /// Who a session cookie names.
    Me {
        token: SessionToken,
        reply: Sender<Option<MeInfo>>,
    },
    /// Sign out of one session or of all of the account's.
    SignOut {
        token: SessionToken,
        everywhere: bool,
        source: IpAddr,
        reply: Sender<bool>,
    },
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
    /// The source is blocked: refuse it, wait this many seconds.
    Blocked(u64),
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
}

/// What the policy decided for a verified sign-in.
struct Chosen {
    id: AccountId,
    created: bool,
    named: bool,
    identity: claims::Identity,
}

/// The answer to a verified sign-in.
pub(crate) enum SignInAnswer {
    /// Signed in: the session's token, for the cookie.
    Signed(SessionToken),
    /// Refused by policy; the person is given this reference.
    Refused(Reference),
    /// Nothing was stored or the draw of randomness failed: try again.
    Incomplete,
}

/// What `/api/me` shows of a session.
pub(crate) struct MeInfo {
    pub(crate) display_name: String,
    pub(crate) provider: ProviderId,
    pub(crate) admin: bool,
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
            Message::Me { token, reply } => {
                let _ = reply.send(self.me(&token));
            }
            Message::SignOut {
                token,
                everywhere,
                source,
                reply,
            } => {
                let _ = reply.send(self.sign_out(&token, everywhere, source));
            }
        }
    }

    /// Appends the audit line of `event`; a failure is logged and reported.
    fn audit(&self, event: &Event) -> bool {
        let line = audit::line(clock::now(), event);
        match accounts_store::append_audit(&self.setup.data, &line) {
            Ok(()) => true,
            Err(e) => {
                self.log
                    .line(&format!("the audit log could not be written: {e}"));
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
                    self.log.line(
                        "sign-in attempts limited for one address; its failures are in \
                         accounts/audit.log",
                    );
                }
                StartAnswer::Wait(wait.0)
            }
        }
    }

    fn callback(&mut self, source: IpAddr, id: Option<&TransactionId>) -> CallbackAnswer {
        let now = clock::now();
        if let Gate::Blocked { wait, first } = self.throttle.gate(source_of(source), now) {
            if first {
                self.audit(&Event::SigninThrottled {
                    source,
                    reason: Limit::Callbacks,
                });
                self.log.line(
                    "sign-in attempts limited for one address; its failures are in \
                     accounts/audit.log",
                );
            }
            return CallbackAnswer::Blocked(wait.0);
        }
        if let Some(transaction) = id.and_then(|id| self.transactions.take(id, now)) {
            return CallbackAnswer::Taken(Box::new(transaction));
        }
        self.failed(source, None, Failure::NoTransaction, true);
        CallbackAnswer::NoTransaction
    }

    fn failed(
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

    /// The policy's decision for a verified sign-in: the account, whether it is new, whether an
    /// `[[admin]]` entry names the person; or the answer that ends the sign-in (a refusal).
    fn choose(&mut self, sign_in: &SignIn) -> Result<Chosen, SignInAnswer> {
        let SignIn {
            provider,
            issuer,
            filters,
            claims,
            source,
            ..
        } = sign_in;
        let provider = provider.clone();
        let identity = match claims::identity(claims, filters) {
            Ok(identity) => identity,
            Err(reason) => {
                let name =
                    claims::display_name(claims.preferred_username.as_deref(), &claims.subject);
                return Err(self.refuse(provider, name, claims.subject.clone(), reason, *source));
            }
        };
        let named = self
            .setup
            .admins
            .names(&provider, &identity.subject, &identity.groups);
        let decision = signin::decide(
            &self.file.accounts,
            issuer,
            &identity.subject,
            named,
            self.file.settings.create_on_first_login,
        );
        let (id, created) = match decision {
            Decision::Refuse(reason) => {
                let (name, subject) = (identity.display_name, identity.subject);
                return Err(self.refuse(provider, name, subject, reason, *source));
            }
            Decision::Existing(id) => (id, false),
            Decision::Create => match entropy::bytes::<16>() {
                Some(bytes) => (AccountId(bytes), true),
                None => return Err(SignInAnswer::Incomplete),
            },
        };
        Ok(Chosen {
            id,
            created,
            named,
            identity,
        })
    }

    /// A verified sign-in: the decision, then its writes (audit, accounts, sessions).
    fn verified(&mut self, sign_in: SignIn) -> SignInAnswer {
        let now = clock::now();
        let chosen = match self.choose(&sign_in) {
            Ok(chosen) => chosen,
            Err(answer) => return answer,
        };
        let SignIn {
            provider,
            issuer,
            source,
            replaces,
            ..
        } = sign_in;
        let Some(token) = entropy::bytes::<32>().map(Secret) else {
            return SignInAnswer::Incomplete;
        };
        let Chosen {
            id,
            created,
            named,
            identity,
        } = chosen;
        let account = created.then(|| Account {
            id,
            provider: provider.clone(),
            issuer,
            subject: identity.subject,
            display_name: identity.display_name,
            created: now.day(),
            last_sign_in: now.day(),
        });
        let session = Session::new(token.hash(), id, now, named);
        if self.store_sign_in(
            account.as_ref(),
            (session, replaces),
            &provider,
            source,
            now,
        ) {
            SignInAnswer::Signed(token)
        } else {
            self.audit(&Event::SigninFailed {
                provider: Some(provider),
                source,
                reason: Failure::Store,
            });
            SignInAnswer::Incomplete
        }
    }

    /// Writes a sign-in in the order of the data format: audit lines, accounts, sessions; the
    /// state in memory changes only when all three went through.
    fn store_sign_in(
        &mut self,
        account: Option<&Account>,
        (session, replaces): (Session, Option<TokenHash>),
        provider: &ProviderId,
        source: IpAddr,
        now: UnixTime,
    ) -> bool {
        let id = session.account;
        let mut accounts = self.file.accounts.clone();
        if let Some(new) = account {
            if accounts.insert(new.clone()).is_err() {
                return false;
            }
        } else {
            accounts.signed_in(&id, now.day());
        }
        let mut sessions = self.sessions.clone();
        sessions.drop_ended(now);
        // The browser's earlier session ends with the new one (one browser, one session).
        if let Some(old) = replaces {
            sessions.remove(&old);
        }
        sessions.insert(session, now);
        let mut events = Vec::new();
        if account.is_some() {
            events.push(Event::AccountCreated {
                account: id,
                provider: provider.clone(),
                source,
            });
        }
        events.push(Event::Signin {
            account: id,
            provider: provider.clone(),
            source,
        });
        if !events.iter().all(|event| self.audit(event)) {
            return false;
        }
        let file = curvyo_account_core::AccountsFile {
            settings: self.file.settings,
            accounts,
        };
        let saved = accounts_store::save_file(&self.setup.data, &file)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                accounts_store::save_sessions(&self.setup.data, &sessions)
                    .map_err(|e| e.to_string())
            });
        if let Err(e) = saved {
            self.log
                .line(&format!("a sign-in could not be stored: {e}"));
            return false;
        }
        self.file = file;
        self.sessions = sessions;
        true
    }

    /// Lists a refused sign-in under a fresh reference and audits it.
    fn refuse(
        &mut self,
        provider: ProviderId,
        display_name: String,
        subject: String,
        reason: Reason,
        source: IpAddr,
    ) -> SignInAnswer {
        let mut draw = || entropy::bytes::<3>().unwrap_or_default();
        let reference = self.refused.record(
            clock::now(),
            (provider.clone(), display_name, subject),
            reason,
            &mut draw,
        );
        self.audit(&Event::SigninRefused {
            provider,
            source,
            reason,
            reference,
        });
        SignInAnswer::Refused(reference)
    }

    fn me(&mut self, token: &SessionToken) -> Option<MeInfo> {
        let now = clock::now();
        let hash = token.hash();
        let (account, admin) = {
            let session = self.sessions.live(&hash, now)?;
            (session.account, session.admin(now, self.started))
        };
        let account = self.file.accounts.get(&account)?;
        let info = MeInfo {
            display_name: account.display_name.clone(),
            provider: account.provider.clone(),
            admin,
        };
        let moved = self
            .sessions
            .get_mut(&hash)
            .is_some_and(|session| session.touch(now));
        if moved {
            // The file never keeps what has ended (security document, `sessions.json`).
            self.sessions.drop_ended(now);
        }
        if moved && let Err(e) = accounts_store::save_sessions(&self.setup.data, &self.sessions) {
            self.log
                .line(&format!("the sessions file could not be written: {e}"));
        }
        Some(info)
    }

    /// Ends one session, or all of its account's; `false` when it could not be recorded. A
    /// token that names no live session ends nothing and is not an error.
    fn sign_out(&mut self, token: &SessionToken, everywhere: bool, source: IpAddr) -> bool {
        let now = clock::now();
        let hash = token.hash();
        let Some(account) = self.sessions.live(&hash, now).map(|s| s.account) else {
            return true;
        };
        let event = if everywhere {
            Event::SignoutEverywhere { account, source }
        } else {
            Event::Signout { account, source }
        };
        if !self.audit(&event) {
            return false;
        }
        let mut sessions = self.sessions.clone();
        if everywhere {
            sessions.remove_account(&account);
        } else {
            sessions.remove(&hash);
        }
        sessions.drop_ended(now);
        if let Err(e) = accounts_store::save_sessions(&self.setup.data, &sessions) {
            self.log
                .line(&format!("the sessions file could not be written: {e}"));
            return false;
        }
        self.sessions = sessions;
        true
    }
}
