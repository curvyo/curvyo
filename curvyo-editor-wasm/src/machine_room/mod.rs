//! The app's connection to one machine room (`specs/yccg-cloud` plan D3.1, adrs.md §d.2.12): the
//! relay admission, the room's keyring and machine record, and the one Noise channel to the
//! connector the record names, with the app as the initiator.
//!
//! Pure: the caller carries [`RoomEvent::Send`] to the relay socket, passes every received
//! message, the time and fresh entropy in, and reads the connector's frames as JSON text
//! ([`RoomEvent::Message`]). The channel opens only to the identity of a machine record signed by
//! an admin of the room, so a relay that swaps the connector's key gets no channel that verifies
//! (criterion 71). The room's member list is anchored by a [`RoomPin`] from the sealed devices
//! list: only the pinned genesis is a root, and a served list must still hold every head this
//! device accepted before (review M1, 2026-12-24).

mod link;
mod pin;
mod record;
mod rotation;

pub use pin::RoomPin;

use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::{Entry, Keyring, Role};
use curvyo_crypto_core::noise::Prologue;
use curvyo_sync_core::channel::{ChannelEnd, ChannelEvent, ChannelFailure};
use curvyo_sync_core::machine_record::MachineRecord;
use curvyo_sync_core::{
    ChannelReason, ClientFrame, Millis, PROTOCOL_MACHINE, RecordKind, RefusalReason, RelayFrame,
    RoomId,
};

/// The interval of the app's `Ping` (the relay closes a socket silent for 50 s).
pub const ROOM_PING_MS: u64 = 20_000;

/// Why the channel to the connector ended, as the app's states need it (ux-notes 22.4, 22.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelEndWord {
    /// The relay answered `offline`: the connector is not connected (criterion 84).
    Offline,
    /// The handshake or a message failed to verify (criterion 71).
    NotVerified,
    /// A channel that was open ended otherwise: the connector or its link went away
    /// ("Connection lost", criterion 82).
    Lost,
    /// The relay's limits ended it (`limit`, `rate`, `too-large`); the app opens again later.
    Limited,
}

impl ChannelEndWord {
    /// The word the frontend reads.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Offline => "offline",
            Self::NotVerified => "not-verified",
            Self::Lost => "lost",
            Self::Limited => "limited",
        }
    }
}

/// The app's word for the relay's end of a channel that was `ready` or not.
fn end_word(reason: ChannelReason, ready: bool) -> ChannelEndWord {
    match reason {
        ChannelReason::Offline | ChannelReason::Gone if !ready => ChannelEndWord::Offline,
        ChannelReason::Limit | ChannelReason::Rate | ChannelReason::TooLarge => {
            ChannelEndWord::Limited
        }
        ChannelReason::Protocol if !ready => ChannelEndWord::NotVerified,
        _ => ChannelEndWord::Lost,
    }
}

/// What a received frame, a call or the passing time produced, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomEvent {
    /// Bytes for the relay socket, one binary message.
    Send(Vec<u8>),
    /// The relay admitted this device to the room.
    Admitted,
    /// The relay refused this device; the socket is closed by the relay.
    Refused(RefusalReason),
    /// The account the room belongs to, by its display name (empty without accounts).
    Owner(String),
    /// The room's machine record, read or changed.
    Record(MachineRecord),
    /// The relay stored the record an enrolling app wrote: the welcome may go to the connector.
    RecordStored,
    /// The channel to the connector is authenticated.
    ChannelReady,
    /// A frame of the connector, as its JSON text.
    Message(String),
    /// The channel ended.
    ChannelEnded(ChannelEndWord),
    /// The heads of the member list as the relay served it when the channel verified, or of the
    /// full replay once the relay confirmed this device's switch-over (own entries included),
    /// 64 hex each, ascending: the page keeps them as the next [`RoomPin::heads`].
    Heads(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Hello,
    Proven,
    Admitted,
    Over,
}

struct Channel {
    number: u32,
    end: ChannelEnd,
}

