//! The connector server: the listener, one thread per connection, the supervisor of the
//! controller's thread (the fake's streamer or the serial port) and the handle the binary and the
//! tests drive, in foreground mode or as a service from its state directory.

mod error;
mod settings;

pub use error::ServerError;
pub use settings::{ServerConfig, ServerTiming, ServiceConfig};

use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use curvyo_connector_core::{ConnectorConfig, Machine, Message, Options, StartRule, State};

use crate::announce::{Announcer, Record};
use crate::avahi::Bus;
use crate::config_file;
use crate::connector::threads::Hooks;
use crate::connector::{Connector, ExitReason, Finishing, HubMode};
use crate::grbl::Timing;
use crate::hooks::HookFolders;
use crate::hooks::inputs::Endpoint;
use crate::hub::{ControllerChoice, HubSettings};
use crate::identity;
use crate::maintenance::MaintenanceWindow;
use crate::ports::Devices;
use crate::server_tls::server_config;
use crate::spki::SpkiHash;
use crate::start_machines::machines_of;
use crate::state_dir::{self, Lock, StateDirError};
use crate::supervisor;

/// Most authenticated connections at once (the slot table's, `crate::slots`).
pub use crate::slots::MAX_CONNECTIONS;

/// A running connector.
pub struct RunningServer {
    connector: Arc<Connector>,
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    threads: Mutex<Vec<JoinHandle<()>>>,
    notices: Mutex<Option<Receiver<String>>>,
    started: Instant,
    exits: Mutex<Option<Receiver<ExitReason>>>,
    exit_sender: Sender<ExitReason>,
    state_dir: PathBuf,
    announcer: Arc<Announcer>,
    _lock: Lock,
}

/// What `RunningServer::start_with` needs beyond the hub's settings.
struct Start<'a> {
    listen: SocketAddr,
    settings: HubSettings,
    mode: HubMode,
    issue_code: bool,
    timing: Timing,
    devices: Devices,
    closes_at: String,
    state_dir: &'a Path,
    bus: Bus,
    /// The folders of the hook programs and the limit of a call; `None` reads no hooks.
    hooks: Option<(HookFolders, Duration)>,
}

/// Where a service listens and its mode: configured by its file, without one waiting for its setup.
fn service_mode(service: &ServiceConfig, stored: Option<ConnectorConfig>) -> (SocketAddr, HubMode) {
    match stored {
        Some(config) => (
            config.listen_addr().unwrap_or(service.listen),
            HubMode::Configured(Box::new(config)),
        ),
        None => (
            service.listen,
            HubMode::Maintenance(MaintenanceWindow {
                opened: Instant::now(),
                length: service.timing.maintenance_window,
            }),
        ),
    }
}

impl RunningServer {
    /// Starts in foreground mode: makes or reads the key, binds and starts serving with the
    /// controller and start rule of the flags.
    ///
    /// # Errors
    /// [`ServerError`]; a damaged key file stops the start (Q3).
    pub fn start(config: &ServerConfig) -> Result<Self, ServerError> {
        let lock = locked_dir(&config.state_dir)?;
        let identity = identity::load_or_create(&config.state_dir)?;
        let settings = HubSettings {
            state_dir: config.state_dir.clone(),
            controller: config.controller.clone(),
            require_local_start: config.require_local_start,
            connector_name: config.connector_name.clone(),
            spki: identity.spki,
        };
        Self::start_with(
            &identity,
            lock,
            Start {
                listen: config.listen,
                settings,
                mode: HubMode::Foreground,
                issue_code: config.issue_code,
                timing: Timing::default(),
                devices: Devices::default(),
                closes_at: String::new(),
                state_dir: &config.state_dir,
                bus: Bus::System,
                hooks: None,
            },
        )
    }

    /// Starts as a service: configured from `connector.toml`, else in maintenance mode with a
    /// fresh setup window (A1, A31). A value `connector.toml` sets wins over `service.listen`.
    ///
    /// # Errors
    /// [`ServerError`]: a held lock, a bad `connector.toml` or key, a failed bind.
    pub fn start_service(service: &ServiceConfig) -> Result<Self, ServerError> {
        Self::start_service_on(service, Bus::System)
    }

