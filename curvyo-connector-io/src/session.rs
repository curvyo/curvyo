//! One connection of the connector: the peer check, TLS, the WebSocket, the hello, the access
//! gate, login and pairing, and the relay of messages to the hub.

mod addons;
mod channel;
#[cfg(test)]
mod gate_tests;
mod jog_arm;
#[cfg(test)]
mod lock_tests;
mod login;
mod machine_config;
mod motion;
mod owner;
mod pairing;
mod service;
mod socket;
mod tool_table;

pub(crate) use channel::{ChannelPipe, CloudPeer, serve_channel};
use socket::Socket;

use std::net::{IpAddr, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ArmChange, ClientKind, ErrorCode, Handshake, Message, Mode, Outcome, PROTOCOL_VERSION, Peer,
    admit, is_host_local, refusal,
};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use tungstenite::HandshakeError;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::protocol::WebSocketConfig;

use crate::frames::{self, Frame, PATH, RefusalReason, SOCKET_LIMIT};
use crate::hub::{Hub, Origin};
use crate::maintenance::is_local;
use crate::poll_stream::PollStream;
use crate::spake::SessionKey;
use crate::status_limit::StatusLimiter;

/// How long the TLS and WebSocket handshakes and the first frame may take.
const FIRST_FRAME: Duration = Duration::from_secs(10);
/// How long a pairing exchange may wait for the app's next frame.
const PAIRING_IDLE: Duration = Duration::from_secs(10);
/// How long a connection that is neither authenticated nor pairing may stay silent.
const UNAUTHENTICATED_IDLE: Duration = Duration::from_secs(10);
/// The read timeout: how often the loop looks at the status channel.
const POLL: Duration = Duration::from_millis(50);
/// The number of the next connection; `0` is the host's own (`Hub::jog`).
static NEXT_CONNECTION: AtomicU64 = AtomicU64::new(1);
/// The longest `client_name`.
const MAX_NAME: usize = 64;

struct Pairing {
    key: SessionKey,
    client_name: String,
    deadline: Instant,
}

struct Session {
    hub: Arc<Hub>,
    handshake: Handshake,
    greeted: bool,
    updates: Option<Receiver<Message>>,
    limiter: StatusLimiter,
    pairing: Option<Pairing>,
    /// The jobs this connection announced.
    submitted: Vec<uuid::Uuid>,
    /// When the last frame came in.
    last_frame: Instant,
    /// The logged-in client: its name and role.
    peer: Option<Peer>,
    /// The address the connection came from.
    peer_ip: IpAddr,
    /// What the client said it is in `Hello` (an app until it says otherwise), and whether the
    /// connection is from the connector's own host (ADR xw54).
    origin: Origin,
    /// Set by a revoke of this client: the connection closes at its next turn (A11).
    close: Option<Arc<AtomicBool>>,
    /// The hub's maintenance epoch this connection was greeted in; it closes when it moves (A6).
    maintenance_epoch: Option<u64>,
    /// This connection started a held jog and has not released it: closing ends it (J4).
    holding: bool,
    /// This connection's number, unique in the process: a hold belongs to one connection.
    connection: u64,
    /// The answer of a `ReadSettings` this connection waits for.
    read_wait: Option<Receiver<Message>>,
    /// The fire step this connection asked for and waits to see end (ADR p4a3 decision 10).
    fire_wait: Option<Receiver<Message>>,
    /// The answer of a `WriteSettings` this connection waits for.
    write_wait: Option<Receiver<Message>>,
    /// The answer of a `ReadPoints` or `SetPoint` this connection waits for.
    points_wait: Option<Receiver<Message>>,
    /// The cause of a pin word the controller refused, for the `SetOutput` this connection sent.
    output_wait: Option<Receiver<Message>>,
    /// The tasks this connection follows once it asked for them.
    service_updates: Option<Receiver<Message>>,
    /// The config pushes of a connection that sent `GetMachineConfig`.
    config_updates: Option<Receiver<Message>>,
    /// The tool table pushes of a connection that sent `GetToolTable`.
    tool_table_updates: Option<Receiver<Message>>,
    /// The client asked for the units form of the maintenance tasks (MM11).
    service_units: bool,
    /// The add-ons this connection follows once it sent `GetAddons` (ADR gy9m R8).
    addon_updates: Option<Receiver<Message>>,
    /// Its place in the listener's slot table; `None` for a connection served without one.
    place: Option<crate::server_accept::Place>,
    /// The member behind a channel through the cloud; `None` on the LAN.
    cloud: Option<CloudPeer>,
    /// The enrolment this connection started (`specs/yccg-cloud` adrs.md §d.2.4).
    enrolment: Option<crate::cloud::Enrolment>,
    /// A channel peer's `Hello.keyring_heads` (§d.2.7).
    cloud_heads: Vec<[u8; 32]>,
}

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
    hub: Arc<Hub>,
    shutdown: &AtomicBool,
) {
    serve_in(stream, peer_ip, tls, hub, shutdown, None);
}