/// The app's side of one machine room connection.
pub struct MachineRoom {
    keys: IdentityKeys,
    room: RoomId,
    prologue: Prologue,
    client_name: String,
    stage: Stage,
    pin: RoomPin,
    entries: Vec<Entry>,
    /// The entries the relay served (not those this device wrote), for [`RoomEvent::Heads`].
    served: Vec<Entry>,
    keyring: Option<Keyring>,
    /// Whether this session already said the room could not be verified.
    said_unverified: bool,
    record: Option<MachineRecord>,
    owner: Option<String>,
    channel: Option<Channel>,
    numbers: u32,
    last_ping: Millis,
    /// What an enrolling app writes once it is admitted: entries after the genesis, then the
    /// sealed record.
    founding: Option<Founding>,
    /// The `Challenge` nonce of this connection (a `Link` signs it).
    nonce: Option<[u8; 32]>,
    /// The account this connection's ticket stands for: an admin links the room to it as
    /// `machine` once admitted (`specs/yccg-cloud` adrs.md §d.2.1; UX review S1).
    link_account: Option<[u8; 16]>,
    /// Whether the `Link` went out on this connection (it goes once, the moment the keyring
    /// shows this device as an admin).
    link_sent: bool,
    /// Whether the next `Pong` confirms this device's own keyring writes (a switch-over), so
    /// their heads become the next pin (architect review 2 M1).
    heads_at_pong: bool,
}

/// The room an enrolling app founds (plan D3.1, adrs.md §d.2.4 step 4).
pub struct Founding {
    /// The genesis entry, sent with the proof (the relay makes the room from it).
    pub genesis: Entry,
    /// The entries that follow it (the connector's `AddMember`).
    pub entries: Vec<Entry>,
    /// The machine record, sealed and signed.
    pub sealed: Vec<u8>,
    /// The record it seals (the relay sends a push back to no one, so the founder keeps it).
    pub record: MachineRecord,
}

impl MachineRoom {
    /// A connection of `keys` to `room` on the relay `url` (the address both ends bind into the
    /// Noise prologue); `client_name` is this device's own name, sent inside the channel
    /// (criterion 93); `pin` anchors the member list. The first event is the `Hello`.
    #[must_use]
    pub fn start(
        keys: IdentityKeys,
        room: RoomId,
        url: &str,
        client_name: &str,
        pin: RoomPin,
        now: Millis,
    ) -> (Self, Vec<RoomEvent>) {
        let hello = ClientFrame::Hello {
            protocol: PROTOCOL_MACHINE,
            room,
            since_seq: 0,
            identity: keys.identity().member,
        };
        let me = Self {
            prologue: Prologue::new(&room.document_id(), url),
            keys,
            room,
            client_name: client_name.to_owned(),
            stage: Stage::Hello,
            pin,
            entries: Vec::new(),
            served: Vec::new(),
            keyring: None,
            said_unverified: false,
            record: None,
            owner: None,
            channel: None,
            numbers: 0,
            last_ping: now,
            founding: None,
            nonce: None,
            link_account: None,
            link_sent: false,
            heads_at_pong: false,
        };
        (me, vec![RoomEvent::Send(hello.encode())])
    }

    /// [`Self::start`] for the app that founds the room at an enrolment: the pin is the genesis
    /// it writes.
    #[must_use]
    pub fn found(
        keys: IdentityKeys,
        room: RoomId,
        url: &str,
        client_name: &str,
        founding: Founding,
        now: Millis,
    ) -> (Self, Vec<RoomEvent>) {
        let pin = RoomPin {
            genesis: founding.genesis.try_hash().ok(),
            heads: Vec::new(),
        };
        let (mut me, out) = Self::start(keys, room, url, client_name, pin, now);
        me.founding = Some(founding);
        (me, out)
    }

    /// Whether the relay admitted this device and the connection is not over.
    #[must_use]
    pub fn is_admitted(&self) -> bool {
        self.stage == Stage::Admitted
    }

    /// The room's machine record, once read.
    #[must_use]
    pub fn record(&self) -> Option<&MachineRecord> {
        self.record.as_ref()
    }

    /// The owner's display name the relay named, if it did.
    #[must_use]
    pub fn owner(&self) -> Option<&str> {
        self.owner.as_deref()
    }

    /// This device's role in the room's keyring.
    #[must_use]
    pub fn role(&self) -> Option<Role> {
        self.keyring
            .as_ref()
            .and_then(|k| k.role(&self.keys.identity().member))
    }

