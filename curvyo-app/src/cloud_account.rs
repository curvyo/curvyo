//! A desktop's account on its cloud (ADR k68q note b3, criterion 40): the host makes every `/api`
//! call with the session bearer from the system key store, and hands the web view only the
//! cloud's own answers. The bearer is read per call and dropped; it never enters the web view, a
//! log or an error, and it goes only to the origin it was made for.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use curvyo_account_core::ProviderId;
use curvyo_storage_io::{
    AccessToken, CloudTransport, CredentialError, CredentialStore, UreqCloud, forget_session,
    load_session,
};
use curvyo_sync_core::{check_encrypted, normalize_server_address};
use curvyo_ui_core::share_text::server_shown;
use serde::Serialize;
use serde_json::Value;

use crate::cloud_signin::{self, Active, Ctx, Hooks, Plan, Progress, WAIT_LIMIT, Word};

/// Opens the system key store (never the key file: a session bearer is not kept in a file).
pub(crate) type KeyOpener = Arc<dyn Fn() -> Result<CredentialStore, CredentialError> + Send + Sync>;

/// The most `/api/me` and the well-known document take.
const ME_TIMEOUT: Duration = Duration::from_secs(5);
/// The most any other call takes.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const WELL_KNOWN_PATH: &str = "/.well-known/curvyo-cloud";
/// The cloud's route names (ADR k68q note b3).
const ME: &str = "/api/me";
const ACCOUNT: &str = "/api/account";
const TICKET: &str = "/api/ticket";
const SESSIONS: &str = "/api/sessions";
const REVOKE: &str = "/api/sessions/revoke";
const SIGN_OUT: &str = "/api/signout";
const SIGN_OUT_EVERYWHERE: &str = "/api/signout-everywhere";

/// The cloud's own answer to one call: its status (0 for no answer) and its body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Raw {
    status: u16,
    body: String,
}

impl Raw {
    fn new(status: u16, body: &[u8]) -> Self {
        Self {
            status,
            body: String::from_utf8_lossy(body).into_owned(),
        }
    }

    const fn silent(status: u16) -> Self {
        Self {
            status,
            body: String::new(),
        }
    }
}

/// What the Share tab's Account block learns of the cloud of the Server row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum CloudMe {
    /// No block: login off, an address the rule refuses, a cloud under another host, no answer.
    None,
    /// The block shows. `me` is the text of `/api/me`.
    Cloud {
        login: String,
        shown: String,
        ended: bool,
        me: String,
    },
}

/// How a sign-out ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SignOut {
    /// The cloud ended it (or there was nothing to end); the bearer is gone.
    Done,
    /// The cloud did not answer; the bearer stays.
    Offline,
    /// The cloud refused; the bearer stays.
    Failed,
}

/// The `https` origin and the shown form of the cloud a Server row address names; `None` for an
/// address that is not an encrypted one.
fn cloud_origin(address: &str) -> Option<(String, String)> {
    let relay = normalize_server_address(address)?;
    check_encrypted(&relay).ok()?;
    let rest = relay.strip_prefix("wss://")?;
    let origin = format!("https://{}", rest.strip_suffix(":443").unwrap_or(rest));
    Some((origin, server_shown(&relay).to_owned()))
}

/// The key of a Server row address in the host's tables: its normal form, so the page may name it
/// as typed or as stored.
fn row_key(address: &str) -> String {
    normalize_server_address(address).unwrap_or_else(|| address.to_owned())
}

/// The host of an origin, lower-cased: a bracketed IPv6 literal whole (to the closing `]`), else
/// what is left of the last `:` (the port).
fn host_of(origin: &str) -> String {
    let authority = origin.strip_prefix("https://").unwrap_or(origin);
    let host = if authority.starts_with('[') {
        authority
            .find(']')
            .map_or(authority, |end| &authority[..=end])
    } else {
        authority
            .rsplit_once(':')
            .map_or(authority, |(host, _)| host)
    };
    host.to_ascii_lowercase()
}

