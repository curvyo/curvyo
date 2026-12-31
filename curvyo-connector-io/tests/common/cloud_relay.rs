//! An in-process cloud for the connector's link tests (`specs/yccg-cloud` plan D2b.5): the
//! sans-I/O relay of `curvyo-sync-core` behind a loopback `ws://` listener, and an app that
//! founds the machine room and talks to the connector through a Noise channel.
//!
//! The relay keeps its rooms across a [`Cloud::restart`], as the server restores them from its
//! data directory: the restart closes every connection with WebSocket code 1012 and refuses
//! connections until [`Cloud::resume`].
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, VecDeque};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_connector_core::{MachineId, Message};
use curvyo_connector_io::frames::{self, Frame};
use curvyo_crypto_core::keyring::{Entry, EntryHash, Payload, RecipientWrap, Role};
use curvyo_crypto_core::noise::Prologue;
use curvyo_crypto_core::{EpochKey, IdentityKeys, MemberId, wrap_epoch_key};
use curvyo_sync_core::channel::{ChannelEnd, ChannelEvent};
use curvyo_sync_core::{
    ClientFrame, ConnectionId, Gate, LinkKind, LinkOutcome, Login, MemoryStore, Millis, Owner,
    PROTOCOL_MACHINE, PairEvent, PairJoiner, PairOutput, PairSlots, RefusalReason, Relay,
    RelayFrame, RelayOutput, RoomId, TicketBytes,
};
use tungstenite::protocol::CloseFrame;
use tungstenite::protocol::frame::coding::CloseCode;

/// The machine room of the tests.
pub const ROOM: RoomId = RoomId([0xc0; 16]);
/// The owner's account on a cloud that asks for a login ([`Cloud::start_gated`]).
pub const ACCOUNT: Owner = Owner([0xac; 16]);

/// Fixed identity `n` (ADR 0008 §1: tests use fixed keys).
pub fn identity_entropy(n: u8) -> [u8; 64] {
    let mut entropy = [0; 64];
    for (i, byte) in entropy.iter_mut().enumerate() {
        *byte = n.wrapping_mul(29).wrapping_add(u8::try_from(i).unwrap());
    }
    entropy
}

pub fn identity(n: u8) -> IdentityKeys {
    IdentityKeys::from_entropy(&identity_entropy(n))
}

enum ToSocket {
    Bytes(Vec<u8>),
    Close,
}

struct State {
    relay: Relay,
    store: MemoryStore,
    sockets: BTreeMap<ConnectionId, Sender<ToSocket>>,
    /// The pairing slots of enrolments; a connection whose first frame is `PairOpen` or
    /// `PairJoin` is a pairing connection, as on the server.
    slots: PairSlots,
    pairing: std::collections::BTreeSet<ConnectionId>,
    first_seen: std::collections::BTreeSet<ConnectionId>,
    /// Unredeemed tickets of [`ACCOUNT`] and when each expires (the server's ticket table).
    tickets: BTreeMap<[u8; 32], Millis>,
    issued: u64,
}

/// The cloud: a relay on `ws://127.0.0.1:<port>`.
pub struct Cloud {
    pub url: String,
    state: Arc<Mutex<State>>,
    open: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    started: Instant,
    /// The cloud asks for a login: apps present a ticket of [`ACCOUNT`], the owner's app links
    /// the machine room as `machine`.
    pub gated: bool,
}

/// The gate of a cloud that asks for a login, past its grace, with [`ACCOUNT`] enabled or not.
fn gate(enabled: bool) -> Gate {
    Gate {
        login: Login::Required {
            grace_end: Millis(0),
        },
        enabled: if enabled {
            [ACCOUNT].into()
        } else {
            std::collections::BTreeSet::new()
        },
        deleting: std::collections::BTreeSet::new(),
        names: [(ACCOUNT, "marc".to_owned())].into(),
    }
}

fn now(started: Instant) -> Millis {
    Millis(1_800_000_000_000 + u64::try_from(started.elapsed().as_millis()).unwrap())
}

impl State {
    fn route(&mut self, out: Vec<RelayOutput>) {
        for output in self.store.settle(out) {
            match output {
                RelayOutput::Send { connection, frame } => {
                    if let Some(socket) = self.sockets.get(&connection) {
                        let _ = socket.send(ToSocket::Bytes(frame.encode()));
                    }
                }
                RelayOutput::Close { connection } => {
                    if let Some(socket) = self.sockets.remove(&connection) {
                        let _ = socket.send(ToSocket::Close);
                    }
                }
                RelayOutput::Store(_) => {}
            }
        }
    }
}