    /// Handles one message from the relay.
    pub fn receive(&mut self, bytes: &[u8], now: Millis) -> Vec<RoomEvent> {
        let Ok(frame) = RelayFrame::decode(bytes) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        match frame {
            RelayFrame::Challenge { nonce } if self.stage == Stage::Hello => {
                self.nonce = Some(nonce);
                let mut message = b"curvyo-relay-v1".to_vec();
                message.extend_from_slice(&self.room.0);
                message.extend_from_slice(&nonce);
                Self::send(
                    &mut out,
                    &ClientFrame::Proof {
                        signature: self.keys.sign(&message),
                    },
                );
                if let Some(entry) = self.founding.as_ref().map(|f| f.genesis.clone()) {
                    self.write_entry(&mut out, entry);
                }
                self.stage = Stage::Proven;
            }
            RelayFrame::Welcome { .. } if self.stage == Stage::Proven => {
                self.stage = Stage::Admitted;
                out.push(RoomEvent::Admitted);
                if let Some(founding) = self.founding.take() {
                    self.record = Some(founding.record.clone());
                    out.push(RoomEvent::Record(founding.record));
                    for entry in founding.entries {
                        self.write_entry(&mut out, entry);
                    }
                    Self::send(
                        &mut out,
                        &ClientFrame::Push {
                            client_id: 1,
                            kind: RecordKind::Asset,
                            envelope: founding.sealed,
                        },
                    );
                }
                self.send_link(&mut out);
            }
            RelayFrame::Refused { reason } => {
                self.stage = Stage::Over;
                out.push(RoomEvent::Refused(reason));
            }
            RelayFrame::Keyring { entry } => {
                if let Ok(entry) = Entry::decode(&entry) {
                    self.learn_served(entry);
                }
                // A later session learns the keyring after `Welcome`: the link waits for it.
                if self.stage == Stage::Admitted {
                    self.send_link(&mut out);
                }
            }
            RelayFrame::Record {
                kind: RecordKind::Asset,
                envelope,
                ..
            } => self.read_record(&envelope, &mut out),
            RelayFrame::Ack { client_id: 1, .. } => out.push(RoomEvent::RecordStored),
            RelayFrame::Pong if self.heads_at_pong => self.confirmed_heads(&mut out),
            RelayFrame::Owner { name } => {
                self.owner = Some(name.clone());
                out.push(RoomEvent::Owner(name));
            }
            RelayFrame::ChannelData { channel, bytes } => {
                if let Some(open) = self.channel.as_mut().filter(|c| c.number == channel) {
                    let events = open.end.receive(&bytes, now);
                    self.on_channel(events, &mut out);
                }
            }
            RelayFrame::ChannelEnded { channel, reason }
                if self.channel.as_ref().is_some_and(|c| c.number == channel) =>
            {
                let ready = self.channel.as_ref().is_some_and(|c| c.end.is_ready());
                self.channel = None;
                out.push(RoomEvent::ChannelEnded(end_word(reason, ready)));
            }
            _ => {}
        }
        out
    }

    /// Opens the channel to the connector of the record, with `ephemeral` fresh entropy, and says
    /// `Hello` inside it. Nothing happens before the admission and the record, or while a channel
    /// is open; a connector that left the room gets no channel. A member list that is not
    /// anchored by the pin, or a record whose connector key differs from the list's, ends it as
    /// not verified before anything is sent.
    pub fn open_channel(&mut self, now: Millis, ephemeral: [u8; 32]) -> Vec<RoomEvent> {
        let mut out = Vec::new();
        if !self.is_admitted() || self.channel.is_some() {
            return out;
        }
        if !self.anchored() {
            out.push(RoomEvent::ChannelEnded(ChannelEndWord::NotVerified));
            return out;
        }
        if !self.connector_in_room() {
            return out;
        }
        let Some(connector) = self.connector_of_keyring() else {
            out.push(RoomEvent::ChannelEnded(ChannelEndWord::NotVerified));
            return out;
        };
        let Ok((end, first)) =
            ChannelEnd::initiate(&self.keys, &connector, &self.prologue, ephemeral, now)
        else {
            out.push(RoomEvent::ChannelEnded(ChannelEndWord::NotVerified));
            return out;
        };
        self.numbers += 1;
        let number = self.numbers;
        self.channel = Some(Channel { number, end });
        Self::send(
            &mut out,
            &ClientFrame::ChannelOpen {
                channel: number,
                target: connector.member,
                handshake: first,
            },
        );
        let hello = curvyo_connector_core::Message::Hello {
            protocol: curvyo_connector_core::PROTOCOL_VERSION,
            software: "curvyo-app".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            client_name: Some(self.client_name.clone()),
            keyring_heads: self.heads_hex(),
        };
        if let Ok(text) = curvyo_connector_core::encode(&hello) {
            self.send_text(&text, false, &mut out);
        }
        out
    }

