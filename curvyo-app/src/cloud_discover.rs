//! The commands behind "Connect to a Curvyo cloud" (`specs/yccg-cloud` criterion 5, ADR 49wc
//! decision 10): a search for clouds on the local network that runs only while the list is open,
//! and the one request the host makes, on the maker's confirm, to the cloud's own
//! `/.well-known/curvyo-cloud`. Nothing is sent before the confirm (R-SYS-007), and never a plain
//! request: the address must be `https`, checked before any connection.

#[cfg(target_os = "linux")]
use std::sync::Mutex;

use curvyo_storage_io::{HttpError, UreqTransport};
use curvyo_sync_core::{check_encrypted, normalize_server_address};
use serde::Serialize;
use tauri::State;

/// The most bytes read of the well-known document (it is a few hundred).
const WELL_KNOWN_MAX: usize = 16 * 1024;
const WELL_KNOWN_PATH: &str = "/.well-known/curvyo-cloud";

/// One cloud the search found: its name and the public URL it announces, as announced (only a
/// Linux search makes them).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CloudEntry {
    name: String,
    url: String,
}

/// What the search has found so far: the one value the webview reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Found {
    /// Whether a search can run on this computer.
    available: bool,
    /// Why not (fixed words), only when `available` is false.
    reason: Option<String>,
    /// True until Avahi's `AllForNow` or the search limit.
    searching: bool,
    /// The clouds found, sorted by name, then URL.
    entries: Vec<CloudEntry>,
}

impl Found {
    #[cfg(target_os = "linux")]
    fn started() -> Self {
        Self {
            available: true,
            reason: None,
            searching: true,
            entries: Vec::new(),
        }
    }

    fn unavailable(reason: &str) -> Self {
        Self {
            available: false,
            reason: Some(reason.to_owned()),
            searching: false,
            entries: Vec::new(),
        }
    }
}

/// How the confirm ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Confirmed {
    /// The cloud answered: `url` is the address to use (its own `public_url` when that differs
    /// and passes the same rule, and then `taken_over`).
    #[serde(rename_all = "camelCase")]
    Ok { url: String, taken_over: bool },
    /// The address is not `https`: refused before any connection.
    Plain,
    /// The cloud did not answer.
    Unreachable,
    /// The address answered, but not as a Curvyo cloud.
    NotACloud,
}

/// The `https` origin of an address when it is one the rule accepts: no plain scheme, no path,
/// no user information. `None` for anything else.
fn https_origin(address: &str) -> Option<String> {
    if !address.trim().to_ascii_lowercase().starts_with("https://") {
        return None;
    }
    check_encrypted(address).ok()?;
    let relay = normalize_server_address(address)?;
    Some(format!("https://{}", relay.strip_prefix("wss://")?))
}

/// What the well-known document says that the app uses.
struct WellKnown {
    /// The address the cloud says it is reached at, when it names one.
    public_url: Option<String>,
}

/// The well-known document's fields the app uses; `None` when it is not a cloud's document.
fn read_well_known(body: &[u8]) -> Option<WellKnown> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let fields = value.as_object()?;
    fields.get("name")?.as_str()?;
    fields.get("protocols")?.as_array()?;
    Some(WellKnown {
        public_url: fields
            .get("public_url")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
    })
}

/// The confirm: the rule first, then one GET of the well-known document through `get`.
pub(crate) fn confirm(
    url: &str,
    get: impl FnOnce(&str) -> Result<Vec<u8>, HttpError>,
) -> Confirmed {
    let Some(origin) = https_origin(url) else {
        return Confirmed::Plain;
    };
    let body = match get(&format!("{origin}{WELL_KNOWN_PATH}")) {
        Ok(body) => body,
        Err(HttpError::Connection | HttpError::Status(500..)) => return Confirmed::Unreachable,
        // An answer of 16 KiB or more is not a cloud's document (it is a few hundred bytes).
        Err(_) => return Confirmed::NotACloud,
    };
    let Some(well_known) = read_well_known(&body) else {
        return Confirmed::NotACloud;
    };
    // Another public URL is taken over only when it passes the same rule.
    match well_known.public_url.as_deref().and_then(https_origin) {
        Some(other) if other != origin => Confirmed::Ok {
            url: other,
            taken_over: true,
        },
        _ => Confirmed::Ok {
            url: origin,
            taken_over: false,
        },
    }
}

#[cfg(target_os = "linux")]
mod search {
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    use curvyo_connector_core::dns_sd::{Discovered, Roster, Sighting};
    use curvyo_dnssd_io::{Browser, Bus, Event};
    use curvyo_sync_core::discovery::{SERVICE_TYPE, clean_name, read_txt};

    use super::{CloudEntry, Found};

    /// How long "searching" shows when Avahi never sends `AllForNow` (the UX notes' 10 s is the
    /// frontend's own wait for the first row; Avahi answers within a second or two).
    const SEARCHING_LIMIT: Duration = Duration::from_secs(10);

