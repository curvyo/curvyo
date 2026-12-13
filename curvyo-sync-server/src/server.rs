//! The server's lifecycle (ADR 0031 decision 11, criteria 35 to 38): bind, startup scan, relay,
//! graceful shutdown closing every socket with code 1012; the routes are `routes.rs`.

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use curvyo_sync_core::{Backups, Limits, Relay, RestoreError};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::announce::{self, Announcement, Bus};
use crate::config::Config;
use crate::data_dir::{DATA_FORMAT, DataDir, DataDirError, Opened};
use crate::headers::Https;
use crate::health::Health;
use crate::hub::{Hub, HubError, TICK_MS, ToHub};
use crate::log::Log;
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
    log: Log,
    /// The announcement on the local network, while there is one.
    announcement: Option<Announcement>,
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
        // A locked directory or a newer format is refused before anything listens (criterion
        // 14); nothing is written in a refused directory.
        let data_path = config.data.clone();
        let data = tokio::task::spawn_blocking(move || DataDir::open(&data_path))
            .await
            .map_err(|_| ServerError::Panicked)??;
        let web_dir = config.web.clone().unwrap_or_else(beside_executable);
        let opened = web_dir.clone();
        let (web, found) = tokio::task::spawn_blocking(move || WebApp::open(&opened, VERSION))
            .await
            .map_err(|_| ServerError::Panicked)?;
        let listener = TcpListener::bind(config.listen)
            .await
            .map_err(|e| ServerError::Bind(config.listen, e))?;
        let addr = listener
            .local_addr()
            .map_err(|e| ServerError::Bind(config.listen, e))?;
        let (stop, stop_rx) = watch::channel(false);
        let (hub_tx, hub_rx) = mpsc::unbounded_channel();
        let health = Arc::new(Health::new(config.data.clone()));
        let state = AppState::new(config, hub_tx, Arc::clone(&health), stop_rx.clone(), web);
        let https = Https(config.public_url.as_ref().is_some_and(PublicUrl::is_https));
        tokio::spawn(tick(state.hub.clone(), stop_rx.clone()));
        let serve = tokio::spawn(serve(listener, state, https, stop_rx));
        log.line(&format!("listening on {addr}"));
        log.line(concat!("version ", env!("CARGO_PKG_VERSION")));
        for line in config.start_lines() {
            log.line(&line);
        }
        log.line(&web_line(&web_dir, &found));
        let plan = announce::plan(config);
        if let Some(line) = plan.start_line() {
            log.line(&line);
        }

        let (store, relay, backups) = match scan(config.data.clone()).await {
            Ok(found) => found,
            Err(e) => {
                let _ = stop.send(true);
                let _ = serve.await;
                return Err(e);
            }
        };
        log.line(&opened_line(data.opened));
        log.line(&format!(
            "startup scan done: {} rooms, {} backups",
            relay.room_ids().len(),
            backups.count()
        ));
        let relay = relay.with_limits(Limits::new(config.limits));
        let hub = Hub::new(relay, backups, store, log.clone());
        let failed = stop.clone();
        let hub_log = log.clone();
        let hub = tokio::task::spawn_blocking(move || {
            let result = hub.run(hub_rx);
            if let Err(e) = &result {
                hub_log.line(&format!("stopping: {e}"));
                let _ = failed.send(true);
            }
            result
        });
        health.scanned();
        // Announced once the relay is ready, so no other computer is sent to a cloud still scanning.
        let announcement = Announcement::start(&plan, bus, &log);
        Ok(Self {
            addr,
            stop,
            serve,
            hub,
            log,
            announcement,
            _data: data,
        })
    }

    /// The address the server listens on (the port when started on port 0).
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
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
        self.log.line("shutting down");
        if let Some(announcement) = self.announcement {
            // Freed before anything else, so the entry is gone when the process is.
            tokio::task::spawn_blocking(move || announcement.stop())
                .await
                .map_err(|_| ServerError::Panicked)?;
        }
        let _ = self.stop.send(true);
        let served = self.serve.await.map_err(|_| ServerError::Panicked)?;
        let hub = self.hub.await.map_err(|_| ServerError::Panicked)?;
        hub?;
        served.map_err(ServerError::Serve)?;
        self.log.line("stopped");
        Ok(())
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

/// What the start prints about the data directory (criterion 14: "opened as is").
fn opened_line(opened: Opened) -> String {
    match opened {
        Opened::New => format!("new data directory, format {DATA_FORMAT}"),
        Opened::AsIs => format!("data directory opened as is, format {DATA_FORMAT}"),
        Opened::Current => format!("data directory format {DATA_FORMAT}"),
    }
}

/// The startup scan, off the async threads.
async fn scan(data: PathBuf) -> Result<(Store, Relay, Backups), ServerError> {
    tokio::task::spawn_blocking(move || {
        let (store, rooms) = Store::open(&data)?;
        let relay = Relay::restore_index(rooms)?;
        let backups = Backups::restore(crate::backup_file::load(&data)?);
        Ok((store, relay, backups))
    })
    .await
    .map_err(|_| ServerError::Panicked)?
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
