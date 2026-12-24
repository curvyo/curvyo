//! One relay WebSocket (ADR 0031 decision 11): the client's address from the peer or a trusted
//! proxy, messages in to the hub within the inbound budget, the hub's frames out, kept alive by
//! pings and closed with 1012 on shutdown.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code};
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::response::Response;
use curvyo_sync_core::{ConnectionId, MAX_MESSAGE_LEN, Source};
use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio::time::Instant;

use crate::forwarded::{client_address, source_bytes};
use crate::hub::ToHub;
use crate::outbox::{Outgoing, Queue};
use crate::routes::AppState;
use crate::server::{INBOUND_BUDGET, LARGE_MESSAGE};

/// The WebSocket of `/`; the client's address is the peer's, or the one a trusted proxy names
/// in `X-Forwarded-For` (ADR 49wc decision 3, criterion 109).
pub(crate) fn upgrade(
    ws: WebSocketUpgrade,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: &HeaderMap,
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
    let mut keepalive = Keepalive::new(Instant::now());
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
            received = socket.recv() => {
                keepalive.heard(Instant::now());
                match received {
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
                }
            }
            () = tokio::time::sleep_until(keepalive.wake_at()) => match keepalive.due(Instant::now()) {
                // A silent socket is dropped without a close frame: its peer is gone or asleep,
                // and the hub's `Gone` tells the room `Peer{left}`.
                Some(Due::Dead) => break,
                Some(Due::Ping) if socket.send(Message::Ping(Bytes::new())).await.is_err() => break,
                Some(Due::Ping) | None => {}
            },
        }
    }
    let _ = hub.send(ToHub::Gone { connection });
}

/// The time between two WebSocket pings the server sends (yccg-cloud adrs.md §d.2.1).
pub(crate) const KEEPALIVE_PING: Duration = Duration::from_secs(20);
/// A socket from which nothing arrived for this long, not even a pong, is closed.
pub(crate) const KEEPALIVE_DEAD: Duration = Duration::from_secs(50);

/// What the keepalive of one socket asks for now.
#[derive(Debug, PartialEq, Eq)]
enum Due {
    Ping,
    Dead,
}

/// The keepalive clock of one socket, the time passed in.
struct Keepalive {
    heard: Instant,
    pinged: Instant,
}

impl Keepalive {
    fn new(now: Instant) -> Self {
        Self {
            heard: now,
            pinged: now,
        }
    }

    /// Anything arrived: a frame, a ping or a pong.
    fn heard(&mut self, now: Instant) {
        self.heard = now;
    }

    /// The next moment a ping or the end is due.
    fn wake_at(&self) -> Instant {
        (self.pinged + KEEPALIVE_PING).min(self.heard + KEEPALIVE_DEAD)
    }

    fn due(&mut self, now: Instant) -> Option<Due> {
        if now >= self.heard + KEEPALIVE_DEAD {
            Some(Due::Dead)
        } else if now >= self.pinged + KEEPALIVE_PING {
            self.pinged = now;
            Some(Due::Ping)
        } else {
            None
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    /// Criterion 84 (relay): a ping every 20 s; a socket silent for 50 s is dead at 50 s, not
    /// at the next ping.
    #[test]
    fn a_silent_socket_is_pinged_and_dead_after_50_seconds() {
        let start = Instant::now();
        let mut keepalive = Keepalive::new(start);
        assert_eq!(keepalive.wake_at(), at(start, 20));
        assert_eq!(keepalive.due(at(start, 19)), None);
        assert_eq!(keepalive.due(at(start, 20)), Some(Due::Ping));
        assert_eq!(keepalive.wake_at(), at(start, 40));
        assert_eq!(keepalive.due(at(start, 40)), Some(Due::Ping));
        assert_eq!(keepalive.wake_at(), at(start, 50));
        assert_eq!(keepalive.due(at(start, 49)), None);
        assert_eq!(keepalive.due(at(start, 50)), Some(Due::Dead));
    }

    #[test]
    fn anything_heard_keeps_the_socket_alive() {
        let start = Instant::now();
        let mut keepalive = Keepalive::new(start);
        assert_eq!(keepalive.due(at(start, 20)), Some(Due::Ping));
        keepalive.heard(at(start, 21));
        assert_eq!(keepalive.due(at(start, 40)), Some(Due::Ping));
        assert_eq!(keepalive.due(at(start, 60)), Some(Due::Ping));
        assert_eq!(keepalive.wake_at(), at(start, 71));
        assert_eq!(keepalive.due(at(start, 71)), Some(Due::Dead));
    }
}
