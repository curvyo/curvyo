//! The app's side of the connection: connect with a pinned key, say hello, authenticate. The
//! blocking client runs on its own thread in the app.

use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ClientKind, ConnectorMode, ControllerInfo, ErrorCode, MachineId, MachineSummary, Message,
    PROTOCOL_VERSION, Role,
};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, StreamOwned};
use tungstenite::client::IntoClientRequest as _;
use tungstenite::handshake::client::ClientHandshake;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{HandshakeError, WebSocket};

mod machines;

pub use machines::open_listed;

use crate::frames::{self, Frame, PATH, SOCKET_LIMIT};
use crate::pin_verifier::{PinMode, PinVerifier};
use crate::poll_stream::PollStream;
use crate::spki::SpkiHash;
use crate::token::Token;

/// The port a connector listens on unless told otherwise; the server's default listen port and the
/// port the app dials when the address has none.
pub const DEFAULT_PORT: u16 = 7447;

/// How long a connect, a hello and an auth may take together (Q11: 5 s).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(50);

/// Why the connector could not be used; each variant is one line of the row (Q8, Q11).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClientError {
    /// The address is none of `host`, `host:port`, `[v6]:port` or an IP literal.
    #[error("not an address: {0}")]
    BadAddress(String),
    /// Nothing listens there.
    #[error("nothing answers at {0}")]
    Unreachable(String),
    /// No answer in time.
    #[error("timed out")]
    TimedOut,
    /// The connector presents another key than the pinned one; nothing was sent.
    #[error("this connector's key changed")]
    KeyChanged {
        /// The pinned key.
        stored: SpkiHash,
        /// The key it presented.
        presented: SpkiHash,
    },
    /// The connector does not know the token (revoked).
    #[error("no longer paired")]
    NoLongerPaired,
    /// The connector is in maintenance mode and takes no login (`specs/0128` A3).
    #[error("connector in maintenance mode")]
    InMaintenance,
    /// The connector speaks another protocol version.
    #[error("protocol mismatch: app {PROTOCOL_VERSION}, connector {connector}")]
    ProtocolMismatch {
        /// The connector's version.
        connector: u32,
    },
    /// The TLS handshake failed, for example TLS 1.2 only.
    #[error("TLS failed: {0}")]
    Tls(String),
    /// The connector sent something the protocol does not allow here.
    #[error("unexpected answer: {0}")]
    Protocol(String),
    /// The connector refused a command with a `WrongState` that names its cause ("`LinuxCNC` is
    /// off"); the app shows the words. A `WrongState` with the generic sentence stays
    /// `Protocol("WrongState")`.
    #[error("refused: {text}")]
    Said {
        /// The connector's own sentence.
        text: String,
    },
    /// The connection broke.
    #[error("connection lost: {0}")]
    Io(String),
    /// The connector closed the connection before it said anything: this address holds its limit
    /// of connections that have not logged in (`specs/yccg-cloud` criterion 78).
    #[error("closed before the greeting: {0}")]
    Closed(String),
    /// No machine of the connector is picked, so nothing about a machine is sent (`specs/0177`
    /// MM13).
    #[error("no machine picked")]
    NoMachinePicked,
    /// The picked machine is not in the connector's list.
    #[error("the machine was removed")]
    MachineRemoved,
}

/// The connector's greeting.
#[derive(Debug, Clone, PartialEq)]
pub struct Greeting {
    /// Its protocol version.
    pub protocol: u32,
    /// Its program version.
    pub version: String,
    /// Its name.
    pub name: String,
    /// The controller of the machine this connection speaks to, from the last `Machines`: none
    /// before the login.
    pub controller: Option<ControllerInfo>,
    /// Its mode; `None` from a connector before `specs/0128`.
    pub mode: Option<ConnectorMode>,
    /// What its text formats take (`specs/bkdk` S1-C38); `None` from an older connector and from
    /// one whose controller takes no canonical job.
    pub formats: Option<curvyo_connector_core::Formats>,
    /// What its frames take (ADR zc4t decision 1); `None` from a connector before `specs/0140`,
    /// which never loops a frame.
    pub frame: Option<curvyo_connector_core::FrameTakes>,
}

