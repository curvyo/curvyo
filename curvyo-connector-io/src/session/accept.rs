//! The way from an accepted socket to a session: TLS, the WebSocket's path, the place's deadline.

use std::net::{IpAddr, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use curvyo_connector_core::{ClientKind, Mode, is_host_local};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use tungstenite::HandshakeError;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::protocol::WebSocketConfig;

use super::{FIRST_FRAME, POLL, Session, Socket};
use crate::connector::Connector;
use crate::frames::{PATH, SOCKET_LIMIT};
use crate::hub::Origin;
use crate::maintenance::is_local;
use crate::poll_stream::PollStream;

#[allow(clippy::result_large_err)] // the signature tungstenite's callback asks for
fn not_found(_: &Request, _: Response) -> Result<Response, ErrorResponse> {
    Err(tungstenite::http::Response::builder()
        .status(404)
        .body(None)
        .unwrap_or_default())
}

#[allow(clippy::result_large_err)] // the signature tungstenite's callback asks for
fn accept_path(request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    if request.uri().path() == PATH {
        Ok(response)
    } else {
        not_found(request, response)
    }
}

/// Serves one accepted connection from `peer_ip` until it ends or `shutdown` is set. In
/// maintenance mode a peer that is not local is closed before TLS (A4).
#[cfg(test)]
pub fn serve(
    stream: TcpStream,
    peer_ip: IpAddr,
    tls: &Arc<ServerConfig>,
    connector: Arc<Connector>,
    shutdown: &AtomicBool,
) {
    serve_in(stream, peer_ip, tls, connector, shutdown, None);
}

/// [`serve`] holding `place` in the slot table: unauthenticated, the connection is cut at the
/// place's deadline (10 s after accept, the TLS handshake included, `specs/yccg-cloud` criterion
/// 78); an authentication the table has no place for is answered `Busy` and closed.
pub(crate) fn serve_in(
    stream: TcpStream,
    peer_ip: IpAddr,
    tls: &Arc<ServerConfig>,
    connector: Arc<Connector>,
    shutdown: &AtomicBool,
    place: Option<crate::server_accept::Place>,
) {
    let maintenance = matches!(
        connector.access_mode(Instant::now()),
        Mode::Maintenance { .. }
    );
    if maintenance && !is_local(peer_ip) {
        return;
    }
    if stream.set_read_timeout(Some(POLL)).is_err() || stream.set_nodelay(true).is_err() {
        return;
    }
    let local = stream
        .local_addr()
        .is_ok_and(|arrived| is_host_local(peer_ip, arrived.ip()));
    let Ok(tls) = ServerConnection::new(Arc::clone(tls)) else {
        return;
    };
    let config = WebSocketConfig::default()
        .max_frame_size(Some(SOCKET_LIMIT))
        .max_message_size(Some(SOCKET_LIMIT));
    let deadline = place
        .as_ref()
        .and_then(crate::server_accept::Place::deadline)
        .map_or(Instant::now() + FIRST_FRAME, |cut| {
            cut.min(Instant::now() + FIRST_FRAME)
        });
    let mut attempt = tungstenite::accept_hdr_with_config(
        StreamOwned::new(tls, PollStream(stream)),
        accept_path,
        Some(config),
    );
    let socket = loop {
        match attempt {
            Ok(socket) => break socket,
            Err(HandshakeError::Interrupted(mid)) => {
                if Instant::now() >= deadline || shutdown.load(Ordering::Relaxed) {
                    return;
                }
                attempt = mid.handshake();
            }
            Err(HandshakeError::Failure(_)) => return,
        }
    };
    let mut session = Session::new(
        connector,
        peer_ip,
        Origin {
            kind: ClientKind::App,
            local,
        },
        place,
    );
    session
        .connector
        .debug_notice(format!("Connection from {peer_ip} opened"));
    session.run(&mut Socket::tls(socket), deadline, shutdown);
    session.connector.debug_notice(match &session.peer {
        Some(peer) => format!("Connection from {peer_ip} closed ({})", peer.name),
        None => format!("Connection from {peer_ip} closed"),
    });
    session.end();
}
