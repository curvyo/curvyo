//! Dialling the cloud: `check_encrypted` before any byte, then a WebSocket over TLS 1.3 with the
//! host's trust store, or over plain TCP to a loopback address only (`specs/yccg-cloud` adrs.md
//! §d.2.5).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs as _};
use std::sync::Arc;
use std::time::{Duration, Instant};

use curvyo_sync_core::{PlainAddress, check_encrypted};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use rustls_pki_types::ServerName;
use tungstenite::client::IntoClientRequest as _;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{HandshakeError, WebSocket};

use crate::poll_stream::idle_as_would_block;

/// The largest relay message the link takes (a relay frame is at most 1 MiB plus its header).
const CLOUD_MESSAGE_MAX: usize = 2 * 1024 * 1024;
/// How long the TCP, TLS and WebSocket handshakes may take together.
pub const DIAL_TIMEOUT: Duration = Duration::from_secs(10);

/// The bytes under the cloud's WebSocket.
pub enum CloudStream {
    /// TLS 1.3 to a `wss://` address.
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
    /// Plain TCP to a `ws://` loopback address (tests, an operator's tunnel on the host).
    Loopback(TcpStream),
}

impl CloudStream {
    fn tcp(&self) -> &TcpStream {
        match self {
            Self::Tls(stream) => stream.get_ref(),
            Self::Loopback(stream) => stream,
        }
    }

    /// Sets how long one read waits.
    ///
    /// # Errors
    /// The socket's error.
    pub fn set_read_timeout(&self, timeout: Duration) -> std::io::Result<()> {
        self.tcp().set_read_timeout(Some(timeout))
    }
}

impl Read for CloudStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Tls(stream) => idle_as_would_block(stream.read(buf)),
            Self::Loopback(stream) => idle_as_would_block(stream.read(buf)),
        }
    }
}

impl Write for CloudStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Tls(stream) => stream.write(buf),
            Self::Loopback(stream) => stream.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Tls(stream) => stream.flush(),
            Self::Loopback(stream) => stream.flush(),
        }
    }
}

/// The cloud's WebSocket.
pub type CloudSocket = WebSocket<CloudStream>;

