//! One connection of the connector, from its peer check to the relay of its messages to the
//! connector and its machines.

mod accept;
mod addons;
mod answers;
mod channel;
#[cfg(test)]
mod gate_tests;
mod jog_arm;
#[cfg(test)]
mod lock_tests;
mod login;
mod machine;
mod machine_config;
mod machines;
mod motion;
mod owner;
mod pairing;
mod service;
mod socket;
mod tool_table;
mod waits;

pub(crate) use answers::named_by;
use answers::{error, not_accepted, send, send_frame};
pub(crate) use channel::{ChannelPipe, CloudPeer, serve_channel};
use machine::MachinePart;
use socket::Socket;

#[cfg(test)]
pub use accept::serve;
pub(crate) use accept::serve_in;
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ClientKind, ErrorCode, Handshake, MachineId, MachineSummary, Message, Mode, Outcome,
    PROTOCOL_VERSION, Peer, Scope, admit, refusal, resolve_machine, scope,
};

use crate::connector::Connector;
use crate::frames::{self, Frame, RefusalReason};
use crate::hub::Origin;
use crate::spake::SessionKey;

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
    connector: Arc<Connector>,
    /// The connection's number, unique in the process.
    connection: u64,
    /// One part for each machine of the connector, brought in step with it at each turn.
    machines: Vec<MachinePart>,
    handshake: Handshake,
    greeted: bool,
    /// The last `Machines` this session sent.
    machines_sent: Option<Vec<MachineSummary>>,
    /// When the machines are looked at again.
    machines_due: Instant,
    pairing: Option<Pairing>,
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
    /// The connector's maintenance epoch this connection was greeted in; it closes when it moves (A6).
    maintenance_epoch: Option<u64>,
    /// Its place in the listener's slot table; `None` for a connection served without one.
    place: Option<crate::server_accept::Place>,
    /// The member behind a channel through the cloud; `None` on the LAN.
    cloud: Option<CloudPeer>,
    /// The enrolment this connection started (`specs/yccg-cloud` adrs.md §d.2.4).
    enrolment: Option<crate::cloud::Enrolment>,
    /// A channel peer's `Hello.keyring_heads` (§d.2.7).
    cloud_heads: Vec<[u8; 32]>,
}