    /// Whether a channel is open or opening.
    #[must_use]
    pub fn has_channel(&self) -> bool {
        self.channel.is_some()
    }

    /// Whether the channel is authenticated.
    #[must_use]
    pub fn channel_ready(&self) -> bool {
        self.channel.as_ref().is_some_and(|c| c.end.is_ready())
    }

    /// Sends one connector frame (JSON text) on the channel; `priority` for Stop and Pause,
    /// ahead of every queued frame. Nothing is sent without a channel.
    pub fn send_message(&mut self, text: &str, priority: bool) -> Vec<RoomEvent> {
        let mut out = Vec::new();
        self.send_text(text, priority, &mut out);
        out
    }

    /// Closes the channel at the relay (the app's side of a closed page).
    pub fn close_channel(&mut self) -> Vec<RoomEvent> {
        let mut out = Vec::new();
        if let Some(channel) = self.channel.take() {
            Self::send(
                &mut out,
                &ClientFrame::ChannelClose {
                    channel: channel.number,
                    reason: ChannelReason::Closed,
                },
            );
        }
        out
    }

    /// The passing time: the keepalive and the channel's handshake bound.
    pub fn tick(&mut self, now: Millis) -> Vec<RoomEvent> {
        let mut out = Vec::new();
        if self.is_admitted() && now.0.saturating_sub(self.last_ping.0) >= ROOM_PING_MS {
            self.last_ping = now;
            Self::send(&mut out, &ClientFrame::Ping);
        }
        if let Some(channel) = self.channel.as_mut() {
            let events = channel.end.tick(now);
            self.on_channel(events, &mut out);
        }
        out
    }

    fn send_text(&mut self, text: &str, priority: bool, out: &mut Vec<RoomEvent>) {
        let Some(channel) = self.channel.as_mut() else {
            return;
        };
        let sent = if priority {
            channel.end.send_priority(text)
        } else {
            channel.end.send(text)
        };
        let number = channel.number;
        for bytes in sent.unwrap_or_default() {
            Self::send(
                out,
                &ClientFrame::ChannelMsg {
                    channel: number,
                    bytes,
                },
            );
        }
    }

    fn on_channel(&mut self, events: Vec<ChannelEvent>, out: &mut Vec<RoomEvent>) {
        for event in events {
            match event {
                ChannelEvent::Send(bytes) => {
                    if let Some(number) = self.channel.as_ref().map(|c| c.number) {
                        Self::send(
                            out,
                            &ClientFrame::ChannelMsg {
                                channel: number,
                                bytes,
                            },
                        );
                    }
                }
                ChannelEvent::Ready => {
                    out.push(RoomEvent::ChannelReady);
                    self.verified_heads(out);
                }
                ChannelEvent::Frame(text) | ChannelEvent::Priority(text) => {
                    out.push(RoomEvent::Message(text));
                }
                ChannelEvent::Ended(failure) => {
                    if let Some(channel) = self.channel.take() {
                        Self::send(
                            out,
                            &ClientFrame::ChannelClose {
                                channel: channel.number,
                                reason: failure.reason(),
                            },
                        );
                    }
                    out.push(RoomEvent::ChannelEnded(match failure {
                        ChannelFailure::Unverified | ChannelFailure::Protocol => {
                            ChannelEndWord::NotVerified
                        }
                        ChannelFailure::HandshakeTimeout => ChannelEndWord::Offline,
                        ChannelFailure::TooLarge | ChannelFailure::Rate => ChannelEndWord::Limited,
                    }));
                }
            }
        }
    }

    pub(super) fn send(out: &mut Vec<RoomEvent>, frame: &ClientFrame) {
        out.push(RoomEvent::Send(frame.encode()));
    }
}
