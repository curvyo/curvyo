//! The connector's announcement on the local network, and the app's search for connectors, through
//! Avahi over D-Bus (`specs/0173` slices 2 and 3, ADR 0112). Linux only, behind the `mdns`
//! feature; every other build gets a stub that says so. The pure parts (service type, TXT
//! records, label cuts, the list of found connectors) are `curvyo_connector_core::dns_sd`.

/// Why the connector does not advertise, as `admin.log` words it.
pub const NOT_SUPPORTED: &str = "not supported on this platform";
/// A loopback listen address is not reachable from the network (ADR 0112 decision 4).
pub const LOOPBACK: &str = "listening on this computer only";

/// What the connector announces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announcement {
    /// The connector's name: the instance label and the TXT `name`.
    pub name: String,
    /// The port it listens on.
    pub port: u16,
    /// The protocol version it speaks (TXT `proto`).
    pub proto: u32,
}

/// Which bus the advertiser talks to: the system bus, or an address (the tests' private bus).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Bus {
    /// The system bus, where `avahi-daemon` lives.
    #[default]
    System,
    /// A bus at this D-Bus address.
    Address(String),
}

#[cfg(all(feature = "mdns", target_os = "linux"))]
mod advertise;
#[cfg(all(feature = "mdns", target_os = "linux"))]
pub use advertise::Advertiser;

/// A running advertisement; there is none in a build without `mdns` or off Linux.
#[cfg(not(all(feature = "mdns", target_os = "linux")))]
#[derive(Debug)]
pub struct Advertiser;

#[cfg(not(all(feature = "mdns", target_os = "linux")))]
impl Advertiser {
    /// There is nothing to start: the reason goes to `report` and no advertiser exists.
    pub fn start(
        _announcement: Announcement,
        _bus: Bus,
        report: impl Fn(&str) + Send + 'static,
    ) -> Option<Self> {
        report(NOT_SUPPORTED);
        None
    }

    /// Nothing to stop.
    pub fn stop(self) {}
}

/// Why a search cannot run: the fixed words the app shows after "Not available on this computer:"
/// (`specs/0173` adrs NS6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BrowseError {
    /// The system bus cannot be reached.
    #[error("no system bus")]
    NoSystemBus,
    /// No `org.freedesktop.Avahi` name owner; the daemon is never started for a search.
    #[error("Avahi is not running")]
    AvahiNotRunning,
    /// The name owner dropped while the search was open.
    #[error("Avahi stopped during the search")]
    AvahiStopped,
    /// Any other D-Bus error on the search.
    #[error("Avahi could not start the search")]
    SearchFailed,
    /// The stub of a build without `mdns` or off Linux.
    #[error("not supported on this platform")]
    NotOnThisPlatform,
}

/// What the app's search has found so far: the one value the webview reads (NS6).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Whether a search can run on this computer.
    pub available: bool,
    /// Why not: one of [`BrowseError`]'s words, only when `available` is false.
    pub reason: Option<String>,
    /// True until Avahi's `AllForNow` or the search limit, whichever comes first.
    pub searching: bool,
    /// The connectors found, sorted by name, then address.
    pub entries: Vec<curvyo_connector_core::dns_sd::Discovered>,
}

impl Snapshot {
    /// A search that is under way and has found nothing yet.
    #[must_use]
    pub fn started() -> Self {
        Self {
            available: true,
            reason: None,
            searching: true,
            entries: Vec::new(),
        }
    }

    /// A search that cannot run, with its reason and no rows.
    #[must_use]
    pub fn unavailable(reason: BrowseError) -> Self {
        Self {
            available: false,
            reason: Some(reason.to_string()),
            searching: false,
            entries: Vec::new(),
        }
    }
}

#[cfg(all(feature = "mdns", target_os = "linux"))]
mod browse;
#[cfg(all(feature = "mdns", target_os = "linux"))]
pub use browse::Browser;

/// A search; in a build without `mdns` or off Linux it only says it cannot run.
#[cfg(not(all(feature = "mdns", target_os = "linux")))]
#[derive(Debug)]
pub struct Browser;

#[cfg(not(all(feature = "mdns", target_os = "linux")))]
impl Browser {
    /// Starts nothing.
    #[must_use]
    pub fn start(_bus: Bus, _searching_limit: std::time::Duration) -> Self {
        Self
    }

    /// The answer of a computer that cannot search.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        Snapshot::unavailable(BrowseError::NotOnThisPlatform)
    }

    /// Nothing to stop.
    pub fn stop(self) {}
}