/// `login` and `public_url` of the well-known document; `None` when it is no cloud's.
fn read_well_known(body: &[u8]) -> Option<(String, Option<String>)> {
    let value: Value = serde_json::from_slice(body).ok()?;
    value["name"].as_str()?;
    value["protocols"].as_array()?;
    let login = value["login"].as_str().unwrap_or("off").to_owned();
    Some((login, value["public_url"].as_str().map(str::to_owned)))
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The host's accounts: one session per cloud origin, at most one sign-in running.
pub(crate) struct CloudHost {
    transport: Arc<dyn CloudTransport>,
    keys: OnceLock<KeyOpener>,
    /// The API origin each Server row address resolved to at its last `me`.
    origins: Mutex<HashMap<String, String>>,
    /// The origins whose session ended on the cloud's word: "Your sign-in has ended.".
    ended: Arc<Mutex<HashSet<String>>>,
    signin: Mutex<Option<Active>>,
    limit: Duration,
}

impl Default for CloudHost {
    fn default() -> Self {
        Self::new(Arc::new(UreqCloud::default()), WAIT_LIMIT)
    }
}

impl CloudHost {
    pub(crate) fn new(transport: Arc<dyn CloudTransport>, limit: Duration) -> Self {
        Self {
            transport,
            keys: OnceLock::new(),
            origins: Mutex::default(),
            ended: Arc::default(),
            signin: Mutex::default(),
            limit,
        }
    }

    /// Installs the key store this host uses; the first call wins.
    pub(crate) fn use_keys(&self, keys: KeyOpener) {
        let _ = self.keys.set(keys);
    }

    fn open_keys(&self) -> Result<CredentialStore, CredentialError> {
        self.keys
            .get()
            .map_or(Err(CredentialError::NoKeychain), |open| open())
    }

    /// The bearer of the cloud at `api`; none when there is none or the store cannot be read.
    fn bearer(&self, api: &str) -> Option<AccessToken> {
        load_session(&self.open_keys().ok()?, api).ok().flatten()
    }

    fn forget(&self, api: &str) {
        if let Ok(store) = self.open_keys() {
            let _ = forget_session(&store, api);
        }
    }

    /// The cloud ended the session: the bearer goes and the block says so.
    fn end(&self, api: &str) {
        self.forget(api);
        locked(&self.ended).insert(api.to_owned());
    }

    fn api_origin(&self, address: &str) -> Option<String> {
        if let Some(known) = locked(&self.origins).get(&row_key(address)) {
            return Some(known.clone());
        }
        cloud_origin(address).map(|(origin, _)| origin)
    }

    /// The text of `/api/me` for the cloud at `api`: with the bearer when one is kept (a 401
    /// ends the session and the answer is the signed-out one), else without.
    fn me_text(&self, api: &str) -> Option<String> {
        let url = format!("{api}{ME}");
        if let Some(token) = self.bearer(api) {
            let reply = self.transport.get(&url, Some(&token), ME_TIMEOUT).ok()?;
            match reply.status {
                200 => return String::from_utf8(reply.body).ok(),
                401 => self.end(api),
                _ => return None,
            }
        }
        let reply = self.transport.get(&url, None, ME_TIMEOUT).ok()?;
        (reply.status == 200)
            .then(|| String::from_utf8(reply.body).ok())
            .flatten()
    }

    /// What the Account block of the Share tab shows for the Server row's `address`.
    pub(crate) fn me(&self, address: &str) -> CloudMe {
        let Some((origin, shown)) = cloud_origin(address) else {
            return CloudMe::None;
        };
        let well_known = format!("{origin}{WELL_KNOWN_PATH}");
        let Ok(reply) = self.transport.get(&well_known, None, ME_TIMEOUT) else {
            return CloudMe::None;
        };
        let Some((login, public_url)) = (reply.status == 200)
            .then(|| read_well_known(&reply.body))
            .flatten()
        else {
            return CloudMe::None;
        };
        if login != "optional" && login != "required" {
            return CloudMe::None;
        }
        // The cloud's own public URL serves `/api` only when it is the Server row's host.
        let api = match public_url.as_deref().map(cloud_origin) {
            None => origin,
            Some(Some((named, _))) if host_of(&named) == host_of(&origin) => named,
            Some(_) => return CloudMe::None,
        };
        locked(&self.origins).insert(row_key(address), api.clone());
        match self.me_text(&api) {
            Some(me) => CloudMe::Cloud {
                login,
                shown,
                ended: locked(&self.ended).contains(&api),
                me,
            },
            None => CloudMe::None,
        }
    }

    fn post(&self, address: &str, path: &str, body: &str) -> Raw {
        self.call(address, |api, token| {
            self.transport
                .post_json(&format!("{api}{path}"), body, Some(token), CALL_TIMEOUT)
        })
    }

    fn get(&self, address: &str, path: &str) -> Raw {
        self.call(address, |api, token| {
            self.transport
                .get(&format!("{api}{path}"), Some(token), CALL_TIMEOUT)
        })
    }

    /// One bearer call: no bearer is a 401 that ends nothing; a 401 of the cloud ends the session.
    fn call(
        &self,
        address: &str,
        send: impl FnOnce(
            &str,
            &AccessToken,
        ) -> Result<curvyo_storage_io::Reply, curvyo_storage_io::HttpError>,
    ) -> Raw {
        let Some(api) = self.api_origin(address) else {
            return Raw::silent(0);
        };
        let Some(token) = self.bearer(&api) else {
            return Raw::silent(401);
        };
        match send(&api, &token) {
            Err(_) => Raw::silent(0),
            Ok(reply) => {
                if reply.status == 401 {
                    self.end(&api);
                }
                Raw::new(reply.status, &reply.body)
            }
        }
    }

    /// `GET /api/account`: the linked group and the usage.
    pub(crate) fn account(&self, address: &str) -> Raw {
        self.get(address, ACCOUNT)
    }

    /// `GET /api/sessions`.
    pub(crate) fn sessions(&self, address: &str) -> Raw {
        self.get(address, SESSIONS)
    }

    /// `POST /api/ticket`: a login ticket for one connection to this cloud's relay.
    pub(crate) fn ticket(&self, address: &str) -> Raw {
        self.post(address, TICKET, "{}")
    }

    /// `POST /api/sessions/revoke`; revoking this device's own session also forgets the bearer.
    pub(crate) fn revoke(&self, address: &str, id: &str) -> Raw {
        let raw = self.post(
            address,
            REVOKE,
            &serde_json::json!({ "id": id }).to_string(),
        );
        let current = serde_json::from_str::<Value>(&raw.body).is_ok_and(|v| v["current"] == true);
        if raw.status == 200
            && current
            && let Some(api) = self.api_origin(address)
        {
            self.forget(&api);
        }
        raw
    }

    /// Sign out here or everywhere: the bearer is deleted once the cloud answered.
    pub(crate) fn sign_out(&self, address: &str, everywhere: bool) -> SignOut {
        let path = if everywhere {
            SIGN_OUT_EVERYWHERE
        } else {
            SIGN_OUT
        };
        let raw = self.post(address, path, "{}");
        match raw.status {
            200 | 401 => {
                if let Some(api) = self.api_origin(address) {
                    self.forget(&api);
                    locked(&self.ended).remove(&api);
                }
                SignOut::Done
            }
            0 | 502 | 504 => SignOut::Offline,
            _ => SignOut::Failed,
        }
    }

    /// The press on a provider's button: checks the cloud and the key store, then runs the
    /// sign-in. A press while one waits changes nothing.
    pub(crate) fn sign_in(&self, address: &str, provider: &str, hooks: Hooks) -> Progress {
        let fail = |word| Progress::done(word, provider);
        let Some(me) = self.signed_out_me(address) else {
            return fail(Word::NotConnected);
        };
        let Some(id) = ProviderId::new(provider) else {
            return fail(Word::Incomplete);
        };
        let Some(name) = me.name_of(provider) else {
            return fail(Word::Incomplete);
        };
        if me.signed_in {
            return fail(Word::Ok);
        }
        if self.open_keys().is_err() {
            return fail(Word::NoKeyStore);
        }
        let Some(keys) = self.keys.get().cloned() else {
            return fail(Word::NoKeyStore);
        };
        let Some(api) = self.api_origin(address) else {
            return fail(Word::NotConnected);
        };
        let shown = cloud_origin(address)
            .map(|(_, shown)| shown)
            .unwrap_or_default();
        let mut slot = locked(&self.signin);
        if let Some(active) = slot.as_ref().filter(|active| active.waiting()) {
            return active.progress();
        }
        let ctx = Ctx {
            transport: Arc::clone(&self.transport),
            keys,
            ended: Arc::clone(&self.ended),
            limit: self.limit,
        };
        let plan = Plan {
            origin: api,
            shown,
            provider: id,
            provider_name: name,
        };
        match cloud_signin::start(ctx, plan, hooks) {
            Ok(active) => {
                let progress = active.progress();
                *slot = Some(active);
                progress
            }
            Err(word) => fail(word),
        }
    }

    /// `/api/me` read fresh, as the start of a sign-in needs it.
    fn signed_out_me(&self, address: &str) -> Option<MeFacts> {
        match self.me(address) {
            CloudMe::Cloud { me, .. } => MeFacts::read(&me),
            CloudMe::None => None,
        }
    }

    /// What the running sign-in is at; an ending is read once.
    pub(crate) fn sign_in_progress(&self) -> Progress {
        let mut slot = locked(&self.signin);
        let Some(active) = slot.as_ref() else {
            return Progress::Idle;
        };
        let progress = active.progress();
        if matches!(progress, Progress::Done { .. }) {
            *slot = None;
        }
        progress
    }

    /// Cancel: the listener closes, nothing is kept.
    pub(crate) fn cancel_sign_in(&self) {
        if let Some(mut active) = locked(&self.signin).take() {
            active.cancel();
        }
    }
}

/// What `/api/me` says that a sign-in's start needs.
struct MeFacts {
    signed_in: bool,
    providers: Vec<(String, String)>,
}

impl MeFacts {
    fn read(text: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(text).ok()?;
        let signed_in = value["signed_in"].as_bool()?;
        let providers = value["providers"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|p| {
                        Some((p["id"].as_str()?.to_owned(), p["name"].as_str()?.to_owned()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            signed_in,
            providers,
        })
    }

    fn name_of(&self, id: &str) -> Option<String> {
        if self.signed_in {
            return Some(id.to_owned());
        }
        self.providers
            .iter()
            .find(|(p, _)| p == id)
            .map(|(_, name)| name.clone())
    }
}

#[cfg(test)]
#[path = "cloud_account_tests.rs"]
mod tests;
