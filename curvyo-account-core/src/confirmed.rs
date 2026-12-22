//! The fresh acts a browser session has confirmed and not used yet (ADR k68q note 2026-12-22).

use std::collections::BTreeMap;

use crate::audit::FreshAct;
use crate::ids::TokenHash;
use crate::time::{Seconds, UnixTime};

/// How long a confirmed act waits for the page that asks for it.
pub const CONFIRMED_LIFETIME: Seconds = Seconds(300);

/// What each session confirmed last, named by the digest of its token: at most one act per
/// session, in memory only.
#[derive(Debug, Default)]
pub struct Confirmations {
    by_session: BTreeMap<TokenHash, (FreshAct, UnixTime)>,
}

impl Confirmations {
    /// Notes that `session` confirmed `act` at `now`, in place of what it confirmed before, and
    /// drops the expired ones of every session.
    pub fn insert(&mut self, session: TokenHash, act: FreshAct, now: UnixTime) {
        self.by_session.retain(|_, (_, at)| live(*at, now));
        self.by_session.insert(session, (act, now));
    }

    /// Whether `session` confirmed `act` within [`CONFIRMED_LIFETIME`]; a confirmation that is
    /// given is used up. Another act's stays for that act.
    pub fn take(&mut self, session: &TokenHash, act: FreshAct, now: UnixTime) -> bool {
        match self.by_session.get(session) {
            Some((confirmed, at)) if *confirmed == act => {
                let given = live(*at, now);
                self.by_session.remove(session);
                given
            }
            _ => false,
        }
    }
}

fn live(at: UnixTime, now: UnixTime) -> bool {
    now.since(at) < CONFIRMED_LIFETIME
}