/// One open connection, after `Hello` and `Welcome`.
pub struct Connection {
    socket: WebSocket<StreamOwned<ClientConnection, PollStream>>,
    /// What the connector said about itself.
    pub greeting: Greeting,
    /// Hash of the key it presented.
    pub spki: SpkiHash,
    /// This client's name and role, from `Authenticated` after a login or pairing.
    pub session: Option<(String, Role)>,
    /// The job list the connector sent before the first `Status` (`specs/0132` L3).
    pub job_list: Option<Message>,
    /// The connector's machines, from the last `Machines`.
    pub machines: Vec<MachineSummary>,
    /// The machine this connection speaks to.
    machine: Option<MachineId>,
    /// Whether the connector's only machine is taken without a pick: the hooks, whose connector
    /// shows them one machine. `curvyoctl` and the app pick (`specs/0177` MM13).
    takes_only: bool,
    /// What this client says it is in `Hello`.
    kind: ClientKind,
    /// The successor token a login got in `TokenRenewed` (`specs/yccg-cloud` criterion 80): the
    /// caller stores it in place of the old one, which works until the new one is used.
    pub renewed: Option<Token>,
}

fn is_idle(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(e)
        if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut))
}

/// The parts of an address: the name or IP literal, and the port (the default when absent).
fn split_address(address: &str, default_port: u16) -> Option<(String, u16)> {
    let text = address.trim();
    if let Ok(socket) = text.parse::<SocketAddr>() {
        return Some((socket.ip().to_string(), socket.port()));
    }
    if let Ok(ip) = text.parse::<IpAddr>() {
        return Some((ip.to_string(), default_port));
    }
    if let Some(v6) = text.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        return v6
            .parse::<std::net::Ipv6Addr>()
            .ok()
            .map(|ip| (ip.to_string(), default_port));
    }
    let (host, port) = match text.rsplit_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().ok().filter(|p| *p != 0)?),
        None => (text, default_port),
    };
    let name_ok = !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    name_ok.then(|| (host.to_owned(), port))
}