/// [`serve`] holding `place` in the slot table: unauthenticated, the connection is cut at the
/// place's deadline (10 s after accept, the TLS handshake included, `specs/yccg-cloud` criterion
/// 78); an authentication the table has no place for is answered `Busy` and closed.
pub(crate) fn serve_in(
    stream: TcpStream,
    peer_ip: IpAddr,
    tls: &Arc<ServerConfig>,
    hub: Arc<Hub>,
    shutdown: &AtomicBool,
    place: Option<crate::server_accept::Place>,
) {
    let maintenance = matches!(hub.access_mode(Instant::now()), Mode::Maintenance { .. });
    if maintenance && !is_local(peer_ip) {
        return;
    }
    if stream.set_read_timeout(Some(POLL)).is_err() || stream.set_nodelay(true).is_err() {
        return;
    }
    let local = stream
        .local_addr()
        .is_ok_and(|arrived| is_host_local(peer_ip, arrived.ip()));
    let Ok(connection) = ServerConnection::new(Arc::clone(tls)) else {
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
        StreamOwned::new(connection, PollStream(stream)),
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
        hub,
        peer_ip,
        Origin {
            kind: ClientKind::App,
            local,
        },
        place,
    );
    session
        .hub
        .debug_notice(format!("Connection from {peer_ip} opened"));
    session.run(&mut Socket::Tls(Box::new(socket)), deadline, shutdown);
    session.hub.debug_notice(match &session.peer {
        Some(peer) => format!("Connection from {peer_ip} closed ({})", peer.name),
        None => format!("Connection from {peer_ip} closed"),
    });
    session.end();
}

impl Session {
    fn new(
        hub: Arc<Hub>,
        peer_ip: IpAddr,
        origin: Origin,
        place: Option<crate::server_accept::Place>,
    ) -> Self {
        Self {
            hub,
            handshake: Handshake::new(),
            greeted: false,
            updates: None,
            limiter: StatusLimiter::default(),
            pairing: None,
            submitted: Vec::new(),
            last_frame: Instant::now(),
            peer: None,
            peer_ip,
            origin,
            close: None,
            maintenance_epoch: None,
            holding: false,
            connection: NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed),
            read_wait: None,
            fire_wait: None,
            write_wait: None,
            points_wait: None,
            output_wait: None,
            enrolment: None,
            cloud_heads: Vec::new(),
            service_updates: None,
            config_updates: None,
            tool_table_updates: None,
            service_units: false,
            addon_updates: None,
            place,
            cloud: None,
        }
    }

    /// What the end of a connection undoes: a job still arriving, a fire step, a held jog, an
    /// input hook, a pairing in flight.
    fn end(&mut self) {
        let session = self;
        if !session.submitted.is_empty() {
            session
                .hub
                .client_disconnected(&session.submitted, Instant::now());
        }
        // A closed connection that holds a looped frame stops it at once (ADR zc4t decision 3).
        session
            .hub
            .frame_loop_gone(session.connection, Instant::now());
        if let Some(peer) = &session.peer {
            // A closed connection ends the fire step it started at once (ADR p4a3 decision 10).
            session
                .hub
                .fire_gone(session.connection, peer, Instant::now());
        }
        if session.holding
            && session.hub.holds_jog(session.connection)
            && let Some(peer) = &session.peer
        {
            // A closed connection ends the hold it started at once (`specs/0118` criterion 18).
            let _ = session
                .hub
                .jog_on(session.connection, Message::JogStop, peer, Instant::now());
        }
        if session.peer.as_ref().is_some_and(|p| p.hook) {
            session.hub.hook_gone(Instant::now());
        }
        if session.pairing.take().is_some() {
            session.hub.pair_failed();
        }
    }
}

