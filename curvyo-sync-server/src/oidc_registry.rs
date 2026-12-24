//! The configured providers with the state of their discovery: at start, again at every sign-in
//! start (one in flight, shared by whoever asks meanwhile), and after a failure at most once per
//! 10 s for a callback.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_account_core::ProviderId;
use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::config_accounts::OidcProvider;
use crate::log::Log;
use crate::oidc::{DiscoveryFailure, Ready};
use crate::oidc_http::{CALL_TIMEOUT, HttpError, Transport};
use crate::public_url::PublicUrl;

/// A provider that failed is tried again by a cached read (`Look::Cached`) after this long.
const RETRY_AFTER: Duration = Duration::from_secs(10);

/// Where a provider is in its discovery.
enum Slot {
    /// Never tried.
    Fresh,
    /// One discovery is running; the receiver turns true when it ends.
    Working(watch::Receiver<bool>),
    /// The last discovery failed at this time.
    Down { at: Instant },
    /// Discovered.
    Ready(Arc<Ready>),
}

/// How fresh the answer of `ready` has to be.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// The discovery of the last time; a failed one is not tried again within 10 s.
    Cached,
    /// Read it now unless it is ready; an operator asked, so the 10 s do not hold.
    Retry,
    /// Read it now even when it is ready (a sign-in start: the person is told at once when the
    /// provider cannot be reached); the 10 s do not hold.
    Recheck,
}

/// What a slot held when a discovery began.
enum Was {
    Fresh,
    Down,
    /// Discovered before; kept for the 5-minute rule of the key set.
    Ready(Arc<Ready>),
}

/// What a caller of `ready` does.
enum Claim {
    Ready(Arc<Ready>),
    Refused,
    Wait(watch::Receiver<bool>),
    Mine(Was),
}

struct Entry {
    config: OidcProvider,
    transport: Transport,
    slot: Mutex<Slot>,
}

/// The providers of the config file, in file order.
pub(crate) struct Registry {
    entries: Vec<Entry>,
    /// `<public_url>/api/oidc/callback`; none without a public URL.
    redirect: Option<String>,
    log: Log,
}

impl Registry {
    /// The registry of `providers`; nothing is contacted yet.
    pub(crate) fn new(
        providers: &[OidcProvider],
        public_url: Option<&PublicUrl>,
        log: Log,
    ) -> Arc<Self> {
        let entries = providers
            .iter()
            .map(|config| Entry {
                transport: Transport::new(config.issuer.starts_with("http://")),
                config: config.clone(),
                slot: Mutex::new(Slot::Fresh),
            })
            .collect();
        Arc::new(Self {
            entries,
            redirect: public_url.map(|u| format!("{u}/api/oidc/callback")),
            log,
        })
    }

    /// The providers' ids and names, in file order.
    pub(crate) fn listed(&self) -> impl Iterator<Item = (&ProviderId, &str)> {
        self.entries
            .iter()
            .map(|e| (&e.config.id, e.config.name.as_str()))
    }

    /// The configuration of every provider, in file order.
    pub(crate) fn configs(&self) -> impl Iterator<Item = &OidcProvider> {
        self.entries.iter().map(|e| &e.config)
    }

    /// Whether the discovery of provider `id` succeeded and it is not known to be down now.
    pub(crate) fn is_ready(&self, id: &ProviderId) -> bool {
        self.entry(id).is_some_and(|e| {
            matches!(
                e.slot.lock().map(|s| matches!(*s, Slot::Ready(_))),
                Ok(true)
            )
        })
    }

    /// The configuration of provider `id`.
    pub(crate) fn config(&self, id: &ProviderId) -> Option<&OidcProvider> {
        self.entry(id).map(|e| &e.config)
    }

    fn entry(&self, id: &ProviderId) -> Option<&Entry> {
        self.entries.iter().find(|e| e.config.id == *id)
    }

    /// Starts the discovery of every provider in the background.
    pub(crate) fn start_discovery(self: &Arc<Self>) {
        let registry = Arc::clone(self);
        tokio::spawn(async move {
            registry.discover_pending().await;
        });
    }

    /// Discovers every provider that is not ready, all at once, each within 10 s; the ids of those
    /// that are still not ready.
    pub(crate) async fn discover_pending(self: &Arc<Self>) -> Vec<String> {
        let mut set = JoinSet::new();
        for entry in &self.entries {
            let registry = Arc::clone(self);
            let id = entry.config.id.clone();
            set.spawn(
                async move { (id.clone(), registry.ready(&id, Look::Retry).await.is_some()) },
            );
        }
        let mut unreachable = Vec::new();
        while let Some(done) = set.join_next().await {
            if let Ok((id, false)) = done {
                unreachable.push(id.to_string());
            }
        }
        let order = |id: &String| self.entries.iter().position(|e| e.config.id.as_str() == id);
        unreachable.sort_by_key(order);
        unreachable
    }