/// The `host:port` the connection dials, with `[..]` around a v6 literal.
fn authority(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn tcp(
    address: &str,
    default_port: u16,
    deadline: Instant,
) -> Result<(TcpStream, String), ClientError> {
    let bad = || ClientError::BadAddress(address.to_owned());
    let (host, port) = split_address(address, default_port).ok_or_else(bad)?;
    let dialled = authority(&host, port);
    // A well-formed name that does not resolve is a place nothing answers at.
    let addrs: Vec<_> = dialled
        .to_socket_addrs()
        .map_err(|_| ClientError::Unreachable(dialled.clone()))?
        .collect();
    let mut timed_out = false;
    for addr in addrs {
        let left = deadline.saturating_duration_since(Instant::now());
        match TcpStream::connect_timeout(&addr, left.max(Duration::from_millis(1))) {
            Ok(stream) => return Ok((stream, dialled)),
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => timed_out = true,
            Err(_) => {}
        }
    }
    Err(if timed_out {
        ClientError::TimedOut
    } else {
        ClientError::Unreachable(dialled)
    })
}

/// Opens a connection to `address` and greets: `host`, `host:port`, `[v6]:port`, a name (resolved)
/// or an IP literal; a missing port is [`DEFAULT_PORT`]. With [`PinMode::Expect`] nothing is sent to
/// a connector whose key differs.
///
/// # Errors
/// [`ClientError`].
pub fn connect(address: &str, mode: PinMode, timeout: Duration) -> Result<Connection, ClientError> {
    connect_on(address, DEFAULT_PORT, mode, timeout)
}

/// [`connect`] as a client of `kind`: `Hello.software` says it, and the connector's lock rule
/// reads it (ADR xw54).
///
/// # Errors
/// [`ClientError`].
pub fn connect_as(
    kind: ClientKind,
    address: &str,
    mode: PinMode,
    timeout: Duration,
) -> Result<Connection, ClientError> {
    connect_on_as(kind, address, DEFAULT_PORT, mode, timeout)
}

/// [`connect`] with another port for an address that has none (tests use a free one).
///
/// # Errors
/// [`ClientError`].
pub fn connect_on(
    address: &str,
    default_port: u16,
    mode: PinMode,
    timeout: Duration,
) -> Result<Connection, ClientError> {
    connect_on_as(ClientKind::App, address, default_port, mode, timeout)
}

/// [`connect_on`] as a client of `kind`.
///
/// # Errors
/// [`ClientError`].
pub fn connect_on_as(
    kind: ClientKind,
    address: &str,
    default_port: u16,
    mode: PinMode,
    timeout: Duration,
) -> Result<Connection, ClientError> {
    let deadline = Instant::now() + timeout;
    let (stream, address) = tcp(address, default_port, deadline)?;
    stream
        .set_read_timeout(Some(POLL))
        .and_then(|()| stream.set_nodelay(true))
        .map_err(|e| ClientError::Io(e.to_string()))?;
    let verifier = PinVerifier::new(mode);
    let provider = Arc::new(crate::server_tls::ring_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| ClientError::Tls(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::clone(&verifier) as _)
        .with_no_client_auth();
    let name =
        ServerName::try_from("curvyo-connector").map_err(|e| ClientError::Tls(e.to_string()))?;
    let tls = ClientConnection::new(Arc::new(config), name)
        .map_err(|e| ClientError::Tls(e.to_string()))?;
    let request = format!("wss://{address}{PATH}")
        .into_client_request()
        .map_err(|_| ClientError::BadAddress(address.clone()))?;
    let websocket = WebSocketConfig::default()
        .max_frame_size(Some(SOCKET_LIMIT))
        .max_message_size(Some(SOCKET_LIMIT));
    let mut attempt: Result<_, HandshakeError<ClientHandshake<_>>> =
        tungstenite::client::client_with_config(
            request,
            StreamOwned::new(tls, PollStream(stream)),
            Some(websocket),
        );
    let socket = loop {
        match attempt {
            Ok((socket, _)) => break socket,
            Err(HandshakeError::Interrupted(mid)) => {
                if Instant::now() >= deadline {
                    return Err(ClientError::TimedOut);
                }
                attempt = mid.handshake();
            }
            Err(HandshakeError::Failure(e)) => return Err(handshake_error(&e, mode, &verifier)),
        }
    };
    let mut connection = Connection {
        socket,
        greeting: Greeting {
            protocol: 0,
            version: String::new(),
            name: String::new(),
            controller: None,
            mode: None,
            formats: None,
            frame: None,
        },
        renewed: None,
        spki: verifier
            .seen()
            .ok_or_else(|| ClientError::Tls("no key was presented".to_owned()))?,
        session: None,
        job_list: None,
        machines: Vec::new(),
        machine: None,
        takes_only: true,
        kind,
    };
    connection.greet(deadline)?;
    Ok(connection)
}

fn handshake_error(
    error: &tungstenite::Error,
    mode: PinMode,
    verifier: &PinVerifier,
) -> ClientError {
    if let (PinMode::Expect(stored), Some(presented)) = (mode, verifier.seen())
        && stored != presented
    {
        return ClientError::KeyChanged { stored, presented };
    }
    if let (tungstenite::Error::Io(e), None) = (error, verifier.seen())
        && matches!(
            e.kind(),
            std::io::ErrorKind::UnexpectedEof
                | std::io::ErrorKind::ConnectionReset
                | std::io::ErrorKind::ConnectionAborted
                | std::io::ErrorKind::BrokenPipe
        )
    {
        return ClientError::Closed(e.to_string());
    }
    ClientError::Tls(error.to_string())
}

impl Connection {
    /// Sends one message.
    ///
    /// # Errors
    /// [`ClientError::Io`].
    pub fn send(&mut self, message: &Message) -> Result<(), ClientError> {
        self.send_frame(&Frame::Core(message.clone()))
    }

    /// Ends the connection with a close frame; every later send fails with [`ClientError::Io`].
    pub fn close(&mut self) {
        let _ = self.socket.close(None);
        let _ = self.socket.flush();
    }

    /// Sends one frame, of core's protocol or of this crate.
    ///
    /// # Errors
    /// [`ClientError::Io`]; [`ClientError::NoMachinePicked`] for a message about a machine on a
    /// connection of [`open_listed`] without a pick, with nothing sent.
    pub fn send_frame(&mut self, frame: &Frame) -> Result<(), ClientError> {
        let text = frames::encode_named(frame, self.address_of(frame)?)
            .map_err(|e| ClientError::Protocol(e.to_string()))?;
        self.send_text(text)
    }

    fn send_text(&mut self, text: String) -> Result<(), ClientError> {
        self.socket
            .send(tungstenite::Message::text(text))
            .map_err(|e| ClientError::Io(e.to_string()))
    }

    /// The next frame, or `None` when none arrived by `deadline`.
    ///
    /// # Errors
    /// [`ClientError::Io`] when the connection ended; [`ClientError::Protocol`] for a frame
    /// that does not decode.
    pub fn try_recv(&mut self, deadline: Instant) -> Result<Option<Frame>, ClientError> {
        loop {
            match self.socket.read() {
                Ok(tungstenite::Message::Text(text)) => {
                    if let Some(frame) = self.take(text.as_str())? {
                        return Ok(Some(frame));
                    }
                }
                Ok(tungstenite::Message::Close(_)) => {
                    return Err(ClientError::Io("closed by the connector".to_owned()));
                }
                Ok(_) => {}
                Err(e) if is_idle(&e) => {
                    if Instant::now() >= deadline {
                        return Ok(None);
                    }
                }
                Err(e) => return Err(ClientError::Io(e.to_string())),
            }
        }
    }

    /// The next frame; a timeout is an error.
    ///
    /// # Errors
    /// As [`Connection::try_recv`], and [`ClientError::TimedOut`].
    pub fn recv(&mut self, deadline: Instant) -> Result<Frame, ClientError> {
        self.try_recv(deadline)?.ok_or(ClientError::TimedOut)
    }

    /// The next message of core's protocol; a frame of this crate is an error. A `Machines`
    /// nobody asked for is noted and passed over.
    ///
    /// # Errors
    /// As [`Connection::recv`], and [`ClientError::Protocol`].
    pub fn recv_message(&mut self, deadline: Instant) -> Result<Message, ClientError> {
        loop {
            match self.recv(deadline)? {
                Frame::Core(Message::Machines { .. }) => {}
                Frame::Core(message) => return Ok(message),
                Frame::Io(_) => return Err(ClientError::Protocol("a pairing frame".to_owned())),
            }
        }
    }

    fn greet(&mut self, deadline: Instant) -> Result<(), ClientError> {
        let Message::Hello {
            protocol, version, ..
        } = self.recv_message(deadline)?
        else {
            return Err(ClientError::Protocol("no Hello".to_owned()));
        };
        if protocol != PROTOCOL_VERSION {
            return Err(ClientError::ProtocolMismatch {
                connector: protocol,
            });
        }
        self.send(&Message::Hello {
            protocol: PROTOCOL_VERSION,
            software: self.kind.software().to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            client_name: None,
            keyring_heads: Vec::new(),
        })?;
        match self.recv_message(deadline)? {
            Message::Welcome {
                connector_name,
                mode,
                ..
            } => {
                self.greeting = Greeting {
                    protocol,
                    version,
                    name: connector_name,
                    controller: None,
                    mode,
                    formats: None,
                    frame: None,
                };
                Ok(())
            }
            Message::Error {
                code: ErrorCode::UnsupportedProtocol,
                ..
            } => Err(ClientError::ProtocolMismatch {
                connector: protocol,
            }),
            other => Err(ClientError::Protocol(format!("{other:?}"))),
        }
    }

    /// Authenticates with the token; the answer is the current `Status` of the connector's
    /// machine, asked for when `Machines` arrived. The `Authenticated` before it fills
    /// [`Connection::session`].
    ///
    /// # Errors
    /// [`ClientError::NoLongerPaired`] when the connector does not know the token,
    /// [`ClientError::InMaintenance`] when it is in maintenance mode.
    pub fn auth(&mut self, token: &Token, deadline: Instant) -> Result<Message, ClientError> {
        self.send(&Message::Auth {
            token: token.to_hex().to_string(),
            member: None,
        })?;
        self.logged_in(deadline)
    }

    /// Sends one request and returns its answer, an `Error` included; pushed `Status`, `Welcome`,
    /// `Machines` and `Authenticated` frames on the way are skipped (addendum D14).
    ///
    /// # Errors
    /// [`ClientError`] when the connection fails or nothing answers by `deadline`.
    pub fn request(
        &mut self,
        message: &Message,
        deadline: Instant,
    ) -> Result<Message, ClientError> {
        self.send(message)?;
        let asks_machines = *message == Message::GetMachines;
        loop {
            match self.recv(deadline)? {
                Frame::Core(Message::Machines { .. }) if !asks_machines => {}
                Frame::Core(Message::Authenticated { client_name, role }) => {
                    self.session = Some((client_name, role));
                }
                Frame::Core(
                    Message::Status { .. } | Message::Welcome { .. } | Message::JobList { .. },
                )
                | Frame::Io(_) => {}
                Frame::Core(answer) => return Ok(answer),
            }
        }
    }
}

/// Connects to a paired connector: the pinned key, then the token. Returns the connection and the
/// connector's current `Status`.
///
/// # Errors
/// [`ClientError`]: `KeyChanged` before any token is sent, `NoLongerPaired` for a revoked token.
pub fn open_paired(
    address: &str,
    spki: SpkiHash,
    token: &Token,
    timeout: Duration,
) -> Result<(Connection, Message), ClientError> {
    open_paired_on(address, DEFAULT_PORT, spki, token, timeout)
}

/// [`open_paired`] with another port for an address that has none (tests use a free one).
///
/// # Errors
/// [`ClientError`].
pub fn open_paired_on(
    address: &str,
    default_port: u16,
    spki: SpkiHash,
    token: &Token,
    timeout: Duration,
) -> Result<(Connection, Message), ClientError> {
    open_paired_on_as(ClientKind::App, address, default_port, spki, token, timeout)
}

/// [`open_paired`] as a client of `kind`.
///
/// # Errors
/// [`ClientError`].
pub fn open_paired_as(
    kind: ClientKind,
    address: &str,
    spki: SpkiHash,
    token: &Token,
    timeout: Duration,
) -> Result<(Connection, Message), ClientError> {
    open_paired_on_as(kind, address, DEFAULT_PORT, spki, token, timeout)
}

fn open_paired_on_as(
    kind: ClientKind,
    address: &str,
    default_port: u16,
    spki: SpkiHash,
    token: &Token,
    timeout: Duration,
) -> Result<(Connection, Message), ClientError> {
    let deadline = Instant::now() + timeout;
    let mut connection =
        connect_on_as(kind, address, default_port, PinMode::Expect(spki), timeout)?;
    let status = connection.auth(token, deadline)?;
    Ok((connection, status))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str) -> Option<(String, u16)> {
        split_address(text, DEFAULT_PORT)
    }

    #[test]
    fn an_address_without_a_port_gets_the_default_port() {
        assert_eq!(split("127.0.0.1"), Some(("127.0.0.1".to_owned(), 7447)));
        assert_eq!(split("workshop"), Some(("workshop".to_owned(), 7447)));
        assert_eq!(split("::1"), Some(("::1".to_owned(), 7447)));
        assert_eq!(split("[::1]"), Some(("::1".to_owned(), 7447)));
    }

    #[test]
    fn host_port_and_v6_port_forms_keep_their_port() {
        assert_eq!(split("10.0.0.2:9000"), Some(("10.0.0.2".to_owned(), 9000)));
        assert_eq!(
            split("shop.local:9000"),
            Some(("shop.local".to_owned(), 9000))
        );
        assert_eq!(split("[::1]:9000"), Some(("::1".to_owned(), 9000)));
        assert_eq!(authority("::1", 9000), "[::1]:9000");
    }

    #[test]
    fn what_is_no_address_is_refused() {
        for text in [
            "",
            " ",
            "host:",
            "host:0",
            "host:99999",
            "a b",
            "[::1",
            "[host]:1",
            "a:b:c",
            "ho_st",
        ] {
            assert_eq!(split(text), None, "{text:?}");
        }
    }
}