/// Whether a connection without a session has been silent for `limit` (a pure check, so the
/// timing is tested without waiting).
fn silent_too_long(
    authenticated_or_pairing: bool,
    last_frame: Instant,
    now: Instant,
    limit: Duration,
) -> bool {
    !authenticated_or_pairing && now.saturating_duration_since(last_frame) >= limit
}

fn is_idle(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(e)
        if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut))
}

/// The messages a settings write in flight holds back: they make the controller move or stream.
fn starts_motion_or_job(message: &Message) -> bool {
    matches!(
        message,
        Message::Start { .. }
            | Message::Resume { .. }
            | Message::RestartFromLine { .. }
            | Message::Home
            | Message::Jog { .. }
            | Message::JogBy { .. }
            | Message::JogKeep
            | Message::MovePath { .. }
            | Message::FireTest { .. }
            | Message::Probe { .. }
            | Message::GoToPoint { .. }
            | Message::SetZero { .. }
    )
}

/// A start through the cloud that waits while the peer's keyring is ahead (adrs.md §d.2.7):
/// every start of a job or a motion and a job's continuation (framing and focus are refused on
/// a channel anyway); never Stop, Pause or a status read.
fn waits_for_keyring(message: &Message) -> bool {
    starts_motion_or_job(message)
        || matches!(
            message,
            Message::ConfirmChangeRow { .. } | Message::RetryChange | Message::ContinueJob { .. }
        )
}

fn send_frame(socket: &mut Socket, frame: &Frame) -> bool {
    match frames::encode(frame) {
        Ok(text) => socket.send(tungstenite::Message::text(text)).is_ok(),
        Err(_) => false,
    }
}

fn send(socket: &mut Socket, message: Message) -> bool {
    send_frame(socket, &Frame::Core(message))
}

fn error(code: ErrorCode, text: &str) -> Message {
    Message::Error {
        code,
        message: text.to_owned(),
    }
}

impl Session {
    fn run(&mut self, socket: &mut Socket, first_frame: Instant, shutdown: &AtomicBool) {
        let hello = Message::Hello {
            protocol: PROTOCOL_VERSION,
            software: "curvyo-connector-server".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            client_name: None,
            keyring_heads: Vec::new(),
        };
        if !send(socket, hello) {
            return;
        }
        while !shutdown.load(Ordering::Relaxed) {
            let keep = match socket.read() {
                // A revoked client or a maintenance connection after the setup takes nothing more.
                Ok(tungstenite::Message::Text(_)) if self.must_close() => false,
                Ok(tungstenite::Message::Text(text)) => {
                    self.last_frame = Instant::now();
                    self.on_text(socket, text.as_str())
                }
                Ok(tungstenite::Message::Binary(_)) => send(
                    socket,
                    error(
                        ErrorCode::Malformed,
                        "Frames are text, one JSON object each.",
                    ),
                ),
                Ok(tungstenite::Message::Close(_)) => false,
                Ok(_) => true,
                Err(e) if is_idle(&e) => true,
                Err(_) => false,
            };
            let now = Instant::now();
            if !keep
                || !self.flush_statuses(socket, now)
                || self.timed_out(socket, first_frame, now)
            {
                break;
            }
        }
        let _ = socket.close();
        let _ = socket.flush();
    }

    fn timed_out(&mut self, socket: &mut Socket, first_frame: Instant, now: Instant) -> bool {
        if !self.greeted && now >= first_frame {
            return true;
        }
        if self.must_close() {
            return true;
        }
        let cut = self
            .place
            .as_ref()
            .and_then(crate::server_accept::Place::deadline);
        if self.peer.is_none() && cut.is_some_and(|cut| now >= cut) {
            return true;
        }
        let has_session = self.updates.is_some() || self.pairing.is_some();
        if silent_too_long(has_session, self.last_frame, now, UNAUTHENTICATED_IDLE) {
            return true;
        }
        if self.pairing.as_ref().is_some_and(|p| now >= p.deadline) {
            self.pairing = None;
            let left = self.hub.pair_failed();
            return !self.pair_refused(socket, RefusalReason::WrongCode, left);
        }
        false
    }