    /// [`Self::start_service`] announcing itself on `bus` (the tests give a private one).
    ///
    /// # Errors
    /// As [`Self::start_service`].
    pub fn start_service_on(service: &ServiceConfig, bus: Bus) -> Result<Self, ServerError> {
        let dir = &service.state_dir;
        // Before the file is read: what the app writes into it until now counts (MM17).
        let lock = locked_dir(dir)?;
        let stored = config_file::load(dir).map_err(|source| ServerError::Config {
            path: dir.join(config_file::CONFIG_FILE),
            source,
        })?;
        let identity = identity::load_or_create(dir)?;
        let (listen, mode) = service_mode(service, stored);
        let announce = Record::at_start(&mode, &service.host_name);
        let configured = matches!(mode, HubMode::Configured(_));
        if configured {
            crate::cloud::check(dir)?;
        }
        let server = Self::start_with(
            &identity,
            lock,
            Start {
                listen,
                // Before the setup there is no controller; then every machine has its own.
                settings: HubSettings {
                    state_dir: dir.clone(),
                    controller: ControllerChoice::None,
                    require_local_start: false,
                    connector_name: service.host_name.clone(),
                    spki: identity.spki,
                },
                mode,
                issue_code: false,
                timing: service.timing.serial,
                devices: service.timing.devices(),
                closes_at: utc_clock(service.timing.maintenance_window),
                state_dir: dir,
                bus,
                hooks: service.hooks.clone(),
            },
        )?;
        // The link runs in configured mode only: maintenance and foreground get no cloud
        // (adrs.md §d.2.5); a service set up in maintenance mode can enrol once configured.
        crate::cloud::start(
            &server.connector,
            dir,
            crate::cloud::tls_client::native_roots,
            &server.shutdown,
            configured,
        )?;
        server.announcer.begin(announce, &server.connector);
        Ok(server)
    }

    /// Starts on the state directory whose `lock` the caller took.
    fn start_with(
        identity: &identity::Identity,
        lock: Lock,
        start: Start<'_>,
    ) -> Result<Self, ServerError> {
        let tls = server_config(identity)?;
        let (listener, addr) = listen(start.listen)?;
        let started = Instant::now();
        let foreground = start.mode == HubMode::Foreground;
        let (connector, controllers, notices) = machines_of(
            &start.settings,
            start.mode,
            start.timing,
            start.devices,
            started,
        )?;
        if foreground && (start.issue_code || !connector.has_clients()?) {
            connector.issue_code(started).ok_or(ServerError::Random)?;
        }
        let announcer = Arc::new(Announcer::new(start.bus, addr, start.state_dir));
        let (exit_sender, exits) = channel();
        connector.set_exit(exit_sender.clone());
        let shutdown = Arc::new(AtomicBool::new(false));
        connector.set_tls(tls);
        // Before the first connection, which may already add a machine.
        connector.start_threads(start.timing, controllers);
        let first = connector.hubs();
        if let Some((folders, limit)) = start.hooks {
            let endpoint = Endpoint {
                addr,
                pin: connector.spki(),
            };
            connector.set_hooks(
                &first,
                Hooks {
                    folders,
                    limit,
                    endpoint,
                },
            );
        }
        let threads = vec![
            crate::server_accept::spawn_acceptor(
                listener,
                Arc::clone(&connector),
                Arc::clone(&shutdown),
            ),
            supervisor::spawn_watch(
                Arc::clone(&connector),
                start.closes_at,
                Arc::clone(&announcer),
                Arc::clone(&shutdown),
            ),
        ];
        connector.start_hooks(&first);
        Ok(Self {
            connector,
            addr,
            shutdown,
            threads: Mutex::new(threads),
            notices: Mutex::new(Some(notices)),
            started,
            exits: Mutex::new(Some(exits)),
            exit_sender,
            state_dir: start.state_dir.to_owned(),
            announcer,
            _lock: lock,
        })
    }