impl Cloud {
    pub fn start() -> Self {
        Self::start_with(Relay::new(), false)
    }

    /// A cloud that asks for a login (accounts on, the grace over) with [`ACCOUNT`] enabled.
    pub fn start_gated() -> Self {
        Self::start_with(Relay::new().with_gate(gate(true)), true)
    }

    /// A cloud that runs elsewhere (a real `curvyo-sync-server` process) at `url`, for [`App`]
    /// and [`Joiner`]; [`Self::online`] knows nothing of it.
    pub fn external(url: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_owned(),
            state: Arc::new(Mutex::new(State {
                relay: Relay::new(),
                store: MemoryStore::new(),
                sockets: BTreeMap::new(),
                slots: PairSlots::new(),
                pairing: std::collections::BTreeSet::new(),
                first_seen: std::collections::BTreeSet::new(),
                tickets: BTreeMap::new(),
                issued: 0,
            })),
            open: Arc::new(AtomicBool::new(false)),
            stop: Arc::new(AtomicBool::new(true)),
            started: Instant::now(),
            gated: false,
        }
    }

    fn start_with(relay: Relay, gated: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let cloud = Self {
            url,
            state: Arc::new(Mutex::new(State {
                relay,
                store: MemoryStore::new(),
                sockets: BTreeMap::new(),
                slots: PairSlots::new(),
                pairing: std::collections::BTreeSet::new(),
                first_seen: std::collections::BTreeSet::new(),
                tickets: BTreeMap::new(),
                issued: 0,
            })),
            open: Arc::new(AtomicBool::new(true)),
            stop: Arc::new(AtomicBool::new(false)),
            started: Instant::now(),
            gated,
        };
        let (state, open, stop, started) = (
            Arc::clone(&cloud.state),
            Arc::clone(&cloud.open),
            Arc::clone(&cloud.stop),
            cloud.started,
        );
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) if open.load(Ordering::Relaxed) => {
                        let (state, stop) = (Arc::clone(&state), Arc::clone(&stop));
                        std::thread::spawn(move || serve(stream, &state, &stop, started));
                    }
                    Ok((stream, _)) => drop(stream),
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        cloud
    }

    /// The relay restarts: every connection is closed with 1012 and new ones are refused until
    /// [`Self::resume`]; the rooms stay.
    pub fn restart(&self) {
        self.open.store(false, Ordering::Relaxed);
        let mut state = self.state.lock().unwrap();
        let sockets = std::mem::take(&mut state.sockets);
        for (connection, socket) in sockets {
            let _ = socket.send(ToSocket::Close);
            let _ = state.relay.disconnect(connection);
        }
    }

    pub fn resume(&self) {
        self.open.store(true, Ordering::Relaxed);
    }

    /// A ticket of [`ACCOUNT`] valid for `valid` (one use), as the server mints one for a
    /// signed-in app.
    pub fn ticket(&self, valid: Duration) -> [u8; 32] {
        let mut state = self.state.lock().unwrap();
        state.issued += 1;
        let mut ticket = [0x7e; 32];
        ticket[..8].copy_from_slice(&state.issued.to_le_bytes());
        let expires = Millis(now(self.started).0 + u64::try_from(valid.as_millis()).unwrap());
        state.tickets.insert(ticket, expires);
        ticket
    }

    /// The account's sessions end: no ticket that was not redeemed yet is good any more.
    pub fn end_sessions(&self) {
        self.state.lock().unwrap().tickets.clear();
    }

    /// The operator disables or enables [`ACCOUNT`]: the relay refuses the account's rooms and
    /// closes their connections, or admits them again.
    pub fn set_enabled(&self, enabled: bool) {
        let mut state = self.state.lock().unwrap();
        let out = state.relay.set_gate(gate(enabled), now(self.started));
        state.route(out);
    }

    /// Whether the relay holds an admitted connection of `member` in the room.
    pub fn online(&self, member: MemberId) -> bool {
        let state = self.state.lock().unwrap();
        state
            .relay
            .room(&ROOM)
            .is_some_and(|room| room.online().contains(&member))
    }
}

