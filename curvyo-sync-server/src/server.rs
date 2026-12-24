//! The server's lifecycle (ADR 0031 decision 11, criteria 35 to 38): bind, startup scan, relay,
//! graceful shutdown closing every socket with code 1012; the routes are `routes.rs`.

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use curvyo_account_core::{AdminNames, Effective, Login, effective_login};
use curvyo_sync_core::{Backups, Limits, Quotas, Relay, RestoreError, RoomId, RoomLink};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::accounts_lines;
use crate::accounts_store::{Loaded, SettingsStoreError, load, quotas_of};
use crate::accounts_task::{ACCOUNTS_INBOX, AccountsTask, Setup, ToAccounts};
#[cfg(unix)]
use crate::admin_socket::AdminSocket;
use crate::announce::{self, Announcement, Bus};
use crate::config::Config;
use crate::config_metrics::MetricsConfig;
use crate::data_dir::{DATA_FORMAT, DataDir, DataDirError, Opened};
use crate::headers::Https;
use crate::health::Health;
use crate::hub::{Hub, HubError, TICK_MS, ToHub};
use crate::links_store;
use crate::log::{Level, Log};
use crate::login_gate::{gate_of, owner_of, owner_quotas};
use crate::metrics::Counters;
use crate::oidc_registry::Registry;
use crate::public_url::PublicUrl;
use crate::routes::{AppState, serve};
use crate::store::{Store, StoreError};
use crate::web::{Found, WebApp};

