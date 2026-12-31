//! Keeps the connector's DNS-SD record in step with its mode (`specs/crx6` slice 4, ADR 0112).
//!
//! A connector in maintenance mode announces itself under its host name with `setup=open`; the
//! record ends with the first Apply or the window's close, and the configured record follows at
//! once when `advertise` is on, also when the Apply was already waiting for the configuration's lock as the
//! window closed (the connector's epoch moves past 0). A changed record is a stop, then a start, never
//! under the configuration's lock (`Advertiser::stop` joins for up to a second).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use crate::admin_log::{AdminEvent, AdminLog};
use crate::avahi::{self, Advertiser, Announcement, Bus};
use crate::connector::{Connector, HubMode};
use crate::running_file::Running;

/// What is announced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    /// A connector in maintenance mode: its host name, with `setup=open`.
    Setup(String),
    /// A configured connector with `advertise` on: its name, as `0173` criterion 13 says.
    Configured(String),
}

impl Record {
    /// What `mode` announces at start; nothing for a configured connector without `advertise` and
    /// for the foreground.
    #[must_use]
    pub fn at_start(mode: &HubMode, host_name: &str) -> Option<Self> {
        match mode {
            HubMode::Maintenance(_) => Some(Self::Setup(host_name.to_owned())),
            HubMode::Configured(config) if config.advertise => {
                Some(Self::Configured(config.name.clone()))
            }
            _ => None,
        }
    }
}

/// Where the connector is on its way from maintenance mode to configured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Nothing is left to follow: not a maintenance start, or the way is walked.
    Idle,
    /// Maintenance mode with the setup record up.
    SetupOpen,
    /// The window closed and the setup record is gone; an Apply that was waiting for the configuration's lock
    /// can still configure the connector (the connector's epoch moves past 0).
    WindowClosed,
}

/// What `sync` does for one look at the connector.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Move {
    Stay,
    /// Ends the setup record; nothing replaces it.
    Stop,
    /// Ends the setup record, if any, and announces `Some(record)`.
    Swap(Option<Record>),
}

/// The next phase and move, from what the connector says at `now`: the mode and its epoch.
fn decide(phase: Phase, mode: &HubMode, epoch: u64, now: Instant) -> (Phase, Move) {
    if phase == Phase::Idle {
        return (Phase::Idle, Move::Stay);
    }
    match mode {
        HubMode::Maintenance(window) if window.is_open(now) => (phase, Move::Stay),
        HubMode::Maintenance(_) if phase == Phase::SetupOpen => (Phase::WindowClosed, Move::Stop),
        HubMode::Maintenance(_) => (phase, Move::Stay),
        HubMode::Configured(config) if epoch > 0 => {
            let record = config
                .advertise
                .then(|| Record::Configured(config.name.clone()));
            (Phase::Idle, Move::Swap(record))
        }
        _ => (Phase::Idle, Move::Stop),
    }
}

/// The reason of the last `advertise-unavailable` line: the same reason again is not written twice
/// (`0173` criterion 16), a different one is.
#[derive(Default)]
struct Said(Mutex<Option<String>>);

impl Said {
    /// Whether `reason` differs from the last one said; it becomes the last.
    fn is_new(&self, reason: &str) -> bool {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if last.as_deref() == Some(reason) {
            return false;
        }
        *last = Some(reason.to_owned());
        true
    }
}

struct Slot {
    advertiser: Option<Advertiser>,
    phase: Phase,
    /// The record the connector last asked to announce, whether or not Avahi took it.
    record: Option<Record>,
    stopped: bool,
}

/// The one slot of the connector's DNS-SD record.
pub struct Announcer {
    bus: Bus,
    addr: SocketAddr,
    state_dir: PathBuf,
    reported: Arc<Said>,
    slot: Mutex<Slot>,
}

