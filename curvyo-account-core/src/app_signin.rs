//! The wire of a desktop sign-in, both ends: the start's query (built by the app, read by the
//! server), the PKCE challenge, and the loopback address (built by the server, read by the app).

use sha2::{Digest, Sha256};

use crate::ids::{ProviderId, Reference, Secret};

/// The path on `127.0.0.1` the browser is sent back to.
pub const LOOPBACK_PATH: &str = "/curvyo-signin";
/// The lowest port the app may listen on.
pub const PORT_MIN: u16 = 1024;

/// What a desktop's start asks for, read from the query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartQuery {
    /// The configured provider's id (the caller checks it is one).
    pub provider: ProviderId,
    /// The app's loopback port.
    pub port: u16,
    /// The app's own `state`, returned unchanged.
    pub state: [u8; 32],
    /// The S256 challenge of the app's verifier.
    pub challenge: [u8; 32],
}

/// The S256 challenge of a verifier: SHA-256 of the verifier's ASCII text (RFC 7636 section 4.2).
#[must_use]
pub fn s256(verifier_text: &str) -> [u8; 32] {
    Sha256::digest(verifier_text.as_bytes()).into()
}

impl StartQuery {
    /// The query the app opens the start address with: the four keys, every value from a fixed
    /// alphabet, so nothing is escaped.
    #[must_use]
    pub fn to_query(&self) -> String {
        format!(
            "provider={}&app={}&state={}&challenge={}",
            self.provider,
            self.port,
            Secret(self.state).to_text(),
            Secret(self.challenge).to_text()
        )
    }

    /// The four keys `provider`, `app`, `state` and `challenge`, each once, in any order, no other
    /// key and no `%` or `+` anywhere; `app` decimal without sign or leading zero from
    /// [`PORT_MIN`] up; `state` and `challenge` canonical 43-character base64url. `None` for
    /// anything else.
    #[must_use]
    pub fn parse(query: &str) -> Option<Self> {
        if query.contains(['%', '+']) {
            return None;
        }
        let (mut provider, mut app, mut state, mut challenge) = (None, None, None, None);
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=')?;
            let slot = match key {
                "provider" => &mut provider,
                "app" => &mut app,
                "state" => &mut state,
                "challenge" => &mut challenge,
                _ => return None,
            };
            if slot.replace(value).is_some() {
                return None;
            }
        }
        Some(Self {
            provider: ProviderId::new(provider?)?,
            port: port(app?)?,
            state: Secret::from_text(state?)?.0,
            challenge: Secret::from_text(challenge?)?.0,
        })
    }
}

fn port(text: &str) -> Option<u16> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let plain = !text.starts_with('0');
    let port: u16 = text.parse().ok().filter(|_| digits && plain)?;
    (port >= PORT_MIN).then_some(port)
}

/// How a desktop sign-in ended, as the browser is told on the loopback address.
#[derive(Debug, Clone, Copy)]
pub enum Outcome<'a> {
    /// Signed in: the one-time code.
    Ok(&'a Secret),
    /// Refused by policy: the reference the person is shown.
    Refused(Reference),
    /// The provider could not be reached.
    Unreachable,
    /// Too many attempts: wait this many seconds.
    Throttled(u64),
    /// The sign-in did not complete.
    Incomplete,
}

/// The address the browser is sent back to: always the literal `127.0.0.1` (RFC 8252 section 7.3),
/// built from the port alone, with only our own words, the app's `state`, the provider's id (empty
/// when not known), a reference, a number and the code.
#[must_use]
pub fn loopback_location(
    port: u16,
    state: &[u8; 32],
    provider: &str,
    outcome: &Outcome<'_>,
) -> String {
    let (word, extra) = match outcome {
        Outcome::Ok(code) => ("ok", format!("&code={}", code.to_text())),
        Outcome::Refused(reference) => ("refused", format!("&ref={reference}")),
        Outcome::Unreachable => ("unreachable", String::new()),
        Outcome::Throttled(wait) => ("throttled", format!("&wait={wait}")),
        Outcome::Incomplete => ("incomplete", String::new()),
    };
    format!(
        "http://127.0.0.1:{port}{LOOPBACK_PATH}?state={}&outcome={word}&provider={provider}{extra}",
        Secret(*state).to_text()
    )
}

/// What the browser was sent back to the app with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    /// Signed in: the one-time code (never printed).
    Ok(Secret),
    /// Refused by policy: the reference the person is shown.
    Refused(Reference),
    /// The provider could not be reached.
    Unreachable,
    /// Too many attempts: wait this many seconds.
    Throttled(u64),
    /// The sign-in did not complete.
    Incomplete,
}

/// A request that is this sign-in's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loopback {
    /// The provider's id as the server named it; empty when it did not know.
    pub provider: String,
    /// What happened.
    pub landing: Landing,
}

/// The longest `wait` text the app reads (the server writes a number of seconds).
const WAIT_DIGITS_MAX: usize = 6;

/// The request head the app's listener read, as this sign-in's answer: `GET` of
/// [`LOOPBACK_PATH`] with `state` (equal to the app's, compared by digest), `outcome`, `provider`
/// and the one extra key that outcome carries, each once, no `%` or `+`. `None` for anything else
/// (another path, method, version, state or key), which the listener ignores.
#[must_use]
pub fn parse_loopback(head: &str, state: &[u8; 32]) -> Option<Loopback> {
    let line = head.lines().next()?;
    let mut parts = line.split(' ');
    let (method, target, version) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || method != "GET" || !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        return None;
    }
    let query = target.strip_prefix(LOOPBACK_PATH)?.strip_prefix('?')?;
    if query.contains(['%', '+']) {
        return None;
    }
    let (mut st, mut outcome, mut provider) = (None, None, None);
    let (mut code, mut reference, mut wait) = (None, None, None);
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=')?;
        let slot = match key {
            "state" => &mut st,
            "outcome" => &mut outcome,
            "provider" => &mut provider,
            "code" => &mut code,
            "ref" => &mut reference,
            "wait" => &mut wait,
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    if !Secret(*state).matches_text(st?) {
        return None;
    }
    let provider = provider?;
    if !provider.is_empty() {
        ProviderId::new(provider)?;
    }
    let landing = match (outcome?, code, reference, wait) {
        ("ok", Some(code), None, None) => Landing::Ok(Secret::from_text(code)?),
        ("refused", None, Some(reference), None) => Landing::Refused(Reference::parse(reference)?),
        ("throttled", None, None, Some(wait)) => {
            let digits = !wait.is_empty()
                && wait.len() <= WAIT_DIGITS_MAX
                && wait.bytes().all(|b| b.is_ascii_digit());
            Landing::Throttled(wait.parse().ok().filter(|_| digits)?)
        }
        ("unreachable", None, None, None) => Landing::Unreachable,
        ("incomplete", None, None, None) => Landing::Incomplete,
        _ => return None,
    };
    Some(Loopback {
        provider: provider.to_owned(),
        landing,
    })
}