impl Drop for Cloud {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.restart();
    }
}

fn serve(stream: TcpStream, state: &Arc<Mutex<State>>, stop: &AtomicBool, started: Instant) {
    stream.set_nonblocking(false).unwrap();
    let Ok(mut socket) = tungstenite::accept(stream) else {
        return;
    };
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(5)))
        .unwrap();
    let (sender, receiver) = channel();
    let connection = {
        let mut state = state.lock().unwrap();
        let connection = state.relay.connect();
        state.sockets.insert(connection, sender);
        connection
    };
    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        match socket.read() {
            Ok(tungstenite::Message::Binary(bytes)) => {
                let mut state = state.lock().unwrap();
                let first = state.first_seen.insert(connection);
                let decoded = ClientFrame::decode(&bytes);
                if first
                    && matches!(
                        decoded,
                        Ok(ClientFrame::PairOpen | ClientFrame::PairJoin { .. })
                    )
                {
                    state.pairing.insert(connection);
                }
                let out = if let (true, Ok(ClientFrame::Ticket { ticket })) = (first, &decoded) {
                    // The hub redeems a first `Ticket` itself, as the server's does.
                    let at = now(started);
                    let owner = state
                        .tickets
                        .remove(&ticket.0)
                        .filter(|expires| *expires > at)
                        .map(|_| ACCOUNT);
                    state.relay.ticket(connection, owner, at)
                } else if state.pairing.contains(&connection) {
                    let mut entropy = [0; 32];
                    entropy[..8].copy_from_slice(&connection.0.to_le_bytes());
                    entropy[8] = u8::try_from(started.elapsed().as_millis() % 251).unwrap();
                    state
                        .slots
                        .receive(connection, &bytes, now(started), entropy)
                } else {
                    state
                        .relay
                        .receive(connection, &bytes, now(started), [9; 32])
                };
                state.route(out);
            }
            Ok(tungstenite::Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
        let mut closed = false;
        while let Ok(message) = receiver.try_recv() {
            match message {
                ToSocket::Bytes(bytes) => {
                    let _ = socket.send(tungstenite::Message::binary(bytes));
                }
                ToSocket::Close => {
                    let _ = socket.close(Some(CloseFrame {
                        code: CloseCode::Restart,
                        reason: "restart".into(),
                    }));
                    closed = true;
                }
            }
        }
        let _ = socket.flush();
        if closed {
            // Let the close frame out, then drop the socket.
            let until = Instant::now() + Duration::from_millis(200);
            while Instant::now() < until && socket.read().is_ok() {}
            return;
        }
    }
    let mut state = state.lock().unwrap();
    if state.sockets.remove(&connection).is_some() {
        let out = if state.pairing.remove(&connection) {
            state.slots.disconnect(connection)
        } else {
            state.relay.disconnect(connection)
        };
        state.route(out);
    }
}

/// An app in the machine room, on its own relay connection.
pub struct App {
    socket: tungstenite::WebSocket<TcpStream>,
    keys: IdentityKeys,
    url: String,
    connector: curvyo_crypto_core::Identity,
    channel: Option<ChannelEnd>,
    number: u32,
    /// Connector frames that arrived and were not read yet.
    pub inbox: VecDeque<Message>,
    /// Every connector frame of the open channel with the machine it named.
    pub heard: Vec<(Option<MachineId>, Message)>,
    /// The channel ended.
    pub ended: bool,
    /// `GetStatus` went out on this channel.
    following: bool,
    /// Why the relay ended the last channel, when it said.
    pub ended_for: Option<curvyo_sync_core::ChannelReason>,
    /// The Noise message 1 of the last channel the app opened (for a replay).
    pub last_handshake: Vec<u8>,
    heads: Vec<EntryHash>,
    /// Keyring entries the relay sent after the admission.
    keyring: Vec<Entry>,
}

/// The machine room's genesis: `owner` and the connector `k` are its admins.
pub fn genesis(owner: &IdentityKeys, k: &IdentityKeys) -> Entry {
    let key = EpochKey::from_bytes([0x41; 32]);
    let admins = vec![owner.identity(), k.identity()];
    let epoch0_wraps = admins
        .iter()
        .map(|me| RecipientWrap {
            member: me.member,
            wrap: wrap_epoch_key(&key, 0, ROOM.document_id(), me, [7; 32]).unwrap(),
        })
        .collect();
    Entry::sign(
        Vec::new(),
        owner,
        Payload::Genesis {
            document_id: ROOM.document_id(),
            admins,
            epoch0_wraps,
        },
    )
    .unwrap()
}