/// The server's version, which the web app's `version.txt` must name.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Why the server could not start or did not stop cleanly.
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    /// The listen address could not be bound.
    #[error("cannot listen on {0}: {1}")]
    Bind(SocketAddr, io::Error),
    /// The data directory could not be read.
    #[error("startup scan: {0}")]
    Store(#[from] StoreError),
    /// The instance settings file is not valid or cannot be read.
    #[error("startup scan: {0}")]
    Settings(#[from] SettingsStoreError),
    /// The data directory is locked by another process or written by a newer cloud.
    #[error("{0}")]
    DataDir(#[from] DataDirError),
    /// The stored rooms are not a valid relay state.
    #[error("startup scan: {0}")]
    Restore(#[from] RestoreError),
    /// The relay stopped on an error.
    #[error(transparent)]
    Hub(#[from] HubError),
    /// Serving HTTP failed.
    #[error("serving: {0}")]
    Serve(io::Error),
    /// A server task panicked.
    #[error("a server task panicked")]
    Panicked,
}

/// Inbound messages larger than this take a share of [`INBOUND_BUDGET`] until the hub handled
/// them (ADR 1zr0 decision 6).
pub(crate) const LARGE_MESSAGE: usize = 1024 * 1024;
/// The bytes of large inbound messages in flight to the hub at once; a reader beyond it waits.
pub(crate) const INBOUND_BUDGET: usize = 128 * 1024 * 1024;

/// A started server.
pub struct Server {
    addr: SocketAddr,
    stop: watch::Sender<bool>,
    serve: JoinHandle<io::Result<()>>,
    hub: JoinHandle<Result<(), HubError>>,
    /// The accounts task, which ends when its last sender is gone.
    accounts: JoinHandle<()>,
    log: Log,
    /// The announcement on the local network, while there is one.
    announcement: Option<Announcement>,
    /// The metrics endpoint and its address, when `metrics.listen` is set.
    metrics: Option<(JoinHandle<()>, SocketAddr)>,
    /// The operator's socket in the data directory (Unix only).
    #[cfg(unix)]
    admin: Option<Box<AdminSocket>>,
    /// Holds the data directory's lock while the server runs.
    _data: DataDir,
}

impl Server {
    /// Takes the data directory's lock and reads its marker, binds the listen address, serves
    /// `/healthz` (503 meanwhile), scans the data directory and restores every room, then starts
    /// the relay and turns ready.
    ///
    /// # Errors
    /// See [`ServerError`].
    pub async fn start(config: &Config, log: Log) -> Result<Self, ServerError> {
        Self::start_on(config, log, Bus::default()).await
    }

    /// [`Server::start`] announcing on `bus` (the tests' private bus).
    ///
    /// # Errors
    /// See [`ServerError`].
    pub async fn start_on(config: &Config, log: Log, bus: Bus) -> Result<Self, ServerError> {
        let log = log.at(config.log_level);
        let (data, web, web_text) = open_files(config).await?;
        let (listener, addr) = bind(config.listen).await?;
        let metrics_listener = bind_metrics(config).await?;
        let (stop, stop_rx) = watch::channel(false);
        let (hub_tx, hub_rx) = mpsc::unbounded_channel();
        let health = Arc::new(Health::new(config.data.clone()));
        let admin_hub = hub_tx.clone();
        let (login_tx, login_rx) = watch::channel(Effective {
            login: Login::Off,
            off_because: None,
        });
        let (accounts_tx, accounts_rx) = mpsc::channel(ACCOUNTS_INBOX);
        let oidc = Registry::new(&config.oidc, config.public_url.as_ref(), log.clone());
        let login_now = login_rx.clone();
        let state = AppState::new(
            config,
            hub_tx.clone(),
            Arc::clone(&health),
            stop_rx.clone(),
            web,
            login_rx,
            (accounts_tx.clone(), Arc::clone(&oidc)),
        );
        let https = Https(config.public_url.as_ref().is_some_and(PublicUrl::is_https));
        tokio::spawn(tick(state.hub.clone(), stop_rx.clone()));
        let serve = tokio::spawn(serve(listener, state, https, stop_rx));
        let plan = announce::plan(config);
        log_start(&log, config, addr, &web_text, &plan);

        let (store, relay, backups, loaded) = match scan(config.data.clone()).await {
            Ok(found) => found,
            Err(e) => {
                let _ = stop.send(true);
                let _ = serve.await;
                return Err(e);
            }
        };
        log_scanned(
            &log,
            config,
            data.opened,
            (&relay, &backups, &loaded.settings),
            store.cut_rooms(),
        );
        let https = config.public_url.as_ref().is_some_and(PublicUrl::is_https);
        let effective = effective_login(loaded.settings.login, config.oidc.len(), https);
        let mut relay = relay
            .with_limits(Limits::new(config.limits))
            .with_gate(gate_of(effective, &loaded.settings, &loaded.accounts));
        relay.set_owner_quotas(owner_quotas(&loaded.accounts));
        let hub = Hub::new(relay, backups, store, log.clone());
        let counters = hub.counters();
        let hub = spawn_hub(hub, hub_rx, &stop, &log);
        let metrics = metrics_listener
            .zip(config.metrics.as_ref())
            .map(|(bound, settings)| {
                start_metrics(bound, settings, (&counters, &hub_tx), &stop, &log)
            });
        let accounts = start_accounts(
            config,
            loaded,
            (hub_tx, counters),
            login_tx,
            accounts_rx,
            &oidc,
            &log,
        );
        if login_now.borrow().login != Login::Off {
            oidc.start_discovery();
        }
        // The operator's socket, once the relay runs; a stale one of a dead process is replaced
        // (this process holds the directory's lock).
        #[cfg(unix)]
        let admin = match AdminSocket::start(&config.data, admin_hub, accounts_tx, stop.subscribe())
        {
            Ok(socket) => Some(Box::new(socket)),
            Err(e) => {
                // Nothing listens on a half-started server: stop what runs and wait for it.
                let _ = stop.send(true);
                let _ = serve.await;
                let _ = accounts.await;
                let _ = hub.await;
                return Err(ServerError::Store(e));
            }
        };
        health.scanned();
        // Announced once the relay is ready, so no other computer is sent to a cloud still scanning.
        let announcement = Announcement::start(&plan, bus, &log);
        Ok(Self {
            addr,
            stop,
            serve,
            hub,
            accounts,
            log,
            announcement,
            metrics,
            #[cfg(unix)]
            admin,
            _data: data,
        })
    }

    /// The address the server listens on (the port when started on port 0).
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// The address the metrics endpoint listens on, when it is on.
    #[must_use]
    pub fn metrics_addr(&self) -> Option<SocketAddr> {
        self.metrics.as_ref().map(|(_, at)| *at)
    }

    /// Completes when the relay stopped on an error, so the caller shuts down.
    pub async fn failed(&self) {
        let mut stop = self.stop.subscribe();
        let _ = stop.wait_for(|stop| *stop).await;
    }

    /// Shuts down: stops accepting, closes every socket with code 1012, finishes the appends
    /// already received, and returns.
    ///
    /// # Errors
    /// A relay or serving error.
    pub async fn shutdown(self) -> Result<(), ServerError> {
        self.log.info("stopping", "shutting down");
        if let Some(announcement) = self.announcement {
            // Freed before anything else, so the entry is gone when the process is.
            tokio::task::spawn_blocking(move || announcement.stop())
                .await
                .map_err(|_| ServerError::Panicked)?;
        }
        let _ = self.stop.send(true);
        #[cfg(unix)]
        if let Some(admin) = self.admin {
            admin.stop().await;
        }
        let served = self.serve.await.map_err(|_| ServerError::Panicked)?;
        if let Some((metrics, _)) = self.metrics {
            metrics.await.map_err(|_| ServerError::Panicked)?;
        }
        // The accounts task holds a sender to the hub, so it ends first.
        self.accounts.await.map_err(|_| ServerError::Panicked)?;
        let hub = self.hub.await.map_err(|_| ServerError::Panicked)?;
        hub?;
        served.map_err(ServerError::Serve)?;
        self.log.info("stopped", "stopped");
        Ok(())
    }
}

/// Opens the data directory and the web app; the web app's line for the log. A locked directory or
/// a newer format is refused before anything listens (criterion 14); nothing is written in a
/// refused directory.
async fn open_files(config: &Config) -> Result<(DataDir, WebApp, String), ServerError> {
    let data_path = config.data.clone();
    let data = tokio::task::spawn_blocking(move || DataDir::open(&data_path))
        .await
        .map_err(|_| ServerError::Panicked)??;
    let web_dir = config.web.clone().unwrap_or_else(beside_executable);
    let opened = web_dir.clone();
    let (web, found) = tokio::task::spawn_blocking(move || WebApp::open(&opened, VERSION))
        .await
        .map_err(|_| ServerError::Panicked)?;
    Ok((data, web, web_line(&web_dir, &found)))
}

/// Binds `metrics.listen` when it is set.
async fn bind_metrics(config: &Config) -> Result<Option<(TcpListener, SocketAddr)>, ServerError> {
    match &config.metrics {
        Some(metrics) => Ok(Some(bind(metrics.listen).await?)),
        None => Ok(None),
    }
}

/// Binds `listen`; the address it got (the port when asked for port 0).
async fn bind(listen: SocketAddr) -> Result<(TcpListener, SocketAddr), ServerError> {
    let listener = TcpListener::bind(listen)
        .await
        .map_err(|e| ServerError::Bind(listen, e))?;
    let addr = listener
        .local_addr()
        .map_err(|e| ServerError::Bind(listen, e))?;
    Ok((listener, addr))
}

/// The start line of criterion 102 (UX notes 23.2): the rooms whose unfinished writes the scan cut
/// off, with no room id; none when it cut nothing. The server cannot tell an unclean stop from a
/// clean one (adrs.md §e.7), so this is all it says.
pub(crate) fn cut_line(rooms: usize) -> Option<String> {
    match rooms {
        0 => None,
        1 => Some("Cut unfinished writes in 1 room; they were never acknowledged.".to_owned()),
        n => Some(format!(
            "Cut unfinished writes in {n} rooms; they were never acknowledged."
        )),
    }
}

/// The lines after the startup scan: how the directory was opened, what was found, the accounts.
fn log_scanned(
    log: &Log,
    config: &Config,
    opened: Opened,
    (relay, backups, settings): (&Relay, &Backups, &curvyo_account_core::InstanceSettings),
    cut_rooms: usize,
) {
    log.info("data-opened", &opened_line(opened));
    if let Some(line) = cut_line(cut_rooms) {
        log.info("cut-unfinished-writes", &line);
    }
    log.info(
        "startup-scan",
        &format!(
            "startup scan done: {} rooms, {} backups, {}",
            relay.room_ids().len(),
            backups.count(),
            quotas_text(&relay.quotas())
        ),
    );
    let grace = (settings.grace_end, crate::clock::now());
    for line in accounts_lines::lines(config, settings.login, grace) {
        log.info("accounts", &line);
    }
}

/// Runs the hub on a blocking thread; an error of it stops the server and is the hub's result.
fn spawn_hub(
    hub: Hub,
    inbox: mpsc::UnboundedReceiver<ToHub>,
    stop: &watch::Sender<bool>,
    log: &Log,
) -> JoinHandle<Result<(), HubError>> {
    let failed = stop.clone();
    let log = log.clone();
    tokio::task::spawn_blocking(move || {
        let result = hub.run(inbox);
        if let Err(e) = &result {
            log.error("hub-stopped", &format!("stopping: {e}"));
            let _ = failed.send(true);
        }
        result
    })
}

/// Serves the metrics endpoint on its bound listener; its task and address.
fn start_metrics(
    (listener, at): (TcpListener, SocketAddr),
    settings: &MetricsConfig,
    (counters, hub): (&Arc<Counters>, &mpsc::UnboundedSender<ToHub>),
    stop: &watch::Sender<bool>,
    log: &Log,
) -> (JoinHandle<()>, SocketAddr) {
    log.event(
        Level::Info,
        "metrics",
        &[
            ("address", &at.to_string()),
            ("msg", &format!("metrics on {at}")),
        ],
    );
    let task = crate::metrics::serve(
        listener,
        settings.token.clone(),
        Arc::clone(counters),
        hub.clone(),
        stop.subscribe(),
    );
    (task, at)
}

/// Starts the accounts task over what the files held; its handle.
fn start_accounts(
    config: &Config,
    loaded: Loaded,
    (hub, counters): (mpsc::UnboundedSender<ToHub>, Arc<Counters>),
    login: watch::Sender<Effective>,
    inbox: mpsc::Receiver<ToAccounts>,
    oidc: &Arc<Registry>,
    log: &Log,
) -> JoinHandle<()> {
    let setup = Setup {
        data: config.data.clone(),
        providers: config.oidc.iter().map(|p| p.id.clone()).collect(),
        admins: AdminNames(config.admins.clone()),
        https: config.public_url.as_ref().is_some_and(PublicUrl::is_https),
        registry: Arc::clone(oidc),
        runtime: tokio::runtime::Handle::current(),
        counters,
    };
    let task = AccountsTask::new(setup, loaded, hub, login, log.clone());
    tokio::task::spawn_blocking(move || task.run(inbox))
}

/// What the start prints once it listens: the address, the version, the settings, the web app
/// line and the announcement.
fn log_start(log: &Log, config: &Config, addr: SocketAddr, web: &str, plan: &announce::Plan) {
    log.event(
        Level::Info,
        "listening",
        &[
            ("address", &addr.to_string()),
            ("msg", &format!("listening on {addr}")),
        ],
    );
    log.info("version", concat!("version ", env!("CARGO_PKG_VERSION")));
    for line in config.start_lines() {
        match line.strip_prefix("warning: ") {
            Some(warning) => log.warn("setting", warning),
            None => log.info("setting", &line),
        }
    }
    log.info("web-app", web);
    if let Some(line) = plan.start_line() {
        log.info("announce", &line);
    }
}

/// The web directory when the setting names none: `web/` beside the executable (the tarball's
/// layout, ADR 1zr0 decision 3).
fn beside_executable() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("web")))
        .unwrap_or_else(|| PathBuf::from("web"))
}

/// What the start prints about the web app (ADR 1zr0 decision 3).
fn web_line(dir: &std::path::Path, found: &Found) -> String {
    let dir = dir.display();
    match found {
        Found::Ready => format!("web app {dir}"),
        Found::Missing => format!(
            "no web app of version {VERSION} in {dir}: browsers get a notice, devices keep syncing"
        ),
        Found::OtherVersion => format!(
            "the web app in {dir} is not of version {VERSION}: browsers get a notice, devices \
             keep syncing"
        ),
    }
}

/// The quotas in force, so the operator sees what a restart read (criterion 11).
fn quotas_text(quotas: &Quotas) -> String {
    let total = quotas
        .total
        .map_or_else(|| "off".to_owned(), |total| format!("{} bytes", total.0));
    format!("room quota {} bytes, total quota {total}", quotas.room.0)
}

/// What the start prints about the data directory (criterion 14: "opened as is").
fn opened_line(opened: Opened) -> String {
    match opened {
        Opened::New => format!("new data directory, format {DATA_FORMAT}"),
        Opened::AsIs => format!("data directory opened as is, format {DATA_FORMAT}"),
        Opened::Migrated { from } => format!(
            "data directory migrated from format {from} to format {DATA_FORMAT}: only its marker \
             was rewritten"
        ),
        Opened::Current => format!("data directory format {DATA_FORMAT}"),
    }
}

/// The startup scan, off the async threads.
async fn scan(data: PathBuf) -> Result<(Store, Relay, Backups, Loaded), ServerError> {
    tokio::task::spawn_blocking(move || {
        let (store, rooms) = Store::open(&data)?;
        let mut relay =
            Relay::restore_index(rooms)?.with_tombstones(store.tombstones().iter().copied());
        let backups = Backups::restore(crate::backup_file::load(&data)?);
        let loaded = load(&data)?;
        let stored = links_store::load_links(&data)?;
        let (relay_links, backup_links) = (stored.rooms.len(), stored.backups.len());
        relay = with_stored_links(relay, &stored.rooms);
        let backups = backups
            .with_links(stored.backups.iter().map(|link| {
                (
                    curvyo_crypto_core::BackupId(link.backup.0),
                    owner_of(link.account),
                )
            }))
            .with_old(
                stored
                    .backups
                    .iter()
                    .filter(|link| link.old)
                    .map(|link| curvyo_crypto_core::BackupId(link.backup.0)),
            );
        if relay.links().len() != relay_links || backups.links().len() != backup_links {
            links_store::save_links(&data, &crate::hub::links_file_of(&relay, &backups))?;
        }
        relay.set_quotas(quotas_of(&loaded.settings));
        Ok((store, relay, backups, loaded))
    })
    .await
    .map_err(|_| ServerError::Panicked)?
}

/// The relay with the room links of `accounts/links.json`; a link whose room is gone or
/// tombstoned is dropped (the caller rewrites the file without it).
fn with_stored_links(relay: Relay, stored: &[curvyo_account_core::links_file::Link]) -> Relay {
    let present: Vec<(RoomId, RoomLink)> = stored
        .iter()
        .filter(|link| relay.room(&RoomId(link.room.0)).is_some())
        .map(|link| {
            (
                RoomId(link.room.0),
                RoomLink {
                    owner: owner_of(link.account),
                    group: link.kind == curvyo_account_core::links_file::LinkKind::Group,
                    machine: link.kind == curvyo_account_core::links_file::LinkKind::Machine,
                    old: link.old,
                },
            )
        })
        .collect();
    relay.with_links(present)
}

/// Tells the hub every second, so pairing slots expire without traffic (ADR 0040 decision 3).
async fn tick(hub: mpsc::UnboundedSender<ToHub>, mut stop: watch::Receiver<bool>) {
    let mut interval = tokio::time::interval(std::time::Duration::from_millis(TICK_MS));
    loop {
        tokio::select! {
            _ = stop.wait_for(|stop| *stop) => return,
            _ = interval.tick() => {
                if hub.send(ToHub::Tick).is_err() {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// Criterion 102, UX notes 23.2: the start line names the rooms, never a room id.
    #[test]
    fn the_cut_line_counts_rooms() {
        assert_eq!(super::cut_line(0), None);
        assert_eq!(
            super::cut_line(1).unwrap(),
            "Cut unfinished writes in 1 room; they were never acknowledged."
        );
        assert_eq!(
            super::cut_line(2).unwrap(),
            "Cut unfinished writes in 2 rooms; they were never acknowledged."
        );
    }
}
