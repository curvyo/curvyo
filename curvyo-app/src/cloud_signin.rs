//! A desktop sign-in from the press to the stored bearer (ADR k68q note b3, criterion 40): the
//! PKCE verifier and `state` from the system's random source, the loopback listener, the system
//! browser, the redeem and the key store. What the web view may learn is [`Progress`]: words, a
//! reference or a wait, and, only when no browser opened, the start address, which holds the app's
//! `state` (it guards the listener against other pages, not against this page). Never the code, the
//! verifier or the bearer.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use curvyo_account_core::app_signin::{Landing, Loopback, StartQuery, s256};
use curvyo_account_core::{ProviderId, Secret};
use curvyo_storage_io::{AccessToken, CloudTransport, fresh_entropy, save_session};
use curvyo_ui_core::account_app_text::{
    Ended, loopback_outcome, loopback_page, loopback_signed_in, outcome_sentence,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::cloud_account::KeyOpener;
use crate::cloud_signin_listener::{End, bind};

/// How long a sign-in waits for the browser: the life of the server's transaction (ADR k68q
/// decision 8 item 2).
pub(crate) const WAIT_LIMIT: Duration = Duration::from_secs(600);
/// The most a redeem takes.
const REDEEM_TIMEOUT: Duration = Duration::from_secs(10);

/// How a sign-in ended, as the web view reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Word {
    /// Signed in; the bearer is in the key store.
    Ok,
    /// The cloud refused (policy); `reference` names the line.
    Refused,
    /// The provider could not be reached.
    Unreachable,
    /// Too many attempts; `wait` seconds.
    Throttled,
    /// Anything else: did not complete.
    Incomplete,
    /// The cloud did not answer before the browser opened.
    NotConnected,
    /// This computer has no key store to keep a sign-in.
    NoKeyStore,
}

/// What the web view reads while a sign-in runs and after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Progress {
    /// None runs and none ended since the last read (also after Cancel).
    Idle,
    /// The browser has the sign-in; `address` is the start address when no browser could be
    /// opened (it holds the port, the challenge and the `state`; the verifier is not in it).
    Waiting { address: Option<String> },
    /// It ended.
    Done {
        word: Word,
        provider: String,
        reference: String,
        wait: u64,
    },
}

impl Progress {
    pub(crate) fn done(word: Word, provider: &str) -> Self {
        Self::Done {
            word,
            provider: provider.to_owned(),
            reference: String::new(),
            wait: 0,
        }
    }
}

/// What the host holds that a sign-in uses.
pub(crate) struct Ctx {
    pub(crate) transport: Arc<dyn CloudTransport>,
    pub(crate) keys: KeyOpener,
    /// The origins whose sign-in ended; a new one clears its origin.
    pub(crate) ended: Arc<Mutex<HashSet<String>>>,
    pub(crate) limit: Duration,
}

/// Which sign-in: the cloud's API origin, its address as shown, the provider and its name.
pub(crate) struct Plan {
    pub(crate) origin: String,
    pub(crate) shown: String,
    pub(crate) provider: ProviderId,
    pub(crate) provider_name: String,
}

/// What the host does at the edges of the flow.
pub(crate) struct Hooks {
    /// Opens the address in the system browser; whether it could.
    pub(crate) open: Box<dyn Fn(&str) -> bool + Send>,
    /// A sign-in was answered: bring the window back.
    pub(crate) back: Box<dyn Fn() + Send>,
}

