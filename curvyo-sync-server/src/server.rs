//! The server's lifecycle over its HTTP routes (`/` WebSocket for rooms and pairing, `/healthz`):
//! bind, startup scan, relay, graceful shutdown closing every socket with code 1012 (ADR 0031 decision 11, criteria
//! 35 to 38).

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use curvyo_sync_core::{
    Backups, ConnectionId, Limits, MAX_MESSAGE_LEN, Relay, RestoreError, Source,
};
use tokio::net::TcpListener;
use tokio::sync::{Semaphore, mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::config::Config;
use crate::data_dir::{DATA_FORMAT, DataDir, DataDirError, Opened};
use crate::forwarded::{TrustedProxy, client_address, source_bytes};
use crate::health::Health;
use crate::hub::{Hub, HubError, TICK_MS, ToHub};
use crate::log::Log;
use crate::outbox::{Outgoing, Queue};
use crate::store::{Store, StoreError};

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

#[derive(Clone)]
struct AppState {
    hub: mpsc::UnboundedSender<ToHub>,
    health: Arc<Health>,
    stop: watch::Receiver<bool>,
    inbound: Arc<Semaphore>,
    trusted: Arc<Vec<TrustedProxy>>,
}

/// A started server.
pub struct Server {
    addr: SocketAddr,
    stop: watch::Sender<bool>,
    serve: JoinHandle<io::Result<()>>,
    hub: JoinHandle<Result<(), HubError>>,
    log: Log,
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
        // A locked directory or a newer format is refused before anything listens (criterion
        // 14); nothing is written in a refused directory.
        let data_path = config.data.clone();
        let data = tokio::task::spawn_blocking(move || DataDir::open(&data_path))
            .await
            .map_err(|_| ServerError::Panicked)??;
        let listener = TcpListener::bind(config.listen)
            .await
            .map_err(|e| ServerError::Bind(config.listen, e))?;
        let addr = listener
            .local_addr()
            .map_err(|e| ServerError::Bind(config.listen, e))?;
        let (stop, stop_rx) = watch::channel(false);
        let (hub_tx, hub_rx) = mpsc::unbounded_channel();
        let health = Arc::new(Health::new(config.data.clone()));
        let state = AppState {
            hub: hub_tx,
            health: Arc::clone(&health),
            stop: stop_rx.clone(),
            inbound: Arc::new(Semaphore::new(INBOUND_BUDGET)),
            trusted: Arc::new(config.trusted_proxies.clone()),
        };
        tokio::spawn(tick(state.hub.clone(), stop_rx.clone()));
        let serve = tokio::spawn(serve(listener, state, stop_rx));
        log.line(&format!("listening on {addr}"));
        log.line(concat!("version ", env!("CARGO_PKG_VERSION")));
        for line in config.start_lines() {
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
        Ok(Self {
            addr,
            stop,
            serve,
            hub,
            log,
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
        let _ = self.stop.send(true);
        let served = self.serve.await.map_err(|_| ServerError::Panicked)?;
        let hub = self.hub.await.map_err(|_| ServerError::Panicked)?;
        hub?;
        served.map_err(ServerError::Serve)?;
        self.log.line("stopped");
        Ok(())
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

async fn serve(
    listener: TcpListener,
    state: AppState,
    mut stop: watch::Receiver<bool>,
) -> io::Result<()> {
    let app = Router::new()
        .route("/", get(upgrade))
        .route("/healthz", get(healthz))
        .with_state(state);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = stop.wait_for(|stop| *stop).await;
    })
    .await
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

async fn healthz(State(state): State<AppState>) -> (StatusCode, &'static str) {
    let health = Arc::clone(&state.health);
    let ready = tokio::task::spawn_blocking(move || health.is_ready())
        .await
        .unwrap_or(false);
    if ready {
        (StatusCode::OK, "ok\n")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "not ready\n")
    }
}

/// The WebSocket of `/`; the client's address is the peer's, or the one a trusted proxy names
/// in `X-Forwarded-For` (ADR 49wc decision 3, criterion 109).
async fn upgrade(
    ws: WebSocketUpgrade,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    State(state): State<AppState>,
) -> Response {
    let forwarded: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();
    let forwarded = (!forwarded.is_empty()).then(|| forwarded.join(","));
    let client = client_address(peer.ip(), forwarded.as_deref(), &state.trusted);
    let source = Source(source_bytes(client));
    // One over the limit still reaches the relay, which answers `Refused{too-large}`.
    let limit = MAX_MESSAGE_LEN + 1;
    ws.max_message_size(limit)
        .max_frame_size(limit)
        .on_upgrade(move |socket| connection(socket, state, source))
}

/// One WebSocket: messages in to the hub, the hub's frames out, closed with 1012 on shutdown.
async fn connection(mut socket: WebSocket, state: AppState, source: Source) {
    let AppState {
        hub,
        mut stop,
        inbound,
        ..
    } = state;
    let (queue, mut from_hub) = Queue::new();
    let (reply, number) = oneshot::channel();
    let open = ToHub::Open {
        outgoing: queue.clone(),
        source,
        reply,
    };
    if hub.send(open).is_err() {
        return;
    }
    let Ok(connection) = number.await else {
        return;
    };
    loop {
        tokio::select! {
            biased;
            () = async { let _ = stop.wait_for(|stop| *stop).await; } => {
                let frame = CloseFrame {
                    code: close_code::RESTART,
                    reason: "server restart".into(),
                };
                let _ = socket.send(Message::Close(Some(frame))).await;
                break;
            }
            out = from_hub.recv() => {
                if !forward(&mut socket, out, &queue, &hub, connection).await {
                    break;
                }
            }
            received = socket.recv() => match received {
                Some(Ok(Message::Binary(bytes))) => {
                    let Ok(budget) = take_budget(&inbound, bytes.len()).await else {
                        break;
                    };
                    let message = ToHub::Message { connection, bytes: bytes.to_vec(), budget };
                    if hub.send(message).is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                // Text is not part of the protocol; a closed or failed socket ends the task.
                Some(Ok(Message::Text(_) | Message::Close(_)) | Err(_)) | None => break,
            },
        }
    }
    let _ = hub.send(ToHub::Gone { connection });
}

/// Carries out one message of the hub on the socket; `false` when the connection ends.
async fn forward(
    socket: &mut WebSocket,
    out: Option<Outgoing>,
    queue: &Queue,
    hub: &mpsc::UnboundedSender<ToHub>,
    connection: ConnectionId,
) -> bool {
    match out {
        Some(Outgoing::Frame(bytes)) => {
            let len = bytes.len();
            if socket.send(Message::Binary(bytes.into())).await.is_err() {
                return false;
            }
            !(queue.sent(len) && hub.send(ToHub::Drained { connection }).is_err())
        }
        Some(Outgoing::Overloaded) => {
            let frame = CloseFrame {
                code: close_code::AGAIN,
                reason: "too slow".into(),
            };
            let _ = socket.send(Message::Close(Some(frame))).await;
            false
        }
        Some(Outgoing::Close) | None => {
            let _ = socket.send(Message::Close(None)).await;
            false
        }
    }
}

/// A large message's share of the inbound budget, waited for while other large messages are in
/// flight; `None` for a small one.
async fn take_budget(
    inbound: &Arc<Semaphore>,
    len: usize,
) -> Result<Option<tokio::sync::OwnedSemaphorePermit>, ()> {
    if len <= LARGE_MESSAGE {
        return Ok(None);
    }
    let share = u32::try_from(len.min(INBOUND_BUDGET)).map_err(|_| ())?;
    Arc::clone(inbound)
        .acquire_many_owned(share)
        .await
        .map(Some)
        .map_err(|_| ())
}
