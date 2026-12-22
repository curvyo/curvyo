//! The connector's announcement on the local network, and the app's search for connectors, through
//! Avahi over D-Bus (`specs/0173` slices 2 and 3, ADR 0112). The Avahi I/O is `curvyo-dnssd-io`;
//! this module adds the connector's service type, TXT records and list (`curvyo_connector_core::
//! dns_sd`). Linux only, behind the `mdns` feature; every other build gets a stub that says so.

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
    /// The connector waits for its first setup: the TXT gets `setup=open` (`specs/crx6` slice 4).
    pub setup_open: bool,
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
impl From<Bus> for curvyo_dnssd_io::Bus {
    fn from(bus: Bus) -> Self {
        match bus {
            Bus::System => Self::System,
            Bus::Address(address) => Self::Address(address),
        }
    }
}

/// A running advertisement; there is none in a build without `mdns` or off Linux.
#[cfg(all(feature = "mdns", target_os = "linux"))]
#[derive(Debug)]
pub struct Advertiser(curvyo_dnssd_io::Advertiser);

#[cfg(all(feature = "mdns", target_os = "linux"))]
impl Advertiser {
    /// Starts the announcement with the connector's service type and TXT records. Always `Some`
    /// on Linux; `report` gets the reason once when the connector stops advertising.
    pub fn start(
        announcement: Announcement,
        bus: Bus,
        report: impl Fn(&str) + Send + 'static,
    ) -> Option<Self> {
        let Announcement {
            name,
            port,
            proto,
            setup_open,
        } = announcement;
        let service = curvyo_dnssd_io::Announcement {
            service_type: curvyo_connector_core::dns_sd::SERVICE_TYPE.to_owned(),
            label: curvyo_connector_core::dns_sd::instance_label(&name).to_owned(),
            port,
            txt: curvyo_connector_core::dns_sd::txt_strings(&name, proto, setup_open),
        };
        Some(Self(curvyo_dnssd_io::Advertiser::start(
            service,
            bus.into(),
            report,
        )))
    }

    /// Frees the registration and ends the thread.
    pub fn stop(self) {
        self.0.stop();
    }
}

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

#[cfg(all(feature = "mdns", target_os = "linux"))]
impl From<curvyo_dnssd_io::BrowseError> for BrowseError {
    fn from(error: curvyo_dnssd_io::BrowseError) -> Self {
        match error {
            curvyo_dnssd_io::BrowseError::NoSystemBus => Self::NoSystemBus,
            curvyo_dnssd_io::BrowseError::AvahiNotRunning => Self::AvahiNotRunning,
            curvyo_dnssd_io::BrowseError::AvahiStopped => Self::AvahiStopped,
            curvyo_dnssd_io::BrowseError::SearchFailed => Self::SearchFailed,
        }
    }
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

/// A running search; in a build without `mdns` or off Linux it only says it cannot run.
#[cfg(all(feature = "mdns", target_os = "linux"))]
#[derive(Debug)]
pub struct Browser {
    state: std::sync::Arc<std::sync::Mutex<Snapshot>>,
    search: curvyo_dnssd_io::Browser,
}

#[cfg(all(feature = "mdns", target_os = "linux"))]
impl Browser {
    /// Starts the search. `searching_limit` ends the "searching" state when Avahi's `AllForNow`
    /// does not come (3 s in the app).
    #[must_use]
    pub fn start(bus: Bus, searching_limit: std::time::Duration) -> Self {
        use curvyo_connector_core::dns_sd::{self, Roster};
        let state = std::sync::Arc::new(std::sync::Mutex::new(Snapshot::started()));
        let shared = std::sync::Arc::clone(&state);
        let mut roster = Roster::default();
        let search = curvyo_dnssd_io::Browser::start(
            bus.into(),
            dns_sd::SERVICE_TYPE.to_owned(),
            searching_limit,
            move |event| apply(&shared, &mut roster, event),
        );
        Self { state, search }
    }

    /// The list as it stands now.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Ends the search and the thread.
    pub fn stop(self) {
        self.search.stop();
    }
}

/// Changes the list the webview reads.
#[cfg(all(feature = "mdns", target_os = "linux"))]
fn set(state: &std::sync::Mutex<Snapshot>, change: impl FnOnce(&mut Snapshot)) {
    change(
        &mut state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
}

/// Folds one event of the search into the list the webview reads.
#[cfg(all(feature = "mdns", target_os = "linux"))]
fn apply(
    state: &std::sync::Mutex<Snapshot>,
    roster: &mut curvyo_connector_core::dns_sd::Roster,
    event: curvyo_dnssd_io::Event,
) {
    use curvyo_connector_core::dns_sd::{self, Discovered, Sighting};
    use curvyo_dnssd_io::Event;
    match event {
        Event::Found {
            label,
            protocol,
            interface,
            record,
        } => {
            let read = dns_sd::read_txt(&record.txt);
            if let Some(address) = dns_sd::address_of(&record.ip, record.port, record.local) {
                let entry = Discovered {
                    name: read.name.unwrap_or_else(|| label.clone()),
                    address,
                    proto: read.proto,
                    local: record.local,
                    // An entry on this computer is set up by the app's own form (C18).
                    setup_open: read.setup_open && !record.local,
                };
                roster.add(
                    &label,
                    Sighting {
                        protocol,
                        interface,
                    },
                    entry,
                );
                set(state, |s| s.entries = roster.entries());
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
            set(state, |s| s.entries = roster.entries());
        }
        Event::AllForNow | Event::LimitReached => set(state, |s| s.searching = false),
        Event::Failed(reason) => set(state, |s| *s = Snapshot::unavailable(reason.into())),
    }
}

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

#[cfg(all(test, feature = "mdns", target_os = "linux"))]
mod tests {
    use super::*;
    use curvyo_dnssd_io::{Event, Record};

    fn found(ip: &str, local: bool, txt: &[&str]) -> Event {
        Event::Found {
            label: "pi".to_owned(),
            protocol: 0,
            interface: 2,
            record: Record {
                ip: ip.to_owned(),
                port: 7447,
                txt: txt.iter().map(|t| t.as_bytes().to_vec()).collect(),
                local,
            },
        }
    }

    fn marked_of(event: Event) -> Vec<(String, bool)> {
        let state = std::sync::Mutex::new(Snapshot::started());
        let mut roster = curvyo_connector_core::dns_sd::Roster::default();
        apply(&state, &mut roster, event);
        let entries = state.lock().unwrap().entries.clone();
        entries
            .into_iter()
            .map(|e| (e.address, e.setup_open))
            .collect()
    }

    // crx6 criterion 23: the mark is read from the TXT, but an entry on this computer never has it.
    #[test]
    fn crx6_c23_a_local_entry_never_carries_the_setup_mark() {
        let txt = ["txtvers=1", "proto=1", "name=pi", "setup=open"];
        assert_eq!(
            marked_of(found("192.168.1.40", false, &txt)),
            [("192.168.1.40:7447".to_owned(), true)]
        );
        assert_eq!(
            marked_of(found("192.168.1.40", true, &txt)),
            [("127.0.0.1:7447".to_owned(), false)]
        );
        assert_eq!(
            marked_of(found("192.168.1.40", false, &txt[..3])),
            [("192.168.1.40:7447".to_owned(), false)]
        );
    }
}