/// A machine room founded by an enrolling app: `owner` is its one admin.
pub fn genesis_alone(owner: &IdentityKeys) -> Entry {
    let key = EpochKey::from_bytes([0x42; 32]);
    let me = owner.identity();
    Entry::sign(
        Vec::new(),
        owner,
        Payload::Genesis {
            document_id: ROOM.document_id(),
            admins: vec![me],
            epoch0_wraps: vec![RecipientWrap {
                member: me.member,
                wrap: wrap_epoch_key(&key, 0, ROOM.document_id(), &me, [7; 32]).unwrap(),
            }],
        },
    )
    .unwrap()
}

/// The app's side of a connector's enrolment on its own pairing connection.
pub struct Joiner {
    socket: tungstenite::WebSocket<TcpStream>,
    pair: PairJoiner,
    /// What the pairing showed, in order.
    pub events: Vec<PairEvent>,
}

impl Joiner {
    /// Joins `code` on `cloud` as `keys` named `label`.
    pub fn join(cloud: &Cloud, code: &str, keys: IdentityKeys, label: &str) -> Self {
        let stream = TcpStream::connect(cloud.url.trim_start_matches("ws://")).unwrap();
        let (socket, _) = tungstenite::client(format!("{}/", cloud.url), stream).unwrap();
        socket
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(5)))
            .unwrap();
        let joiner = PairJoiner::machine(&cloud.url, code, keys, label, [0x3c; 32]).unwrap();
        let mut me = Self {
            socket,
            pair: joiner,
            events: Vec::new(),
        };
        let out = me.pair.start().unwrap();
        me.carry(out);
        me
    }

    fn carry(&mut self, outputs: Vec<PairOutput>) {
        for output in outputs {
            match output {
                PairOutput::Send(bytes) => {
                    let _ = self.socket.send(tungstenite::Message::binary(bytes));
                }
                PairOutput::Close => {
                    let _ = self.socket.close(None);
                }
                PairOutput::Event(event) => self.events.push(event),
            }
        }
        let _ = self.socket.flush();
    }

    /// Reads until `pick` takes an event; `None` after 10 s.
    pub fn wait(&mut self, pick: impl Fn(&PairEvent) -> bool) -> Option<PairEvent> {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(at) = self.events.iter().position(&pick) {
                return Some(self.events.remove(at));
            }
            if Instant::now() >= until {
                return None;
            }
            match self.socket.read() {
                Ok(tungstenite::Message::Binary(bytes)) => {
                    let out = self.pair.receive(&bytes);
                    self.carry(out);
                }
                Ok(tungstenite::Message::Close(_)) => {
                    let out = self.pair.closed();
                    self.carry(out);
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => {
                    let out = self.pair.closed();
                    self.carry(out);
                }
            }
        }
    }

    /// The maker pressed Pair: the machine welcome for `room` founded with `genesis`.
    pub fn enrol(&mut self, room: RoomId, genesis: [u8; 32]) {
        let out = self.pair.enrol(room.document_id(), genesis).unwrap();
        self.carry(out);
    }

    /// The maker cancelled.
    pub fn cancel(&mut self) {
        let out = self.pair.cancel();
        self.carry(out);
    }
}

impl App {
    /// `keys` enters the machine room of `connector` on `cloud`.
    pub fn enter(cloud: &Cloud, keys: IdentityKeys, connector: &IdentityKeys) -> Self {
        Self::try_enter(cloud, keys, connector).expect("a Welcome from the relay")
    }

    /// `keys` enters the machine room of the connector `connector` (an identity it made itself).
    pub fn enter_identity(
        cloud: &Cloud,
        keys: IdentityKeys,
        connector: curvyo_crypto_core::Identity,
    ) -> Option<Self> {
        Self::enter_as(cloud, keys, connector, None)
    }

