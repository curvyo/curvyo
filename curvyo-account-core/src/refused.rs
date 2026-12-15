//! The refused sign-ins in memory: why one was refused and the short list the operator reads.

use std::collections::VecDeque;

use crate::ids::{ProviderId, Reference};
use crate::time::{Seconds, UnixTime};

/// How many refusals the list keeps.
pub const REFUSED_KEPT: usize = 20;
/// How long a refusal stays listed.
pub const REFUSED_WINDOW: Seconds = Seconds(86_400);
/// How often a clash with a listed reference is redrawn before the draw is taken as it is.
const DRAWS_MAX: usize = 64;

/// Why a sign-in was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The identity has no account and none is created for it.
    NoAccount,
    /// The e-mail is not a verified one of the provider's domain.
    EmailDomain,
    /// The identity is not in the provider's allowed group.
    Group,
    /// The cloud holds as many accounts as it may.
    Full,
    /// The account of the identity is disabled (or being deleted): ask the cloud's admin.
    Disabled,
}

impl Reason {
    /// The word of the audit log and the admin socket.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::NoAccount => "no-account",
            Self::EmailDomain => "email-domain",
            Self::Group => "group",
            Self::Full => "full",
            Self::Disabled => "disabled",
        }
    }

    /// The reason of a word.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        [
            Self::NoAccount,
            Self::EmailDomain,
            Self::Group,
            Self::Full,
            Self::Disabled,
        ]
        .into_iter()
        .find(|r| r.word() == word)
    }
}

/// One refused sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// When.
    pub time: UnixTime,
    /// With which provider.
    pub provider: ProviderId,
    /// The 4 characters the person was shown.
    pub reference: Reference,
    /// Why.
    pub reason: Reason,
    /// The display name the identity would have had.
    pub display_name: String,
    /// The provider's `sub`, which the operator copies into an `[[admin]]` entry.
    pub subject: String,
}

/// The last [`REFUSED_KEPT`] refusals of the last [`REFUSED_WINDOW`], newest last.
#[derive(Debug, Default)]
pub struct RefusedList {
    entries: VecDeque<Refusal>,
}

impl RefusedList {
    /// Lists a refusal and returns its reference, drawn from `draw` (3 random bytes) and redrawn
    /// on a clash with a listed one. A reference is a handle, never derived from a claim.
    pub fn record(
        &mut self,
        time: UnixTime,
        who: (ProviderId, String, String),
        reason: Reason,
        draw: &mut dyn FnMut() -> [u8; 3],
    ) -> Reference {
        self.expire(time);
        let mut reference = Reference::from_entropy(draw());
        for _ in 0..DRAWS_MAX {
            if !self.entries.iter().any(|e| e.reference == reference) {
                break;
            }
            reference = Reference::from_entropy(draw());
        }
        let (provider, display_name, subject) = who;
        self.entries.push_back(Refusal {
            time,
            provider,
            reference,
            reason,
            display_name,
            subject,
        });
        while self.entries.len() > REFUSED_KEPT {
            self.entries.pop_front();
        }
        reference
    }

    /// The refusals of the last 24 hours, newest first.
    #[must_use]
    pub fn list(&self, now: UnixTime) -> Vec<&Refusal> {
        self.entries
            .iter()
            .rev()
            .filter(|e| now.since(e.time) < REFUSED_WINDOW)
            .collect()
    }

    /// The listed refusal with `reference` (one of the last 24 hours); the newest, should a draw
    /// have clashed more than 64 times.
    #[must_use]
    pub fn find(&self, reference: &Reference, now: UnixTime) -> Option<&Refusal> {
        self.entries
            .iter()
            .rev()
            .find(|e| e.reference == *reference && now.since(e.time) < REFUSED_WINDOW)
    }

    /// Removes every refusal of the identity (`provider`, `subject`): once the identity has an
    /// account, the list holds nothing to allow for it. How many went.
    pub fn remove_identity(&mut self, provider: &ProviderId, subject: &str) -> usize {
        let before = self.entries.len();
        self.entries
            .retain(|e| !(e.provider == *provider && e.subject == subject));
        before - self.entries.len()
    }

    fn expire(&mut self, now: UnixTime) {
        self.entries.retain(|e| now.since(e.time) < REFUSED_WINDOW);
    }
}