impl Session {
    fn new(
        connector: Arc<Connector>,
        peer_ip: IpAddr,
        origin: Origin,
        place: Option<crate::server_accept::Place>,
    ) -> Self {
        let connection = NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed);
        let machines = connector
            .hubs()
            .into_iter()
            .map(|hub| MachinePart::new(hub, connection))
            .collect();
        Self {
            connector,
            connection,
            machines,
            handshake: Handshake::new(),
            greeted: false,
            machines_sent: None,
            machines_due: Instant::now(),
            pairing: None,
            last_frame: Instant::now(),
            peer: None,
            peer_ip,
            origin,
            close: None,
            maintenance_epoch: None,
            enrolment: None,
            cloud_heads: Vec::new(),
            place,
            cloud: None,
        }
    }

    /// Whether the connection gets the events of a machine.
    fn follows(&self) -> bool {
        self.machines.iter().any(|part| part.updates.is_some())
    }

    /// The client was answered at `now`: the next status waits its time.
    fn answered(&mut self, now: Instant) {
        for part in &mut self.machines {
            part.limiter.answered(now);
        }
    }

    /// What the end of a connection undoes: its hold on each machine, a pairing in flight.
    fn end(&mut self) {
        for part in &mut self.machines {
            part.end(self.peer.as_ref());
        }
        if self.pairing.take().is_some() {
            self.connector.pair_failed();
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
        let has_session = self.peer.is_some() || self.pairing.is_some();
        if silent_too_long(has_session, self.last_frame, now, UNAUTHENTICATED_IDLE) {
            return true;
        }
        if self.pairing.as_ref().is_some_and(|p| now >= p.deadline) {
            self.pairing = None;
            let left = self.connector.pair_failed();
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
                .is_some_and(|epoch| epoch != self.connector.epoch())
    }

    fn flush_statuses(&mut self, socket: &mut Socket, now: Instant) -> bool {
        self.meet_new_machines();
        // Asked before the waits: a machine that is gone by now has told all it owed.
        let hubs = self.connector.hubs();
        for part in &mut self.machines {
            // What was waited for was asked about the machine.
            socket.machine = Some(part.hub.machine_id());
            socket.request = socket.machine;
            let waited = part.flush_waits(socket);
            socket.request = None;
            if !waited {
                return false;
            }
        }
        self.machines
            .retain(|part| hubs.iter().any(|hub| Arc::ptr_eq(hub, &part.hub)));
        if !self.flush_machines(socket, now) || !self.flush_enrolment(socket) {
            return false;
        }
        let mut welcomed = None;
        self.machines.iter_mut().all(|part| {
            socket.machine = Some(part.hub.machine_id());
            part.flush(socket, &mut welcomed, now)
        })
    }

    /// Returns false when the connection is to be closed.
    fn on_text(&mut self, socket: &mut Socket, text: &str) -> bool {
        let decoded = frames::decode_named(text);
        let (named, frame) = match decoded {
            Ok(decoded) => (decoded.machine, Ok(decoded.frame)),
            Err(e) => (None, Err(e)),
        };
        match frame {
            Err(e) => send(socket, e.to_error_message()),
            Ok(Frame::Core(message)) => {
                let keep = self.on_core(socket, message, named);
                socket.request = None;
                keep
            }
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

    fn on_core(&mut self, socket: &mut Socket, message: Message, named: Option<MachineId>) -> bool {
        match self.handshake.on_message(&message) {
            Outcome::Hello => {
                self.greeted = true;
                if let Message::Hello { software, .. } = &message {
                    self.origin.kind = ClientKind::from_software(software);
                }
                if matches!(
                    self.connector.access_mode(Instant::now()),
                    Mode::Maintenance { .. }
                ) {
                    self.maintenance_epoch = Some(self.connector.epoch());
                }
                let mut welcome = self.connector.welcome();
                if self.cloud.is_some()
                    && let Message::Welcome { cloud, .. } = &mut welcome
                {
                    *cloud = Some(self.connector.welcome_cloud());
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
        // Before the login nothing about machines is told.
        let machine = (scope(&message) == Scope::Machine).then(|| {
            let ids = self.connector.machine_ids(self.peer.as_ref());
            resolve_machine(named, &ids)
        });
        if let Some(machine) = &machine {
            socket.request = named.or(self.peer.as_ref().and(machine.ok()));
        }
        let role = self.peer.as_ref().map(|p| p.role);
        let mode = self.connector.access_mode(Instant::now());
        if let Err(code) = admit(mode, role, &message) {
            if role.is_none()
                && code == ErrorCode::OwnerRequired
                && matches!(message, Message::ApplyConfig { .. })
            {
                self.connector.setup_refused(self.peer_ip);
            }
            return send(socket, refusal(code));
        }
        match (machine, self.peer.clone()) {
            (None, _) => self.on_connector_message(socket, message),
            (Some(_), None) => send(socket, refusal(ErrorCode::PairingRequired)),
            (Some(Err(code)), Some(_)) => send(socket, refusal(code)),
            (Some(Ok(id)), Some(peer)) => self.on_machine_message(socket, id, message, &peer),
        }
    }

    /// A message of the logged-in `peer` about the machine `id`.
    fn on_machine_message(
        &mut self,
        socket: &mut Socket,
        id: MachineId,
        message: Message,
        peer: &Peer,
    ) -> bool {
        if self.cloud.is_some()
            && waits_for_keyring(&message)
            && !self.connector.cloud_holds(&self.cloud_heads)
        {
            // The peer named a keyring head this connector lacks; the app hands the entries
            // over (`KeyringEntries`) and repeats the start once.
            let text = "This machine waits for your latest change.";
            return send(socket, error(ErrorCode::KeyringBehind, text));
        }
        self.meet_new_machines();
        let part = self
            .machines
            .iter_mut()
            .find(|part| part.hub.machine_id() == id);
        let Some(part) = part else {
            return send(socket, refusal(ErrorCode::UnknownMachine));
        };
        socket.machine = Some(id);
        part.on_message(socket, message, peer, self.origin)
    }

    /// A message about the connector, which the access table let through.
    fn on_connector_message(&mut self, socket: &mut Socket, message: Message) -> bool {
        match message {
            Message::Auth { token, member, .. } => self.on_auth(socket, &token, member.as_deref()),
            Message::ApplyConfig {
                config,
                client_name,
            } => self.on_apply(socket, config, &client_name),
            Message::ListPorts => send(
                socket,
                Message::Ports {
                    paths: self.connector.ports(),
                },
            ),
            Message::Hello { .. } | Message::Pair { .. } => send(socket, not_accepted()),
            other => match self.peer.clone() {
                None => send(socket, refusal(ErrorCode::PairingRequired)),
                Some(peer) => self.on_logged_in(socket, other, &peer),
            },
        }
    }

    fn on_logged_in(&mut self, socket: &mut Socket, message: Message, peer: &Peer) -> bool {
        match message {
            Message::GetMachines => self.send_machines(socket, Instant::now()),
            Message::EditConfig { edits } => self.on_edit(socket, &edits, peer),
            Message::GetCloud => send(socket, self.connector.cloud()),
            Message::KeyringEntries { entries } => self.on_keyring_entries(socket, &entries),
            other => self.on_owner_call(socket, other, peer),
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