/// Why a dial failed.
#[derive(Debug, thiserror::Error)]
pub enum DialError {
    /// A plain address to another computer: nothing was sent (criterion 125's text).
    #[error(transparent)]
    NotEncrypted(#[from] PlainAddress),
    /// Not an address this link dials.
    #[error("not a cloud address: {0}")]
    BadAddress(String),
    /// The name did not resolve or nothing answered.
    #[error("cannot reach {host}: {detail}")]
    Unreachable {
        /// The host.
        host: String,
        /// The cause.
        detail: String,
    },
    /// The TLS handshake failed: a certificate the host does not trust lands here, logged with
    /// the server's name (a WebSocket failure after a valid TLS handshake is `Unreachable`).
    #[error("the handshake with {host} failed: {detail}")]
    Handshake {
        /// The host.
        host: String,
        /// The cause.
        detail: String,
    },
}

/// The host's trust store: the operating system's roots, an operator CA installed on the host
/// among them (ADR m3wr decision 2). Certificates that fail to parse are skipped.
#[must_use]
pub fn native_roots() -> RootCertStore {
    let mut roots = RootCertStore::empty();
    for der in rustls_native_certs::load_native_certs().certs {
        let _ = roots.add(der);
    }
    roots
}

struct Address {
    tls: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse(url: &str) -> Result<Address, DialError> {
    let bad = || DialError::BadAddress(url.to_owned());
    let (tls, rest) = if let Some(rest) = url.strip_prefix("wss://") {
        (true, rest)
    } else if let Some(rest) = url.strip_prefix("ws://") {
        (false, rest)
    } else {
        return Err(bad());
    };
    let (authority, path) = rest.find('/').map_or((rest, "/"), |i| rest.split_at(i));
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !host.ends_with(']') || authority.starts_with('[') => {
            (host, port.parse::<u16>().map_err(|_| bad())?)
        }
        _ => (authority, if tls { 443 } else { 80 }),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() {
        return Err(bad());
    }
    Ok(Address {
        tls,
        host: host.to_owned(),
        port,
        path: path.to_owned(),
    })
}

/// Connects to the first of `targets` that answers before `deadline`, in the resolver's order
/// (`localhost` is `::1` and `127.0.0.1`, a cloud listening on one of them is found; UX review
/// S8); the last failure's words when none does.
fn connect_any(targets: &[SocketAddr], deadline: Instant) -> Result<TcpStream, String> {
    let mut last = "no address".to_owned();
    for target in targets {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        match TcpStream::connect_timeout(target, left) {
            Ok(tcp) => return Ok(tcp),
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

/// Dials `url` and finishes the WebSocket handshake; the socket reads with `poll` as timeout.
///
/// # Errors
/// [`DialError::NotEncrypted`] before any byte or name lookup for a plain address that is not
/// loopback; otherwise why the dial failed.
pub fn dial(url: &str, roots: RootCertStore, poll: Duration) -> Result<CloudSocket, DialError> {
    check_encrypted(url)?;
    let address = parse(url)?;
    let deadline = Instant::now() + DIAL_TIMEOUT;
    let unreachable = |detail: String| DialError::Unreachable {
        host: address.host.clone(),
        detail,
    };
    let handshake = |detail: String| DialError::Handshake {
        host: address.host.clone(),
        detail,
    };
    let targets: Vec<SocketAddr> = (address.host.as_str(), address.port)
        .to_socket_addrs()
        .map_err(|e| unreachable(e.to_string()))?
        .collect();
    let tcp = connect_any(&targets, deadline).map_err(unreachable)?;
    tcp.set_nodelay(true)
        .and_then(|()| tcp.set_read_timeout(Some(poll)))
        .map_err(|e| unreachable(e.to_string()))?;
    let stream = if address.tls {
        let config =
            ClientConfig::builder_with_provider(Arc::new(crate::server_tls::ring_provider()))
                .with_protocol_versions(&[&rustls::version::TLS13])
                .map_err(|e| handshake(e.to_string()))?
                .with_root_certificates(roots)
                .with_no_client_auth();
        let name = ServerName::try_from(address.host.clone())
            .map_err(|e| DialError::BadAddress(e.to_string()))?;
        let tls =
            ClientConnection::new(Arc::new(config), name).map_err(|e| handshake(e.to_string()))?;
        CloudStream::Tls(Box::new(StreamOwned::new(tls, tcp)))
    } else {
        CloudStream::Loopback(tcp)
    };
    let scheme = if address.tls { "wss" } else { "ws" };
    let request = format!(
        "{scheme}://{}:{}{}",
        if address.host.contains(':') {
            format!("[{}]", address.host)
        } else {
            address.host.clone()
        },
        address.port,
        address.path
    )
    .into_client_request()
    .map_err(|_| DialError::BadAddress(url.to_owned()))?;
    let config = WebSocketConfig::default()
        .max_frame_size(Some(CLOUD_MESSAGE_MAX))
        .max_message_size(Some(CLOUD_MESSAGE_MAX));
    let mut attempt = tungstenite::client::client_with_config(request, stream, Some(config));
    loop {
        match attempt {
            Ok((socket, _)) => return Ok(socket),
            Err(HandshakeError::Interrupted(mid)) => {
                if Instant::now() >= deadline {
                    return Err(handshake("timed out".to_owned()));
                }
                attempt = mid.handshake();
            }
            // A TLS failure (a certificate the host does not trust) is the handshake's; a
            // closed connection or an HTTP error after a valid TLS handshake is the relay
            // behind the proxy, not a certificate (UX review S7).
            Err(HandshakeError::Failure(e)) if tls_failed(&e) => {
                return Err(handshake(e.to_string()));
            }
            Err(HandshakeError::Failure(e)) => return Err(unreachable(e.to_string())),
        }
    }
}

/// Whether a WebSocket handshake failed inside TLS (rustls' error under the socket's).
fn tls_failed(error: &tungstenite::Error) -> bool {
    match error {
        tungstenite::Error::Io(io) => io
            .get_ref()
            .is_some_and(|inner| inner.downcast_ref::<rustls::Error>().is_some()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_address_to_another_computer_is_refused_before_any_byte() {
        let refused = dial(
            "ws://192.168.1.20:8787",
            RootCertStore::empty(),
            Duration::from_millis(50),
        );
        assert!(matches!(refused, Err(DialError::NotEncrypted(_))));
        assert_eq!(
            refused.err().unwrap().to_string(),
            curvyo_sync_core::NOT_ENCRYPTED_TEXT
        );
    }

    #[test]
    fn s7_only_a_failure_inside_tls_is_the_certificate() {
        let tls = tungstenite::Error::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer),
        ));
        assert!(tls_failed(&tls));
        assert!(!tls_failed(&tungstenite::Error::ConnectionClosed));
        assert!(!tls_failed(&tungstenite::Error::Io(std::io::Error::from(
            std::io::ErrorKind::ConnectionReset
        ))));
    }

    #[test]
    fn s8_every_resolved_address_is_tried_in_turn() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_at = closed.local_addr().unwrap();
        drop(closed);
        let open = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let open_at = open.local_addr().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let tcp = connect_any(&[closed_at, open_at], deadline).expect("the second address");
        assert_eq!(tcp.peer_addr().unwrap(), open_at);
        assert!(connect_any(&[closed_at], deadline).is_err());
        assert_eq!(connect_any(&[], deadline).unwrap_err(), "no address");
    }

    #[test]
    fn addresses_are_split_into_host_port_and_path() {
        let a = parse("wss://cloud.example.org").unwrap();
        assert_eq!(
            (a.tls, a.host.as_str(), a.port, a.path.as_str()),
            (true, "cloud.example.org", 443, "/")
        );
        let a = parse("ws://127.0.0.1:8787/x").unwrap();
        assert_eq!(
            (a.tls, a.host.as_str(), a.port, a.path.as_str()),
            (false, "127.0.0.1", 8787, "/x")
        );
        let a = parse("ws://[::1]:9").unwrap();
        assert_eq!((a.host.as_str(), a.port), ("::1", 9));
    }
}