    /// The app of an enrolment founds the machine room with itself the one admin, adds the
    /// connector as a member and waits until the relay has both entries; returns the app and
    /// the genesis entry's hash.
    pub fn found_for_enrolment(
        cloud: &Cloud,
        keys: IdentityKeys,
        connector: curvyo_crypto_core::Identity,
    ) -> (Self, [u8; 32]) {
        let entry = genesis_alone(&keys);
        let hash = entry.try_hash().unwrap().0;
        let mut app = Self::enter_as(cloud, keys, connector, Some(entry)).expect("a Welcome");
        app.write(Payload::AddMember {
            identity: connector,
            role: Role::Member,
            wraps: Vec::new(),
        });
        app.relay(&ClientFrame::Ping);
        loop {
            match app.next_relay_frame() {
                Some(RelayFrame::Pong) => break,
                None => panic!("no Pong"),
                _ => {}
            }
        }
        (app, hash)
    }

    /// [`Self::enter`], or `None` when the relay refused or closed the connection.
    pub fn try_enter(cloud: &Cloud, keys: IdentityKeys, connector: &IdentityKeys) -> Option<Self> {
        Self::enter_with(cloud, keys, connector, false)
    }

    fn enter_with(
        cloud: &Cloud,
        keys: IdentityKeys,
        connector: &IdentityKeys,
        found: bool,
    ) -> Option<Self> {
        let entry = found.then(|| genesis(&keys, connector));
        Self::enter_as(cloud, keys, connector.identity(), entry)
    }

    fn enter_as(
        cloud: &Cloud,
        keys: IdentityKeys,
        connector: curvyo_crypto_core::Identity,
        found: Option<Entry>,
    ) -> Option<Self> {
        let ticket = cloud.gated.then(|| cloud.ticket(Duration::from_secs(60)));
        Self::enter_ticketed(cloud, keys, connector, found, ticket)
    }

    /// `keys` enters the machine room presenting `ticket` first; `None` when refused.
    pub fn enter_with_ticket(
        cloud: &Cloud,
        keys: IdentityKeys,
        connector: curvyo_crypto_core::Identity,
        ticket: [u8; 32],
    ) -> Option<Self> {
        Self::enter_ticketed(cloud, keys, connector, None, Some(ticket))
    }