    /// Whether a revoke of this client or the end of maintenance mode closes the connection.
    fn must_close(&self) -> bool {
        self.close
            .as_ref()
            .is_some_and(|c| c.load(Ordering::Relaxed))
            || self
                .maintenance_epoch
                .is_some_and(|epoch| epoch != self.hub.epoch())
    }

    fn flush_statuses(&mut self, socket: &mut Socket, now: Instant) -> bool {
        if let Some(wait) = &self.fire_wait
            && let Ok(answer) = wait.try_recv()
        {
            self.fire_wait = None;
            if !send(socket, answer) {
                return false;
            }
        }
        if let Some(wait) = &self.read_wait
            && let Ok(answer) = wait.try_recv()
        {
            self.read_wait = None;
            if !send(socket, answer) {
                return false;
            }
        }
        if let Some(wait) = &self.write_wait
            && let Ok(answer) = wait.try_recv()
        {
            self.write_wait = None;
            if !send(socket, answer) {
                return false;
            }
        }
        if let Some(wait) = &self.points_wait
            && let Ok(answer) = wait.try_recv()
        {
            self.points_wait = None;
            if !send(socket, answer) {
                return false;
            }
        }
        if let Some(wait) = &self.output_wait {
            match wait.try_recv() {
                Ok(answer) => {
                    self.output_wait = None;
                    if !send(socket, answer) {
                        return false;
                    }
                }
                // the controller said ok (shown as `Addons.pins`) or was lost: nothing to tell
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.output_wait = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if !self.flush_enrolment(socket) {
            return false;
        }
        if let Some(updates) = &self.updates {
            while let Ok(message) = updates.try_recv() {
                if matches!(message, Message::Welcome { .. } | Message::JobList { .. }) {
                    // A changed controller and every change of the list go out at once, in
                    // order, before the status that follows.
                    if !send(socket, message) {
                        return false;
                    }
                } else {
                    self.limiter.push(message);
                }
            }
        }
        if !self.flush_service(socket)
            || !self.flush_machine_config(socket)
            || !self.flush_tool_table(socket)
            || !self.flush_addons(socket)
        {
            return false;
        }
        match self.limiter.due(now) {
            Some(status) => send(socket, self.addon_form(status)),
            None => true,
        }
    }

    /// Returns false when the connection is to be closed.
    fn on_text(&mut self, socket: &mut Socket, text: &str) -> bool {
        match frames::decode(text) {
            Err(e) => send(socket, e.to_error_message()),
            Ok(Frame::Core(message)) => self.on_core(socket, message),
            Ok(Frame::Io(frame)) if !self.greeted => {
                let _ = frame;
                let _ = send(
                    socket,
                    error(ErrorCode::HelloRequired, "The first message must be Hello."),
                );
                false
            }
            Ok(Frame::Io(_)) if self.cloud.is_some() => send(
                socket,
                error(
                    ErrorCode::UnknownType,
                    "This message is not taken through the cloud.",
                ),
            ),
            Ok(Frame::Io(frame)) => self.on_io(socket, frame),
        }
    }

    fn on_core(&mut self, socket: &mut Socket, message: Message) -> bool {
        match self.handshake.on_message(&message) {
            Outcome::Hello => {
                self.greeted = true;
                if let Message::Hello { software, .. } = &message {
                    self.origin.kind = ClientKind::from_software(software);
                }
                if matches!(
                    self.hub.access_mode(Instant::now()),
                    Mode::Maintenance { .. }
                ) {
                    self.maintenance_epoch = Some(self.hub.epoch());
                }
                let mut welcome = self.hub.welcome();
                if self.cloud.is_some()
                    && let Message::Welcome { cloud, .. } = &mut welcome
                {
                    *cloud = Some(self.hub.welcome_cloud());
                }
                return send(socket, welcome) && self.cloud_hello(socket, &message);
            }
            Outcome::Close(reply) => {
                let _ = send(socket, reply);
                return false;
            }
            Outcome::Closed => return false,
            Outcome::Pass => {}
        }
        if let Some(keep) = self.refuse_on_channel(socket, &message) {
            return keep;
        }
        let role = self.peer.as_ref().map(|p| p.role);
        if let Err(code) = admit(self.hub.access_mode(Instant::now()), role, &message) {
            if role.is_none()
                && code == ErrorCode::OwnerRequired
                && matches!(message, Message::ApplyConfig { .. })
            {
                self.hub.setup_refused(self.peer_ip);
            }
            return send(socket, refusal(code));
        }
        match message {
            Message::Auth { token, member, .. } => self.on_auth(socket, &token, member.as_deref()),
            Message::ApplyConfig {
                config,
                client_name,
            } => self.on_apply(socket, config, &client_name),
            Message::ListPorts => send(
                socket,
                Message::Ports {
                    paths: self.hub.ports(),
                },
            ),
            Message::Hello { .. } | Message::Pair { .. } => send(
                socket,
                error(
                    ErrorCode::UnexpectedMessage,
                    "The connector does not accept this message.",
                ),
            ),
            other => match self.peer.clone() {
                None => send(socket, refusal(ErrorCode::PairingRequired)),
                Some(peer) => self.on_logged_in(socket, other, &peer),
            },
        }
    }

    /// A start that cannot be taken now: the peer's keyring is ahead (§d.2.7) or settings are
    /// being written.
    fn start_refusal(&self, message: &Message) -> Option<Message> {
        if self.cloud.is_some()
            && waits_for_keyring(message)
            && !self.hub.cloud_holds(&self.cloud_heads)
        {
            // The peer named a keyring head this connector lacks; the app hands the entries
            // over (`KeyringEntries`) and repeats the start once.
            return Some(error(
                ErrorCode::KeyringBehind,
                "This machine waits for your latest change.",
            ));
        }
        // A start or a move between two setting lines would take their `ok`s.
        (starts_motion_or_job(message) && self.hub.settings_write_in_flight()).then(|| {
            error(
                ErrorCode::WrongState,
                "Settings are being written; try again in a moment.",
            )
        })
    }

    #[allow(clippy::too_many_lines)] // one flat table of messages
    fn on_logged_in(&mut self, socket: &mut Socket, message: Message, peer: &Peer) -> bool {
        let now = Instant::now();
        if let Some(answer) = self.hub.stop_only_answer(&message, now) {
            return send(socket, answer);
        }
        if let Some(refusal) = self.start_refusal(&message) {
            return send(socket, refusal);
        }
        match message {
            Message::Home
            | Message::Jog { .. }
            | Message::JogBy { .. }
            | Message::JogKeep
            | Message::JogStop
            | Message::MovePath { .. }
            | Message::FireTest { .. }
            | Message::Probe { .. }
            | Message::SetZero { .. }
            | Message::GoToPoint { .. } => self.on_motion(socket, message, peer, now),
            Message::SetOutput { output, value } => {
                self.on_set_output(socket, (output, value), peer, now)
            }
            Message::ReadSettings => match self.hub.read_settings(now) {
                crate::hub::ReadStart::Answer(answer) => send(socket, *answer),
                crate::hub::ReadStart::Wait(receiver) => {
                    self.read_wait = Some(receiver);
                    true
                }
            },
            Message::ReadPoints => match self.hub.read_points(now) {
                crate::hub::PointsStart::Answer(answer) => send(socket, *answer),
                crate::hub::PointsStart::Wait(receiver) => {
                    self.points_wait = Some(receiver);
                    true
                }
            },
            Message::SetPoint { key, how } => match self.hub.set_point(key, how, &peer.name, now) {
                crate::hub::PointsStart::Answer(answer) => send(socket, *answer),
                crate::hub::PointsStart::Wait(receiver) => {
                    self.points_wait = Some(receiver);
                    true
                }
            },
            Message::WriteSettings {
                rows,
                reason,
                file_base,
            } => self.on_write_settings(socket, (rows, reason, file_base), peer, now),
            Message::LockSettings { keys, all } => {
                send(socket, self.hub.lock_settings(keys, all, peer, self.origin))
            }
            Message::UnlockSettings { keys, all } => send(
                socket,
                self.hub.unlock_settings(keys, all, peer, self.origin),
            ),
            Message::GetSettingsLocks => send(socket, self.hub.settings_locks()),
            Message::ArmJog => self.on_arm(socket, ArmChange::Arm, peer),
            Message::DisarmJog => self.on_arm(socket, ArmChange::Disarm, peer),
            Message::GetJogArm => self.on_arm(socket, ArmChange::Status, peer),
            Message::GetServiceTasks { .. }
            | Message::AddServiceTask { .. }
            | Message::EditServiceTask { .. }
            | Message::RemoveServiceTask { .. }
            | Message::MarkServiceDone { .. } => self.on_service(socket, message, peer),
            Message::GetMachineConfig | Message::SetMachineConfig { .. } => {
                self.on_machine_config(socket, message, peer)
            }
            Message::GetToolTable | Message::SetToolTable { .. } => {
                self.on_tool_table(socket, message, peer)
            }
            Message::GetAddons => self.on_get_addons(socket),
            Message::GetCloud => send(socket, self.hub.cloud()),
            Message::KeyringEntries { entries } => self.on_keyring_entries(socket, &entries),
            Message::Unlock => {
                let status = self.hub.unlock(peer, now);
                self.limiter.answered(now);
                send(socket, status)
            }
            owner_call @ (Message::GetConfig
            | Message::IssueCode { .. }
            | Message::ListClients
            | Message::RevokeClient { .. }
            | Message::GetLog { .. }
            | Message::GetLogSince { .. }
            | Message::Rotate
            | Message::Enrol { .. }
            | Message::CancelEnrol
            | Message::Reset { .. }
            | Message::Shutdown { .. }) => self.on_owner_call(socket, owner_call, peer),
            frame_loop if crate::hub::is_frame_loop(&frame_loop) => {
                if let Message::SubmitJob { job_id, .. } = &frame_loop {
                    self.submitted.push(*job_id);
                }
                let answers = self
                    .hub
                    .frame_loop_on(self.connection, frame_loop, peer, now);
                answers
                    .into_iter()
                    .all(|m| send(socket, self.addon_form(m)))
            }
            other => {
                if let Message::SubmitJob { job_id, kind, .. } = &other {
                    self.submitted.push(*job_id);
                    // A frame that lights the laser runs under the lease of this connection.
                    if *kind == curvyo_connector_core::JobKind::Frame {
                        self.hub.note_frame(self.connection, *job_id);
                    }
                }
                let answers = self.hub.handle_message(other, peer, now);
                if answers.iter().any(|m| matches!(m, Message::Status { .. })) {
                    self.limiter.answered(now);
                }
                answers
                    .into_iter()
                    .all(|m| send(socket, self.addon_form(m)))
            }
        }
    }

    /// `SetOutput`: a refusal at once, a pin's cause when the controller answers.
    fn on_set_output(
        &mut self,
        socket: &mut Socket,
        (output, value): (u16, u8),
        peer: &Peer,
        now: Instant,
    ) -> bool {
        match self.hub.set_output(output, value, peer, now) {
            crate::hub::OutputStart::Done(answers) => answers.into_iter().all(|m| send(socket, m)),
            crate::hub::OutputStart::Wait(receiver) => {
                self.output_wait = Some(receiver);
                true
            }
        }
    }

    /// `WriteSettings`: the rows are checked, then the hub takes them (or answers at once).
    fn on_write_settings(
        &mut self,
        socket: &mut Socket,
        (rows, reason, file_base): (
            Vec<curvyo_connector_core::SettingWrite>,
            Option<curvyo_connector_core::WriteReason>,
            Option<curvyo_connector_core::ini::FileHash>,
        ),
        peer: &Peer,
        now: Instant,
    ) -> bool {
        if let Err(e) = curvyo_connector_core::check_rows(&rows) {
            return send(socket, error(ErrorCode::Malformed, &e.to_string()));
        }
        match self
            .hub
            .write_settings(rows, reason, file_base, &peer.name, now)
        {
            crate::hub::WriteStart::Answer(answer) => send(socket, *answer),
            crate::hub::WriteStart::Wait(receiver) => {
                self.write_wait = Some(receiver);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_connection_without_a_session_is_closed_after_the_limit() {
        let base = Instant::now();
        let limit = Duration::from_secs(10);
        let just_before = base + Duration::from_millis(9_999);
        let at_limit = base + limit;
        assert!(!silent_too_long(false, base, just_before, limit));
        assert!(silent_too_long(false, base, at_limit, limit));
        // Authenticated or pairing connections have their own rules.
        assert!(!silent_too_long(
            true,
            base,
            base + Duration::from_secs(100),
            limit
        ));
        // A frame resets the clock.
        assert!(!silent_too_long(false, at_limit, at_limit, limit));
    }
}