/// A running sign-in.
pub(crate) struct Active {
    cancel: Arc<AtomicBool>,
    progress: Arc<Mutex<Progress>>,
    thread: Option<JoinHandle<()>>,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Active {
    /// What the sign-in is at now.
    pub(crate) fn progress(&self) -> Progress {
        locked(&self.progress).clone()
    }

    /// Whether the browser is still being waited for.
    pub(crate) fn waiting(&self) -> bool {
        matches!(*locked(&self.progress), Progress::Waiting { .. })
    }

    /// Cancel: the listener closes and nothing is kept.
    pub(crate) fn cancel(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let mut progress = locked(&self.progress);
        if matches!(*progress, Progress::Waiting { .. }) {
            *progress = Progress::Idle;
        }
    }
}

/// Starts a sign-in: listens, opens the browser, and settles on its own thread. `Err` is the
/// ending of one that never began.
pub(crate) fn start(ctx: Ctx, plan: Plan, hooks: Hooks) -> Result<Active, Word> {
    let entropy = fresh_entropy().map_err(|_| Word::Incomplete)?;
    let mut state = [0_u8; 32];
    state.copy_from_slice(&entropy[32..]);
    let mut seed = [0_u8; 32];
    seed.copy_from_slice(&entropy[..32]);
    let verifier = Zeroizing::new(Secret(seed).to_text());
    let bound = bind().map_err(|_| Word::Incomplete)?;
    let query = StartQuery {
        provider: plan.provider.clone(),
        port: bound.port(),
        state,
        challenge: s256(&verifier),
    }
    .to_query();
    let address = format!("{}/api/oidc/start?{query}", plan.origin);
    let opened = (hooks.open)(&address);
    let progress = Arc::new(Mutex::new(Progress::Waiting {
        address: (!opened).then_some(address),
    }));
    let cancel = Arc::new(AtomicBool::new(false));
    let (shared, flag) = (Arc::clone(&progress), Arc::clone(&cancel));
    let thread = std::thread::spawn(move || {
        let mut settled = None;
        let end = bound.run(&state, &flag, ctx.limit, |landing| {
            let (done, page) = settle(&ctx, &plan, &verifier, &flag, landing);
            settled = Some(done);
            page
        });
        let mut now = locked(&shared);
        match (end, settled) {
            (End::Answered, Some(done)) => {
                *now = done;
                drop(now);
                (hooks.back)();
            }
            (End::TimedOut, _) => *now = Progress::done(Word::Incomplete, plan.provider.as_str()),
            _ => *now = Progress::Idle,
        }
    });
    Ok(Active {
        cancel,
        progress,
        thread: Some(thread),
    })
}

/// What the browser's return means: the ending for the web view and the page for the browser.
fn settle(
    ctx: &Ctx,
    plan: &Plan,
    verifier: &str,
    cancelled: &AtomicBool,
    back: Loopback,
) -> (Progress, String) {
    let provider = if back.provider.is_empty() {
        plan.provider.as_str().to_owned()
    } else {
        back.provider
    };
    let (word, reference, wait) = match back.landing {
        Landing::Ok(code) => match redeem(ctx, plan, &code, verifier, cancelled) {
            Ok(()) => {
                let page = loopback_page(&loopback_signed_in(&plan.shown));
                return (Progress::done(Word::Ok, &provider), page);
            }
            Err((word, wait)) => (word, String::new(), wait),
        },
        Landing::Refused(reference) => (Word::Refused, reference.to_string(), 0),
        Landing::Unreachable => (Word::Unreachable, String::new(), 0),
        Landing::Throttled(wait) => (Word::Throttled, String::new(), wait),
        Landing::Incomplete => (Word::Incomplete, String::new(), 0),
    };
    let ended = match word {
        Word::Refused => Ended::Refused(&reference),
        Word::Unreachable => Ended::Unreachable(&plan.provider_name),
        Word::Throttled => Ended::Throttled(wait),
        _ => Ended::Incomplete,
    };
    let page = loopback_page(&loopback_outcome(&outcome_sentence(ended)));
    let done = Progress::Done {
        word,
        provider,
        reference,
        wait,
    };
    (done, page)
}

/// The wait a throttled redeem names when it names none.
const WAIT_DEFAULT: u64 = 60;

/// The redeem answer's two fields; the token is wiped once it is an `AccessToken`.
#[derive(Deserialize, Default)]
struct Redeemed {
    token: Option<String>,
    wait: Option<u64>,
}

/// Redeems the code with the verifier and keeps the bearer in the key store, unless Cancel came
/// first; `Err` is how that ended and the wait it named.
fn redeem(
    ctx: &Ctx,
    plan: &Plan,
    code: &Secret,
    verifier: &str,
    cancelled: &AtomicBool,
) -> Result<(), (Word, u64)> {
    let body = Zeroizing::new(
        serde_json::json!({"code": code.to_text(), "verifier": verifier}).to_string(),
    );
    let url = format!("{}/api/oidc/redeem", plan.origin);
    let reply = ctx
        .transport
        .post_json(&url, &body, None, REDEEM_TIMEOUT)
        .map_err(|_| (Word::Incomplete, 0))?;
    let status = reply.status;
    let bytes = Zeroizing::new(reply.body);
    let answer: Redeemed = serde_json::from_slice(&bytes).unwrap_or_default();
    let token = answer.token.map(Zeroizing::new);
    match status {
        200 => {}
        429 => return Err((Word::Throttled, answer.wait.unwrap_or(WAIT_DEFAULT))),
        _ => return Err((Word::Incomplete, 0)),
    }
    let token = token
        .and_then(|text| AccessToken::parse(&text).ok())
        .ok_or((Word::Incomplete, 0))?;
    // A Cancel that came during the redeem keeps nothing.
    if cancelled.load(Ordering::SeqCst) {
        return Err((Word::Incomplete, 0));
    }
    let store = (ctx.keys)().map_err(|_| (Word::NoKeyStore, 0))?;
    save_session(&store, &plan.origin, &token).map_err(|_| (Word::NoKeyStore, 0))?;
    locked(&ctx.ended).remove(&plan.origin);
    Ok(())
}