impl Announcer {
    /// An announcer that announces nothing yet.
    #[must_use]
    pub fn new(bus: Bus, addr: SocketAddr, state_dir: &Path) -> Self {
        Self {
            bus,
            addr,
            state_dir: state_dir.to_owned(),
            reported: Arc::new(Said::default()),
            slot: Mutex::new(Slot {
                advertiser: None,
                phase: Phase::Idle,
                record: None,
                stopped: false,
            }),
        }
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Announces `record` at start, or writes the one `admin.log` line that says why not
    /// (`0173` criteria 16, 18, 28). Nothing is retried. `running.json` tells it from now on.
    pub fn begin(&self, record: Option<Record>, connector: &Connector) {
        self.tell_running(record.is_some(), connector);
        let mut slot = self.slot();
        slot.phase = if matches!(record, Some(Record::Setup(_))) {
            Phase::SetupOpen
        } else {
            Phase::Idle
        };
        if let Some(record) = record {
            self.register(&mut slot, &record);
        }
    }

    /// Called after every wake-up of the supervisor: ends the setup record when the window has
    /// closed or the connector is configured, and announces the configured record at once when
    /// `advertise` is on. Any other change of the configuration waits for the next start.
    pub fn sync(&self, connector: &Connector, now: Instant) {
        let phase = self.slot().phase;
        if phase == Phase::Idle {
            return;
        }
        // The mode first: a configured mode is only ever read with its epoch already moved.
        let mode = connector.mode();
        let epoch = connector.epoch();
        let (next, step) = decide(phase, &mode, epoch, now);
        if step == Move::Stay && next == phase {
            return;
        }
        let mut slot = self.slot();
        if slot.stopped || slot.phase != phase {
            return;
        }
        slot.phase = next;
        match step {
            Move::Stay => {}
            Move::Stop => Self::end_setup(&mut slot),
            Move::Swap(record) => {
                Self::end_setup(&mut slot);
                self.tell_running(record.is_some(), connector);
                if let Some(record) = record {
                    self.register(&mut slot, &record);
                }
            }
        }
    }

    /// Writes `running.json`; a failed write is a line on the terminal.
    fn tell_running(&self, advertise: bool, connector: &Connector) {
        let listen = self.addr;
        if let Err(e) = (Running { listen, advertise }).write(&self.state_dir) {
            connector.notice(format!("Cannot write running.json: {e}"));
        }
    }

    fn end_setup(slot: &mut Slot) {
        if let Some(old) = slot.advertiser.take() {
            old.stop();
        }
        slot.record = None;
    }

    /// The record last asked for, whether or not Avahi took it.
    #[cfg(test)]
    fn announced(&self) -> Option<Record> {
        self.slot().record.clone()
    }

    /// Withdraws the record; nothing registers afterwards.
    pub fn stop(&self) {
        let mut slot = self.slot();
        slot.stopped = true;
        if let Some(old) = slot.advertiser.take() {
            old.stop();
        }
    }

    fn register(&self, slot: &mut Slot, record: &Record) {
        if slot.stopped {
            return;
        }
        slot.record = Some(record.clone());
        let log = AdminLog::new(&self.state_dir);
        let reported = Arc::clone(&self.reported);
        let report = move |reason: &str| {
            if !reported.is_new(reason) {
                return;
            }
            let event = AdminEvent::AdvertiseUnavailable {
                reason: reason.to_owned(),
            };
            let _ = log.append(time::OffsetDateTime::now_utc(), "connector", &event);
        };
        if self.addr.ip().is_loopback() {
            report(avahi::LOOPBACK);
            return;
        }
        let (name, setup_open) = match record {
            Record::Setup(name) => (name.clone(), true),
            Record::Configured(name) => (name.clone(), false),
        };
        let announcement = Announcement {
            name,
            port: self.addr.port(),
            proto: curvyo_connector_core::PROTOCOL_VERSION,
            setup_open,
        };
        slot.advertiser = Advertiser::start(announcement, self.bus.clone(), report);
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;
    use std::time::Duration;

    use curvyo_connector_core::{ConnectorConfig, ConnectorMachine, ControllerConfig, LogLevel};

    use super::*;
    use crate::hub::{ControllerChoice, HubSettings, Origin};
    use crate::maintenance::MaintenanceWindow;
    use crate::spki::SpkiHash;

    const WINDOW: Duration = Duration::from_mins(30);

    fn config(advertise: bool) -> ConnectorConfig {
        ConnectorConfig {
            machines: vec![ConnectorMachine {
                id: None,
                name: "workshop-laser".into(),
                require_home: false,
                fixed: false,
                controller: ControllerConfig::Fake {
                    lines_per_second: 20,
                    alarm_at_line: None,
                    spindle: false,
                },
                addons: Vec::new(),
                locks: std::collections::BTreeMap::new(),
                inputs: Vec::new(),
            }],
            format: 1,
            name: "workshop-laser".into(),
            owner: Some("Marc".into()),
            listen: None,
            log_level: LogLevel::Info,
            advertise,
        }
    }

    fn window(opened: Instant) -> HubMode {
        HubMode::Maintenance(MaintenanceWindow {
            opened,
            length: WINDOW,
        })
    }

    // `specs/crx6` C19: the table of the follower's moves, with the connector's epoch.
    #[test]
    fn the_follower_moves_with_the_mode_and_the_epoch() {
        let t0 = Instant::now();
        let open = t0 + WINDOW / 2;
        let closed = t0 + WINDOW * 2;
        let configured = |advertise| HubMode::Configured(Box::new(config(advertise)));
        let record = Some(Record::Configured("workshop-laser".into()));
        let cases = [
            (Phase::Idle, window(t0), 0, closed, Phase::Idle, Move::Stay),
            (
                Phase::SetupOpen,
                window(t0),
                0,
                open,
                Phase::SetupOpen,
                Move::Stay,
            ),
            (
                Phase::SetupOpen,
                window(t0),
                0,
                closed,
                Phase::WindowClosed,
                Move::Stop,
            ),
            (
                Phase::WindowClosed,
                window(t0),
                0,
                closed,
                Phase::WindowClosed,
                Move::Stay,
            ),
            (
                Phase::SetupOpen,
                configured(true),
                1,
                open,
                Phase::Idle,
                Move::Swap(record.clone()),
            ),
            (
                Phase::SetupOpen,
                configured(false),
                1,
                open,
                Phase::Idle,
                Move::Swap(None),
            ),
            // The Apply that waited for the configuration's lock while the window closed.
            (
                Phase::WindowClosed,
                configured(true),
                1,
                closed,
                Phase::Idle,
                Move::Swap(record),
            ),
            (
                Phase::WindowClosed,
                configured(false),
                1,
                closed,
                Phase::Idle,
                Move::Swap(None),
            ),
        ];
        for (phase, mode, epoch, now, next, step) in cases {
            assert_eq!(
                decide(phase, &mode, epoch, now),
                (next, step),
                "{phase:?} {mode:?}"
            );
        }
    }

    // `specs/crx6` criterion 22 and C19: the window closes while an Apply is already past the
    // check; the setup record is gone at the close and the configured one follows the Apply.
    #[test]
    fn an_apply_that_lands_as_the_window_closes_is_announced() {
        let dir = tempfile::tempdir().unwrap();
        let opened = Instant::now();
        let closed = opened + WINDOW * 2;
        let (connector, _notices) = Connector::new(
            HubSettings {
                state_dir: dir.path().to_owned(),
                controller: ControllerChoice::None,
                require_local_start: false,
                connector_name: "workshop-pi".into(),
                spki: SpkiHash::of_spki_der(b"test"),
            },
            opened,
        );
        connector.set_mode(window(opened));
        let bus = Bus::Address("unix:path=/nonexistent/curvyo-test-bus".into());
        let announcer = Announcer::new(bus, "192.0.2.1:7447".parse().unwrap(), dir.path());
        announcer.begin(Some(Record::Setup("workshop-pi".into())), &connector);
        assert_eq!(
            announcer.announced(),
            Some(Record::Setup("workshop-pi".into()))
        );
        // The tick after the close: the setup record ends, nothing replaces it yet.
        announcer.sync(&connector, closed);
        assert_eq!(announcer.announced(), None);
        // The Apply took the configuration's lock before the close and runs now.
        let peer: IpAddr = "192.0.2.9".parse().unwrap();
        connector
            .apply_config(config(true), "app", None, peer, Origin::default(), opened)
            .unwrap();
        announcer.sync(&connector, closed);
        assert_eq!(
            announcer.announced(),
            Some(Record::Configured("workshop-laser".into()))
        );
        announcer.stop();
    }

    // `specs/crx6` criterion 16: the same reason is one line, another reason is another.
    #[test]
    fn the_same_reason_is_said_once() {
        let said = Said::default();
        assert!(said.is_new("Avahi is not running"));
        assert!(!said.is_new("Avahi is not running"));
        assert!(said.is_new("listening on this computer only"));
        assert!(said.is_new("Avahi is not running"));
    }
}
