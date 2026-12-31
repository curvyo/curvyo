//! One connector: who may use it, how it is set up, its cloud link, and the machines it runs, each
//! a [`Hub`] of its own (ADR r7rs, `specs/0177` MM7).
//!
//! Lock order: `Common::change`, then the lock of one machine, then `Common::access` and the
//! locks around single values. No code holds the locks of two machines, so a machine that hangs
//! holds up only what is asked of it.

pub(crate) mod change_rules;
mod closing;
mod cloud;
pub(crate) mod common;
mod credentials;
pub(crate) mod edit;
mod exit;
mod fixed;
mod machine_set;
mod owner;
mod pairing;
mod port_names;
mod setup;
pub(crate) mod threads;
#[cfg(test)]
mod wipe_tests;

use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use curvyo_connector_core::{MachineId, MachineSummary, Message, Peer};

use crate::admin_log::AdminEvent;
use crate::hub::{Hub, HubSettings};
use crate::spki::SpkiHash;

pub(crate) use change_rules::{changes_setup, job_in_hand};
pub(crate) use closing::Closing;
pub use cloud::HandOver;
use common::{Common, locked};
pub use credentials::{AuthAnswer, RotateError, Rotation};
pub use edit::Applied;
pub use exit::Finishing;
pub use setup::{ExitReason, HubMode};

/// The connector and its machines.
pub struct Connector {
    common: Arc<Common>,
    /// In the order of the configuration; none before the setup of a service. Read as a copy, so
    /// no machine's lock is ever taken under it.
    machines: Mutex<Vec<Arc<Hub>>>,
    threads: threads::MachineThreads,
    /// The terminal was told that the setup window closed.
    window_told: Mutex<bool>,
    exit: Mutex<Option<Sender<ExitReason>>>,
    /// The listener's TLS configuration and the key's hash, both replaced by Rotate credentials
    /// (`specs/yccg-cloud` criterion 80).
    tls: Mutex<(Option<Arc<rustls::ServerConfig>>, SpkiHash)>,
    /// The cloud link as `GetCloud` answers it.
    cloud_view: Mutex<cloud::CloudView>,
    /// Keyring entries handed over by apps, for the link thread (§d.2.5).
    cloud_learn: Mutex<Vec<Vec<Vec<u8>>>>,
    /// The keyring entries the cloud link holds of the machine room (§d.2.7).
    cloud_known: Mutex<cloud::Known>,
    /// The cloud link's runtime in configured mode (`cloud::start`).
    pub(crate) cloud_runtime: Mutex<Option<crate::cloud::runtime::Runtime>>,
}

impl Connector {
    /// A connector in foreground mode with one machine, and the receiver of its terminal lines.
    #[must_use]
    pub fn new(settings: HubSettings, started: Instant) -> (Self, Receiver<String>) {
        let spki = settings.spki;
        let (hub, notices) = Hub::new(settings, started);
        let common = Arc::clone(hub.common());
        (Self::of(common, vec![Arc::new(hub)], spki), notices)
    }

    /// The connector of `machines` that share `common`.
    pub(crate) fn of(common: Arc<Common>, machines: Vec<Arc<Hub>>, spki: SpkiHash) -> Self {
        Self {
            common,
            machines: Mutex::new(machines),
            threads: threads::MachineThreads::default(),
            window_told: Mutex::new(false),
            exit: Mutex::new(None),
            tls: Mutex::new((None, spki)),
            cloud_view: Mutex::new(cloud::CloudView::default()),
            cloud_learn: Mutex::new(Vec::new()),
            cloud_known: Mutex::new((BTreeSet::new(), Vec::new())),
            cloud_runtime: Mutex::new(None),
        }
    }

    /// The machines as they are now, in the order of the configuration.
    #[must_use]
    pub fn hubs(&self) -> Vec<Arc<Hub>> {
        locked(&self.machines).clone()
    }

    /// The first machine: the one of a connector that [`Connector::new`] made.
    ///
    /// # Panics
    /// On a connector without a machine.
    #[must_use]
    pub fn first(&self) -> Arc<Hub> {
        // invariant: called on a connector made with a machine only.
        #[allow(clippy::expect_used)]
        self.hubs().into_iter().next().expect("a machine")
    }

    /// The machine `id`.
    #[must_use]
    pub fn hub(&self, id: MachineId) -> Option<Arc<Hub>> {
        self.hubs().into_iter().find(|h| h.machine_id() == id)
    }

    /// The machines `peer` may name: none while the connector is not set up, an input hook's
    /// only the one it jogs.
    pub(crate) fn hubs_for(&self, peer: Option<&Peer>) -> Vec<Arc<Hub>> {
        if matches!(self.common.mode(), HubMode::Maintenance(_)) {
            return Vec::new();
        }
        let hook = peer.filter(|p| p.hook).map(|p| p.name.as_str());
        self.hubs()
            .into_iter()
            .filter(|h| hook.is_none_or(|name| h.is_jogged_by(name)))
            .collect()
    }

    /// The ids of [`Self::hubs_for`].
    pub(crate) fn machine_ids(&self, peer: Option<&Peer>) -> Vec<MachineId> {
        self.hubs_for(peer).iter().map(|h| h.machine_id()).collect()
    }

    /// The entries of `Machines` for `peer`.
    #[must_use]
    pub fn machines(&self, peer: Option<&Peer>) -> Vec<MachineSummary> {
        self.hubs_for(peer).iter().map(|h| h.summary()).collect()
    }

    /// ` on <names>` of the machines that hold something up; nothing on a connector with one
    /// machine, whose sentences stay as they were.
    fn on_machines(&self, names: &[String]) -> String {
        if self.hubs().len() == 1 {
            String::new()
        } else {
            format!(" on {}", names.join(", "))
        }
    }

    /// A line for the connector's terminal.
    pub fn notice(&self, line: String) {
        let _ = self.common.notices.send(line);
    }

    /// A line of level `debug` for the connector's terminal (a connection, an exchange).
    pub fn debug_notice(&self, line: String) {
        let _ = self
            .common
            .notices
            .send_at(curvyo_connector_core::LogLevel::Debug, line);
    }

    /// Ends the terminal's notices: the receiver reads what was sent, then its end.
    pub fn close_notices(&self) {
        self.common.notices.close();
    }

    /// One `admin.log` line by `by`.
    pub(crate) fn admin_event(&self, by: &str, event: &AdminEvent) {
        self.common.append_admin(by, event);
    }

    /// The peer `name` came through the cloud as the member `member` (64 hex).
    pub(crate) fn cloud_peer(&self, name: &str, member: &str) {
        self.common.cloud_peer(name, member);
    }

    /// The `Welcome` for a greeted client.
    #[must_use]
    pub fn welcome(&self) -> Message {
        self.common.welcome(Instant::now())
    }
}