    /// The requests to end the program: an owner's `Reset`, or what [`Self::exit_sender`] sends;
    /// once.
    pub fn take_exits(&self) -> Option<Receiver<ExitReason>> {
        self.exits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Where a signal handler sends [`ExitReason::Signal`].
    #[must_use]
    pub fn exit_sender(&self) -> Sender<ExitReason> {
        self.exit_sender.clone()
    }

    /// The configuration, in configured mode.
    #[must_use]
    pub fn config(&self) -> Option<ConnectorConfig> {
        self.connector.config()
    }

    /// The mode.
    #[must_use]
    pub fn mode(&self) -> HubMode {
        self.connector.mode()
    }

    /// After a `Reset`: stops every thread and empties the state directory (A19); the lock goes
    /// last.
    ///
    /// # Errors
    /// The first file that could not be deleted.
    pub fn wipe(&self) -> Result<(), StateDirError> {
        self.close();
        self.connector.wipe()
    }

    /// The address it listens on.
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Hash of its key.
    #[must_use]
    pub fn spki(&self) -> SpkiHash {
        self.connector.spki()
    }

    /// The valid pairing code as printed (`XXXX-XXXX`), if there is one.
    #[must_use]
    pub fn current_code(&self) -> Option<String> {
        self.connector.current_code(Instant::now())
    }

    /// Issues a new code, replacing a valid one.
    #[must_use]
    pub fn new_code(&self) -> Option<String> {
        self.connector.issue_code(Instant::now())
    }

    /// The press of the start button on this host; the job's name if one started. It is for a
    /// connector in foreground mode, which has one machine: with several it names none.
    #[must_use]
    pub fn local_start(&self) -> Option<String> {
        match self.connector.hubs().as_slice() {
            [only] => only.local_start(Instant::now()),
            _ => None,
        }
    }

    /// Stops a running or paused job or a go to point on every machine before the program exits
    /// (G16); the jobs' names, or "Focus point".
    #[must_use]
    pub fn stop_for_exit(&self) -> Option<String> {
        self.connector.stop_for_exit(Instant::now(), None)
    }

    /// [`RunningServer::stop_for_exit`] for the owner `by` whose `Shutdown` agreed to stop the
    /// job: the job log names a stop, not a signal (`specs/yccg-cloud` criterion 119).
    #[must_use]
    pub fn stop_for_owner_exit(&self, by: &str) -> Option<String> {
        self.connector.stop_for_exit(Instant::now(), Some(by))
    }

    /// A first termination signal (`specs/yccg-cloud` criterion 124 a): the running or paused
    /// jobs that are let finish first; `None` when the connector exits at once.
    #[must_use]
    pub fn exit_after_job(&self) -> Option<Finishing> {
        self.connector.exit_after_job()
    }

    /// Whether a job or a go to point would be stopped by an exit now.
    #[must_use]
    pub fn exit_would_stop(&self) -> bool {
        self.connector.exit_would_stop()
    }

    /// The current `Status` of the first machine; without one it is that of no controller.
    #[must_use]
    pub fn status(&self) -> Message {
        match self.connector.hubs().first() {
            Some(first) => first.status(),
            None => Machine::new(Options {
                start_rule: StartRule::OwnerConfirms,
            })
            .status(),
        }
    }

    /// After [`RunningServer::stop_for_exit`] named something: waits until the controller
    /// confirmed the stop (at most G12's limits), so its reset goes out before the port closes.
    pub fn await_exit_stop(&self) {
        self.connector.await_exit_stop();
    }

    /// The job state of the first machine; `NoController` without one.
    #[must_use]
    pub fn state(&self) -> State {
        let hubs = self.connector.hubs();
        hubs.first().map_or(State::NoController, |h| h.state())
    }

    /// The lines for the terminal (job outcomes, "Press Enter to start ..."); once.
    pub fn take_notices(&self) -> Option<Receiver<String>> {
        self.notices
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Time since the server started.
    #[must_use]
    pub fn uptime(&self) -> Duration {
        self.started.elapsed()
    }

    /// Stops the threads and waits for them.
    pub fn shutdown(self) {
        self.stop();
    }

    /// Stops the threads, waits for them (the serial thread's last write and flush included)
    /// and ends the notices, for a program that exits while others still hold the server.
    pub fn close(&self) {
        self.stop();
        self.connector.close_notices();
    }

    fn stop(&self) {
        // The announcement is withdrawn first, so it is gone before the connector is.
        self.announcer.stop();
        self.shutdown.store(true, Ordering::Relaxed);
        let threads =
            std::mem::take(&mut *self.threads.lock().unwrap_or_else(PoisonError::into_inner));
        // Once: after a Reset the directory is another connector's to use.
        let first = !threads.is_empty();
        for thread in threads {
            let _ = thread.join();
        }
        if first {
            crate::running_file::remove(&self.state_dir);
        }
        self.connector.stop_threads();
        crate::cloud::join(&self.connector);
    }
}

/// The state directory `dir`, locked for this connector; what an earlier one left there about its
/// run goes.
fn locked_dir(dir: &Path) -> Result<Lock, ServerError> {
    let lock = state_dir::lock(dir)?;
    crate::running_file::remove(dir);
    Ok(lock)
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The listener on `addr` and the address it got.
fn listen(addr: SocketAddr) -> Result<(TcpListener, SocketAddr), ServerError> {
    let bind_error = |source| ServerError::Bind { addr, source };
    let listener = TcpListener::bind(addr).map_err(bind_error)?;
    let got = listener.local_addr().map_err(bind_error)?;
    listener.set_nonblocking(true).map_err(bind_error)?;
    Ok((listener, got))
}

/// "14:32 UTC": the wall clock `after` from now, for the maintenance lines (A1, A5).
#[must_use]
pub fn utc_clock(after: Duration) -> String {
    let at = time::OffsetDateTime::now_utc() + after;
    format!("{:02}:{:02} UTC", at.hour(), at.minute())
}