    /// The discovered provider `id`, reading it now as `look` says. `None` when it cannot be
    /// reached. The discovery runs in a task of its own, so a caller that gives up (a dropped
    /// connection, a shutdown) never leaves the slot working.
    pub(crate) async fn ready(self: &Arc<Self>, id: &ProviderId, look: Look) -> Option<Arc<Ready>> {
        let entry = self.entry(id)?;
        let redirect = self.redirect.clone()?;
        let (done, watching) = watch::channel(false);
        let was = match Self::claim(entry, look, watching) {
            Claim::Ready(ready) => return Some(ready),
            Claim::Refused => return None,
            // One discovery at a time: wait for the one under way, at most as long as it may take.
            Claim::Wait(mut running) => {
                let _ = tokio::time::timeout(CALL_TIMEOUT, running.wait_for(|ended| *ended)).await;
                return Self::read_ready(entry);
            }
            Claim::Mine(was) => was,
        };
        let registry = Arc::clone(self);
        let id = id.clone();
        let task = tokio::spawn(async move {
            let entry = registry.entry(&id)?;
            let config = entry.config.clone();
            let transport = entry.transport;
            let work =
                tokio::task::spawn_blocking(move || Ready::discover(&config, transport, &redirect));
            let outcome = match tokio::time::timeout(CALL_TIMEOUT, work).await {
                Ok(Ok(result)) => result,
                Ok(Err(_)) => Err(DiscoveryFailure::Call(HttpError::Connection)),
                Err(_) => Err(DiscoveryFailure::Call(HttpError::Timeout)),
            };
            let ready = registry.settle(entry, &was, outcome);
            let _ = done.send(true);
            ready
        });
        task.await.ok().flatten()
    }

    /// Decides under the lock what this caller does: use the provider, leave it, wait for the
    /// discovery under way, or run the discovery itself (the slot then shows `watching`).
    fn claim(entry: &Entry, look: Look, watching: watch::Receiver<bool>) -> Claim {
        let Ok(mut slot) = entry.slot.lock() else {
            return Claim::Refused;
        };
        let was = match &*slot {
            Slot::Working(running) => return Claim::Wait(running.clone()),
            Slot::Ready(ready) if look != Look::Recheck => {
                return Claim::Ready(Arc::clone(ready));
            }
            Slot::Ready(ready) => Was::Ready(Arc::clone(ready)),
            Slot::Fresh => Was::Fresh,
            Slot::Down { at } if look == Look::Cached && at.elapsed() < RETRY_AFTER => {
                return Claim::Refused;
            }
            Slot::Down { .. } => Was::Down,
        };
        *slot = Slot::Working(watching);
        Claim::Mine(was)
    }

    /// The provider if it is discovered now.
    fn read_ready(entry: &Entry) -> Option<Arc<Ready>> {
        match &*entry.slot.lock().ok()? {
            Slot::Ready(ready) => Some(Arc::clone(ready)),
            _ => None,
        }
    }

    /// Records the outcome of a discovery and prints its line (once per change).
    fn settle(
        &self,
        entry: &Entry,
        was: &Was,
        outcome: Result<Ready, DiscoveryFailure>,
    ) -> Option<Arc<Ready>> {
        let id = &entry.config.id;
        let mut slot = entry.slot.lock().ok()?;
        match outcome {
            Ok(mut ready) => {
                match was {
                    Was::Fresh => self
                        .log
                        .info("provider-ready", &format!("OpenID provider {id}: ready")),
                    Was::Down => self.log.info(
                        "provider-ready",
                        &format!("OpenID provider {id}: reachable again"),
                    ),
                    Was::Ready(old) => ready.keep_refresh_of(old),
                }
                let ready = Arc::new(ready);
                *slot = Slot::Ready(Arc::clone(&ready));
                Some(ready)
            }
            Err(failure) => {
                *slot = Slot::Down { at: Instant::now() };
                if !matches!(was, Was::Down) {
                    self.log.warn("provider-down", &format!(
                        "OpenID provider {id}: cannot read its discovery document at {} ({failure}); \
                         sign-in with it fails until it answers",
                        entry.config.issuer
                    ));
                }
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "oidc_registry_tests.rs"]
mod tests;