    fn enter_ticketed(
        cloud: &Cloud,
        keys: IdentityKeys,
        connector: curvyo_crypto_core::Identity,
        found: Option<Entry>,
        ticket: Option<[u8; 32]>,
    ) -> Option<Self> {
        let stream = TcpStream::connect(cloud.url.trim_start_matches("ws://")).unwrap();
        let (socket, _) = tungstenite::client(format!("{}/", cloud.url), stream).unwrap();
        socket
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(5)))
            .unwrap();
        let mut app = Self {
            socket,
            keys,
            url: cloud.url.clone(),
            connector,
            channel: None,
            number: 0,
            inbox: VecDeque::new(),
            heard: Vec::new(),
            ended: false,
            following: false,
            ended_for: None,
            last_handshake: Vec::new(),
            heads: Vec::new(),
            keyring: Vec::new(),
        };
        if let Some(ticket) = ticket {
            app.relay(&ClientFrame::Ticket {
                ticket: TicketBytes(ticket),
            });
        }
        app.relay(&ClientFrame::Hello {
            protocol: PROTOCOL_MACHINE,
            room: ROOM,
            since_seq: 0,
            identity: app.keys.identity().member,
        });
        let Some(RelayFrame::Challenge { nonce }) = app.next_relay_frame() else {
            return None;
        };
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&ROOM.0);
        message.extend_from_slice(&nonce);
        app.relay(&ClientFrame::Proof {
            signature: app.keys.sign(&message),
        });
        let link = found.is_some() && ticket.is_some();
        if let Some(entry) = found {
            app.heads = vec![entry.try_hash().unwrap()];
            app.relay(&ClientFrame::Keyring {
                entry: entry.encode().unwrap(),
            });
        }
        loop {
            match app.next_relay_frame() {
                None | Some(RelayFrame::Refused { .. }) => return None,
                Some(RelayFrame::Welcome { .. }) => break,
                Some(RelayFrame::Keyring { entry }) => {
                    app.heads = vec![Entry::decode(&entry).unwrap().try_hash().unwrap()];
                }
                _ => {}
            }
        }
        if link {
            // The owner's app links the room it founded as the account's machine room (b2's
            // link step): the connector is admitted acting for the account, after the grace too.
            let mut message = b"curvyo-link-v1".to_vec();
            message.extend_from_slice(&ROOM.0);
            message.extend_from_slice(&ACCOUNT.0);
            message.push(3);
            message.extend_from_slice(&nonce);
            app.relay(&ClientFrame::Link {
                kind: LinkKind::Machine,
                signature: app.keys.sign(&message),
            });
            loop {
                match app.next_relay_frame() {
                    Some(RelayFrame::LinkDone { outcome }) => {
                        assert_eq!(outcome, LinkOutcome::Done);
                        break;
                    }
                    None => panic!("no LinkDone"),
                    _ => {}
                }
            }
        }
        Some(app)
    }

    /// The owner's app founds the machine room with `genesis`.
    pub fn found(cloud: &Cloud, keys: IdentityKeys, connector: &IdentityKeys) -> Self {
        Self::enter_with(cloud, keys, connector, true).expect("a Welcome from the relay")
    }

    /// An admin writes `payload` into the room's keyring.
    pub fn write(&mut self, payload: Payload) {
        let entry = Entry::sign(self.heads.clone(), &self.keys, payload).unwrap();
        self.heads = vec![entry.try_hash().unwrap()];
        self.relay(&ClientFrame::Keyring {
            entry: entry.encode().unwrap(),
        });
    }

    /// An admin signs `payload` on its heads without handing it to the relay (a cloud that
    /// withholds it); the app's heads move on.
    pub fn sign_only(&mut self, payload: Payload) -> Entry {
        let entry = Entry::sign(self.heads.clone(), &self.keys, payload).unwrap();
        self.heads = vec![entry.try_hash().unwrap()];
        entry
    }

    pub fn add(&mut self, who: &IdentityKeys, role: Role) {
        self.write(Payload::AddMember {
            identity: who.identity(),
            role,
            wraps: Vec::new(),
        });
    }

    fn relay(&mut self, frame: &ClientFrame) {
        self.socket
            .send(tungstenite::Message::binary(frame.encode()))
            .unwrap();
    }

    fn next_relay_frame(&mut self) -> Option<RelayFrame> {
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            match self.socket.read() {
                Ok(tungstenite::Message::Binary(bytes)) => {
                    return Some(RelayFrame::decode(&bytes).unwrap());
                }
                Ok(tungstenite::Message::Close(_)) => return None,
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => return None,
            }
        }
        None
    }

    /// Opens a channel to the connector and says `Hello` inside it with `client_name`.
    pub fn open(&mut self, client_name: &str) {
        self.open_with_heads(client_name, Vec::new());
    }

    /// The app's keyring heads (64 hex each) as its `Hello` names them.
    pub fn heads_hex(&self) -> Vec<String> {
        self.heads
            .iter()
            .map(|h| curvyo_connector_io::hex::encode(&h.0))
            .collect()
    }

    /// [`Self::open`] naming `heads` in the `Hello` (criterion 75).
    pub fn open_with_heads(&mut self, client_name: &str, heads: Vec<String>) {
        self.number += 1;
        self.ended = false;
        self.inbox.clear();
        self.following = false;
        let (end, first) = ChannelEnd::initiate(
            &self.keys,
            &self.connector,
            &Prologue::new(&ROOM.document_id(), &self.url),
            [u8::try_from(self.number % 200).unwrap() ^ 0x5a; 32],
            Millis(0),
        )
        .unwrap();
        self.channel = Some(end);
        self.last_handshake.clone_from(&first);
        self.relay(&ClientFrame::ChannelOpen {
            channel: self.number,
            target: self.connector.member,
            handshake: first,
        });
        self.send(&Message::Hello {
            protocol: curvyo_connector_core::PROTOCOL_VERSION,
            software: "curvyo-app".into(),
            version: "1".into(),
            client_name: Some(client_name.into()),
            keyring_heads: heads,
        });
    }

    /// Sends `bytes` to the relay as one WebSocket message, whatever they are.
    pub fn raw(&mut self, bytes: Vec<u8>) {
        let _ = self.socket.send(tungstenite::Message::binary(bytes));
    }

    /// Sends a relay frame as it is.
    pub fn frame(&mut self, frame: &ClientFrame) {
        self.relay(frame);
    }

    /// The connector this app's channels go to.
    pub fn set_connector(&mut self, connector: curvyo_crypto_core::Identity) {
        self.connector = connector;
    }

    /// The number of the app's current (or last) channel.
    pub fn channel_number(&self) -> u32 {
        self.number
    }

    /// Sends `text` inside the channel as one frame, whatever it says.
    pub fn send_text(&mut self, text: &str) {
        let messages = self.channel.as_mut().unwrap().send(text).unwrap();
        self.carry(messages);
    }

    /// Opens a channel until the connector takes it (a connector that dials in a moment ends the
    /// first opens `offline`); `false` after 30 s.
    pub fn open_when_online(&mut self, client_name: &str) -> bool {
        let until = Instant::now() + Duration::from_secs(30);
        while Instant::now() < until {
            self.open(client_name);
            let ready = Instant::now() + Duration::from_secs(5);
            while Instant::now() < ready && !self.ended {
                self.pump();
                if let Some(at) = self
                    .inbox
                    .iter()
                    .position(|m| matches!(m, Message::Authenticated { .. }))
                {
                    self.inbox.drain(..=at);
                    return true;
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        false
    }

    /// Sends `message` to `machine` inside the channel.
    pub fn send_to(&mut self, machine: MachineId, message: &Message) {
        let frame = Frame::Core(message.clone());
        self.send_text(&frames::encode_named(&frame, Some(machine)).unwrap());
    }

    /// The next message of `machine` that `pick` takes, among those not heard yet at this call.
    #[track_caller]
    pub fn next_of(&mut self, machine: MachineId, pick: impl Fn(&Message) -> bool) -> Message {
        let mut at = self.heard.len();
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            self.pump();
            for (from, message) in &self.heard[at..] {
                if *from == Some(machine) && pick(message) {
                    return message.clone();
                }
            }
            at = self.heard.len();
            assert!(!self.ended, "the channel ended");
            assert!(Instant::now() < until, "nothing of {machine} came");
        }
    }

    /// Closes the app's channel at the relay (the app's side of a closed tab).
    pub fn close_channel(&mut self) {
        self.channel = None;
        self.relay(&ClientFrame::ChannelClose {
            channel: self.number,
            reason: curvyo_sync_core::ChannelReason::Closed,
        });
    }

    fn carry(&mut self, messages: Vec<Vec<u8>>) {
        for bytes in messages {
            self.relay(&ClientFrame::ChannelMsg {
                channel: self.number,
                bytes,
            });
        }
    }

    /// Sends one connector frame inside the channel (queued until the handshake and credit
    /// allow it).
    pub fn send(&mut self, message: &Message) {
        let text = frames::encode(&Frame::Core(message.clone())).unwrap();
        let messages = self.channel.as_mut().unwrap().send(&text).unwrap();
        self.carry(messages);
    }

    /// Stop or Pause as a priority record, ahead of every queued frame.
    pub fn send_priority(&mut self, message: &Message) {
        let text = frames::encode(&Frame::Core(message.clone())).unwrap();
        let messages = self.channel.as_mut().unwrap().send_priority(&text).unwrap();
        self.carry(messages);
    }

    /// Reads what arrived for a moment and handles it.
    pub fn pump(&mut self) {
        let until = Instant::now() + Duration::from_millis(20);
        while Instant::now() < until {
            match self.socket.read() {
                Ok(tungstenite::Message::Binary(bytes)) => {
                    self.on_frame(RelayFrame::decode(&bytes).unwrap());
                }
                Ok(tungstenite::Message::Close(_)) => {
                    self.ended = true;
                    return;
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                Err(_) => {
                    self.ended = true;
                    return;
                }
            }
        }
        if let Some(end) = self.channel.as_mut() {
            let events = end.tick(Millis(0));
            self.on_events(events);
        }
    }

    fn on_frame(&mut self, frame: RelayFrame) {
        match frame {
            // Frames of an earlier channel of this connection are not this channel's.
            RelayFrame::ChannelData { channel, bytes } if channel == self.number => {
                if let Some(end) = self.channel.as_mut() {
                    let events = end.receive(&bytes, Millis(0));
                    self.on_events(events);
                }
            }
            RelayFrame::ChannelEnded { channel, reason } if channel == self.number => {
                self.channel = None;
                self.ended = true;
                self.ended_for = Some(reason);
            }
            RelayFrame::Keyring { entry } => {
                let entry = Entry::decode(&entry).unwrap();
                self.heads = vec![entry.try_hash().unwrap()];
                self.keyring.push(entry);
            }
            _ => {}
        }
    }

    /// The keyring entries the relay sent since the admission, after reading for a second.
    pub fn seen_keyring(&mut self) -> Vec<Entry> {
        let until = Instant::now() + Duration::from_secs(1);
        while Instant::now() < until && !self.ended {
            self.pump();
        }
        self.keyring.clone()
    }

    fn on_events(&mut self, events: Vec<ChannelEvent>) {
        let mut ask = false;
        for event in events {
            match event {
                ChannelEvent::Send(bytes) => self.carry(vec![bytes]),
                ChannelEvent::Frame(text) | ChannelEvent::Priority(text) => {
                    if let Ok(named) = frames::decode_named(&text)
                        && let Frame::Core(message) = named.frame
                    {
                        // As the app does: the list of machines is followed by the ask for
                        // the status, from which on the events come.
                        let listed = matches!(message, Message::Machines { .. });
                        self.heard.push((named.machine, message.clone()));
                        self.inbox.push_back(message);
                        ask |= listed && !self.following;
                    }
                }
                ChannelEvent::Ended(_) => {
                    self.channel = None;
                    self.ended = true;
                }
                ChannelEvent::Ready => {}
            }
        }
        // After the loop: what this batch has to send goes out first.
        if ask {
            self.following = true;
            self.send(&Message::GetStatus);
        }
    }

    /// The next connector frame that `pick` takes, reading until the deadline.
    pub fn wait_for(&mut self, what: &str, pick: impl Fn(&Message) -> bool) -> Message {
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            while let Some(message) = self.inbox.pop_front() {
                if pick(&message) {
                    return message;
                }
            }
            assert!(Instant::now() < until, "no {what} through the cloud");
            assert!(!self.ended, "the channel ended while waiting for {what}");
            self.pump();
        }
    }
}

/// Dials the machine room as a connector does (`since_seq` at its end) proving `keys`; the
/// relay's refusal, `None` when it admitted the connection or said nothing within 10 s.
pub fn connector_refusal(cloud: &Cloud, keys: &IdentityKeys) -> Option<RefusalReason> {
    hello_refusal(cloud, keys, PROTOCOL_MACHINE, u64::MAX)
}

/// Dials the machine room with a `Hello` of `protocol` from `since_seq` proving `keys`; the
/// relay's refusal, `None` when it admitted the connection or said nothing within 10 s.
pub fn hello_refusal(
    cloud: &Cloud,
    keys: &IdentityKeys,
    protocol: u16,
    since_seq: u64,
) -> Option<RefusalReason> {
    let stream = TcpStream::connect(cloud.url.trim_start_matches("ws://")).unwrap();
    let (mut socket, _) = tungstenite::client(format!("{}/", cloud.url), stream).unwrap();
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(5)))
        .unwrap();
    let send = |socket: &mut tungstenite::WebSocket<TcpStream>, frame: &ClientFrame| {
        socket
            .send(tungstenite::Message::binary(frame.encode()))
            .unwrap();
    };
    send(
        &mut socket,
        &ClientFrame::Hello {
            protocol,
            room: ROOM,
            since_seq,
            identity: keys.identity().member,
        },
    );
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        let frame = match socket.read() {
            Ok(tungstenite::Message::Binary(bytes)) => RelayFrame::decode(&bytes).unwrap(),
            Ok(_) => continue,
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(_) => return None,
        };
        match frame {
            RelayFrame::Challenge { nonce } => {
                let mut message = b"curvyo-relay-v1".to_vec();
                message.extend_from_slice(&ROOM.0);
                message.extend_from_slice(&nonce);
                send(
                    &mut socket,
                    &ClientFrame::Proof {
                        signature: keys.sign(&message),
                    },
                );
            }
            RelayFrame::Refused { reason } => return Some(reason),
            RelayFrame::Welcome { .. } => return None,
            _ => {}
        }
    }
    None
}

/// The time an app's channel waits for the connector on a fresh link: the connector dials
/// within its first backoff.
pub fn connector_online(cloud: &Cloud, connector: &IdentityKeys) {
    connector_online_member(cloud, connector.identity().member);
}

/// [`connector_online`] for a connector known by its member id.
pub fn connector_online_member(cloud: &Cloud, member: MemberId) {
    let until = Instant::now() + Duration::from_secs(30);
    while !cloud.online(member) {
        assert!(
            Instant::now() < until,
            "the connector never reached the cloud"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
