//! The server's HTTP routes (ADR 1zr0 decision 2): `/` the relay on a WebSocket upgrade and
//! the web app's page otherwise, `/healthz`, `/.well-known/curvyo-cloud`, every other `GET` a
//! file of the web app, each answer with the security headers.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::{ConnectInfo, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, UPGRADE};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tokio::net::TcpListener;
use tokio::sync::{Semaphore, mpsc, watch};

use crate::config::Config;
use crate::forwarded::TrustedProxy;
use crate::headers::Https;
use crate::health::Health;
use crate::hub::ToHub;
use crate::server::{INBOUND_BUDGET, VERSION};
use crate::web::WebApp;
use crate::well_known::{WELL_KNOWN_PATH, cloud_name};

/// What every route handler shares.
#[derive(Clone)]
pub(crate) struct AppState {
    pub(crate) hub: mpsc::UnboundedSender<ToHub>,
    pub(crate) health: Arc<Health>,
    pub(crate) stop: watch::Receiver<bool>,
    pub(crate) inbound: Arc<Semaphore>,
    pub(crate) trusted: Arc<Vec<TrustedProxy>>,
    pub(crate) web: Arc<WebApp>,
    /// The body of `/.well-known/curvyo-cloud`, fixed at start.
    pub(crate) well_known: Arc<str>,
}

impl AppState {
    pub(crate) fn new(
        config: &Config,
        hub: mpsc::UnboundedSender<ToHub>,
        health: Arc<Health>,
        stop: watch::Receiver<bool>,
        web: WebApp,
    ) -> Self {
        Self {
            hub,
            health,
            stop,
            inbound: Arc::new(Semaphore::new(INBOUND_BUDGET)),
            trusted: Arc::new(config.trusted_proxies.clone()),
            web: Arc::new(web),
            well_known: crate::well_known::body(
                &cloud_name(config.name.as_deref(), config.public_url.as_ref()),
                config.public_url.as_ref(),
            )
            .into(),
        }
    }
}

/// Serves the routes on `listener` until `stop`, every answer with the security headers.
pub(crate) async fn serve(
    listener: TcpListener,
    state: AppState,
    https: Https,
    mut stop: watch::Receiver<bool>,
) -> io::Result<()> {
    let app = Router::new()
        .route("/", get(root))
        .route("/healthz", get(healthz))
        .route(WELL_KNOWN_PATH, get(well_known))
        .fallback(get(web_page))
        .layer(axum::middleware::map_response_with_state(
            https,
            crate::headers::add,
        ))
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

/// `/.well-known/curvyo-cloud` (ADR 1zr0 decision 2).
async fn well_known(State(state): State<AppState>) -> Response {
    (
        [
            (CONTENT_TYPE, "application/json"),
            (CACHE_CONTROL, crate::web::CACHE_OTHER),
        ],
        state.well_known.to_string(),
    )
        .into_response()
}

/// Any other `GET`: a file of the web app.
async fn web_page(State(state): State<AppState>, uri: Uri) -> Response {
    crate::web_response::answer(state.web, uri.path().to_owned(), VERSION).await
}

/// `GET /`: the relay when it asks for a WebSocket upgrade, so stored server addresses keep
/// their path; the web app's page otherwise (ADR 1zr0 decision 2).
async fn root(
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
    peer: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    state: State<AppState>,
) -> Response {
    match ws {
        Ok(ws) => crate::socket::upgrade(ws, peer, &headers, state),
        Err(rejection) if headers.contains_key(UPGRADE) => rejection.into_response(),
        Err(_) => crate::web_response::answer(state.0.web, "/".to_owned(), VERSION).await,
    }
}