    /// A running search and the list it fills.
    pub(super) struct Search {
        state: Arc<Mutex<Found>>,
        browser: Browser,
    }

    impl Search {
        pub(super) fn start(bus: Bus) -> Self {
            let state = Arc::new(Mutex::new(Found::started()));
            let shared = Arc::clone(&state);
            let mut roster = Roster::default();
            let browser = Browser::start(
                bus,
                SERVICE_TYPE.to_owned(),
                SEARCHING_LIMIT,
                move |event| apply(&shared, &mut roster, event),
            );
            Self { state, browser }
        }

        pub(super) fn found(&self) -> Found {
            self.state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }

        pub(super) fn stop(self) {
            self.browser.stop();
        }
    }

    /// Folds one event of the search into the list the webview reads. The roster is connector
    /// core's merge of one instance seen on several interfaces; its `address` here is the
    /// announced URL.
    pub(super) fn apply(state: &Mutex<Found>, roster: &mut Roster, event: Event) {
        let set = |change: &dyn Fn(&mut Found), roster: &Roster| {
            let mut found = state.lock().unwrap_or_else(PoisonError::into_inner);
            change(&mut found);
            found.entries = roster
                .entries()
                .into_iter()
                .map(|e| CloudEntry {
                    name: e.name,
                    url: e.address,
                })
                .collect();
        };
        match event {
            Event::Found {
                label,
                protocol,
                interface,
                record,
            } => {
                // An announcement without a readable url is no cloud to connect to.
                if let Some(txt) = read_txt(&record.txt)
                    && let Some(url) = txt.url
                {
                    // The name is text from the network: without control and bidi characters; when
                    // nothing is left, the instance label cleaned the same way, then the address.
                    let name = txt
                        .name
                        .or_else(|| Some(clean_name(&label)).filter(|name| !name.is_empty()))
                        .unwrap_or_else(|| url.clone());
                    let entry = Discovered {
                        name,
                        address: url,
                        proto: txt.proto,
                        local: record.local,
                        setup_open: false,
                    };
                    roster.add(
                        &label,
                        Sighting {
                            protocol,
                            interface,
                        },
                        entry,
                    );
                    set(&|_| {}, roster);
                }
            }
            Event::Removed {
                label,
                protocol,
                interface,
            } => {
                roster.remove(
                    &label,
                    Sighting {
                        protocol,
                        interface,
                    },
                );
                set(&|_| {}, roster);
            }
            Event::AllForNow | Event::LimitReached => set(&|f| f.searching = false, roster),
            Event::Failed(reason) => {
                roster.clear();
                set(&|f| *f = Found::unavailable(&reason.to_string()), roster);
            }
        }
    }
}

/// The one search of the app, `None` while the list is closed, and the one transport of the
/// confirm.
#[derive(Default)]
pub(crate) struct CloudDiscovery {
    #[cfg(target_os = "linux")]
    search: Mutex<Option<search::Search>>,
    transport: UreqTransport,
}

impl CloudDiscovery {
    #[cfg(target_os = "linux")]
    fn replace(&self, next: Option<search::Search>) {
        let old = {
            let mut slot = self
                .search
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::replace(&mut *slot, next)
        };
        if let Some(old) = old {
            old.stop();
        }
    }
}

/// The list opened: starts the search, and ends one that is still going.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_discover_start(discovery: State<'_, CloudDiscovery>) {
    #[cfg(target_os = "linux")]
    discovery.replace(Some(search::Search::start(curvyo_dnssd_io::Bus::System)));
    #[cfg(not(target_os = "linux"))]
    let _ = discovery;
}

/// What the search has found; a search that is not running has found nothing.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_discover_read(discovery: State<'_, CloudDiscovery>) -> Found {
    #[cfg(target_os = "linux")]
    {
        let slot = discovery
            .search
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        slot.as_ref().map_or(
            Found {
                available: true,
                reason: None,
                searching: false,
                entries: Vec::new(),
            },
            search::Search::found,
        )
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = discovery;
        Found::unavailable("not supported on this platform")
    }
}

/// The list closed: ends the search.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_discover_stop(discovery: State<'_, CloudDiscovery>) {
    #[cfg(target_os = "linux")]
    discovery.replace(None);
    #[cfg(not(target_os = "linux"))]
    let _ = discovery;
}

/// The maker confirmed a cloud: reads its `/.well-known/curvyo-cloud` over `https` and says which
/// address to use. The only request the cloud finder ever makes.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn cloud_confirm(discovery: State<'_, CloudDiscovery>, url: String) -> Confirmed {
    confirm(&url, |well_known| {
        discovery.transport.get_once(well_known, WELL_KNOWN_MAX)
    })
}

#[cfg(test)]
#[path = "cloud_discover_tests.rs"]
mod tests;
