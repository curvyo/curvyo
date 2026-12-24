//! A connector's connection to its machine room (yccg-cloud adrs.md §d.2.5): the member session
//! that holds the channels apps open to it through the relay.
//!
//! One pure state machine per connection: `Hello` with protocol 6 in subset mode (the connector
//! reads no records), the `Proof`, `Serving` after `Welcome`, the keyring the relay serves
//! replayed as the only source of the peers' keys and roles, keepalive pings, and per channel a
//! [`ChannelEnd`] with the accept rules: the opener must be a current member by this replay, at
//! most [`CHANNELS_PENDING`] channels in their handshake at once, at most [`CHANNELS_MAX`]
//! authenticated channels of which the last is kept for an admin. The caller passes the time and
//! the entropy and carries the bytes; nothing here reads a clock or draws a random byte.
//!
//! The keyring ([`MemberKeyring`]) outlives a connection: the relay's keyring must extend what
//! `keyring.bin` holds or no channel is taken (rollback, criterion 75), and entries an app hands
//! over on any path ([`MachineMember::learn`]) take effect at once.

mod keyring;
mod leave;

use std::collections::{BTreeMap, BTreeSet};

pub use keyring::{Extension, LearnError, MemberKeyring, SERVED_CAP};

use curvyo_crypto_core::keyring::{Entry, EntryHash, Role};
use curvyo_crypto_core::noise::Prologue;
use curvyo_crypto_core::{Identity, IdentityKeys, MemberId};

use crate::channel::{ChannelEnd, ChannelEvent};
use crate::frame::{
    ChannelReason, ClientFrame, PROTOCOL_MACHINE, RefusalReason, RelayFrame, RoomId,
};
use crate::relay::relay_proof_message;
use crate::time::Millis;

/// Channels at once in their handshake (accepted, not yet authenticated).
pub const CHANNELS_PENDING: usize = 4;
/// Authenticated channels at once; the last place is kept for an admin of the room (ADR m3wr J7).
pub const CHANNELS_MAX: usize = 8;
/// How often the connector pings the relay.
pub const MEMBER_PING_MS: u64 = 20_000;
/// A link from which nothing arrived for this long is dead (the relay's `KEEPALIVE_DEAD`).
pub const MEMBER_DEAD_MS: u64 = 50_000;
/// How long the relay may take from `Hello` to `Welcome` or a refusal: a proof the relay neither
/// admits nor refuses (a room it does not hold, an identity its keyring does not list) is given
/// up after this.
pub const MEMBER_ADMISSION_MS: u64 = 10_000;

/// What a received frame or the passing time produced, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberOutput {
    /// Bytes for the relay, one WebSocket binary message.
    Send(Vec<u8>),
    /// The relay admitted the connection to the room.
    Admitted,
    /// The relay named the room's owner (`Owner`; empty when the cloud names nobody).
    Owner(String),
    /// The relay refused the connection; it is closed.
    Refused(RefusalReason),
    /// No `Welcome` and no refusal within [`MEMBER_ADMISSION_MS`] of the `Hello`.
    NotAdmitted,
    /// Nothing arrived for [`MEMBER_DEAD_MS`]: the link is dead.
    Dead,
    /// An opener the connector does not accept: `not-a-member`, `limit` or `handshake`.
    ChannelRefused {
        /// The opener's member id.
        member: MemberId,
        /// The word of `admin.log`'s `channel-refused`.
        reason: &'static str,
    },
    /// A channel is authenticated: its peer and role by the connector's own replay.
    ChannelReady {
        /// The channel's number on this connection.
        channel: u32,
        /// The peer's identity.
        identity: Identity,
        /// Its role in the machine room.
        role: Role,
    },
    /// A whole frame on a channel, in order.
    Frame {
        /// The channel.
        channel: u32,
        /// The frame's text.
        text: String,
    },
    /// A priority frame (Stop, Pause), before every queued frame of its channel.
    Priority {
        /// The channel.
        channel: u32,
        /// The frame's text.
        text: String,
    },
    /// A channel that was ready has ended (closed by either side, failed, or its peer gone).
    ChannelEnded {
        /// The channel.
        channel: u32,
    },
    /// Accepted keyring entries `keyring.bin` lacks, E3-encoded, in causal order: the caller
    /// appends them before anything else of this batch.
    Persist(Vec<Vec<u8>>),
    /// A member the keyring no longer lists (its LAN pairing by member id ends too, §d.2.6).
    Removed(MemberId),
    /// The relay's keyring lacks entries `keyring.bin` holds: an older member list. The
    /// connection is over and takes no channel.
    Rollback,
    /// The relay's keyring has no root or not the pinned genesis (`link.json`'s `genesis`):
    /// another machine room. The connection is over and takes no channel; nothing of it was
    /// applied.
    Mismatch,
    /// The relay took the connector's self-removal ([`MachineMember::leave`]) and closed the
    /// connection.
    Left,
}

/// Where the connection is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// `Hello` sent; waiting for `Challenge`.
    Hello,
    /// `Proof` sent; waiting for `Welcome`.
    Proven,
    /// `Welcome` came; the relay's keyring follows it, and the `Pong` to the connector's `Ping`
    /// right after `Serving` marks its end: then it is checked against `keyring.bin`.
    Welcomed,
    Admitted,
    /// Refused, dead or given up: nothing more happens.
    Over,
}

struct Channel {
    end: ChannelEnd,
    identity: Identity,
    ready: bool,
    /// The peer's role when the channel became ready; a channel whose peer's role changes ends
    /// (review S3).
    role: Option<Role>,
}

/// The connector's side of one connection to its machine room.
pub struct MachineMember {
    keys: IdentityKeys,
    room: RoomId,
    prologue: Prologue,
    stage: Stage,
    started: Millis,
    last_heard: Millis,
    last_ping: Millis,
    ring: MemberKeyring,
    /// The members by `keyring.bin` when the connection started.
    members_at_start: BTreeSet<MemberId>,
    /// What the relay served on this connection.
    served: BTreeSet<EntryHash>,
    /// While a rotation waits, only an admin's channel is taken (§d.2.9).
    admins_only: bool,
    channels: BTreeMap<u32, Channel>,
    /// The self-removal was sent ([`MachineMember::leave`]).
    leaving: bool,
}

impl MachineMember {
    /// A new connection of `keys` to `room` on the relay at `relay_url` (the address both sides
    /// bind into the Noise prologue); the first output is the `Hello`.
    #[must_use]
    pub fn start(
        keys: IdentityKeys,
        room: RoomId,
        relay_url: &str,
        now: Millis,
    ) -> (Self, Vec<MemberOutput>) {
        Self::start_with(keys, room, relay_url, MemberKeyring::default(), now)
    }

    /// [`Self::start`] with the keyring the connector holds (`keyring.bin` and what it learnt).
    #[must_use]
    pub fn start_with(
        keys: IdentityKeys,
        room: RoomId,
        relay_url: &str,
        ring: MemberKeyring,
        now: Millis,
    ) -> (Self, Vec<MemberOutput>) {
        let hello = ClientFrame::Hello {
            protocol: PROTOCOL_MACHINE,
            room,
            since_seq: u64::MAX,
            identity: keys.identity().member,
        };
        let member = Self {
            prologue: Prologue::new(&room.document_id(), relay_url),
            keys,
            room,
            stage: Stage::Hello,
            started: now,
            last_heard: now,
            last_ping: now,
            members_at_start: ring.members(),
            ring,
            served: BTreeSet::new(),
            admins_only: false,
            channels: BTreeMap::new(),
            leaving: false,
        };
        (member, vec![MemberOutput::Send(hello.encode())])
    }

    /// Whether the relay admitted the connection and it is not over.
    #[must_use]
    pub fn is_admitted(&self) -> bool {
        self.stage == Stage::Admitted
    }

    /// Whether the connection is over (refused, dead or given up).
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.stage == Stage::Over
    }

    /// The keyring as this connection holds it.
    #[must_use]
    pub fn keyring(&self) -> &MemberKeyring {
        &self.ring
    }

    /// The keyring, for the next connection.
    #[must_use]
    pub fn into_keyring(self) -> MemberKeyring {
        self.ring
    }

    /// While a rotation waits, only an admin's channel is taken; the open ones of members end.
    pub fn set_admins_only(&mut self, on: bool) -> Vec<MemberOutput> {
        self.admins_only = on;
        let mut out = Vec::new();
        if on {
            let members: Vec<u32> = self
                .channels
                .iter()
                .filter(|(_, c)| {
                    self.participant(&c.identity.member)
                        .is_none_or(|(_, role)| role != Role::Admin)
                })
                .map(|(n, _)| *n)
                .collect();
            for channel in members {
                self.end_channel(channel, ChannelReason::Closed, &mut out);
            }
        }
        out
    }

    /// Entries an app handed over on any path (`KeyringEntries`): checked by the replay and
    /// applied at once; a removed member's channels end.
    ///
    /// # Errors
    /// [`LearnError`]; nothing is taken then.
    pub fn learn(&mut self, encoded: &[Vec<u8>]) -> Result<Vec<MemberOutput>, LearnError> {
        let extension = self.ring.learn(encoded)?;
        let mut out = Vec::new();
        self.apply(extension, &mut out);
        Ok(out)
    }

    /// The authenticated channels.
    #[must_use]
    pub fn ready_channels(&self) -> usize {
        self.channels.values().filter(|c| c.ready).count()
    }

    /// Handles one message from the relay; `entropy` is 32 fresh bytes, used when the message
    /// opens a channel.
    pub fn receive(&mut self, bytes: &[u8], now: Millis, entropy: [u8; 32]) -> Vec<MemberOutput> {
        let mut out = Vec::new();
        if self.stage == Stage::Over {
            return out;
        }
        self.last_heard = now;
        let Ok(frame) = RelayFrame::decode(bytes) else {
            // A relay frame this build cannot read: the relay speaks something else.
            self.stage = Stage::Over;
            out.push(MemberOutput::Refused(RefusalReason::Protocol));
            return out;
        };
        if self.left_by(&frame) {
            out.push(MemberOutput::Left);
            return out;
        }
        match frame {
            RelayFrame::Challenge { nonce } if self.stage == Stage::Hello => {
                let proof = ClientFrame::Proof {
                    signature: self.keys.sign(&relay_proof_message(self.room, &nonce)),
                };
                self.stage = Stage::Proven;
                out.push(MemberOutput::Send(proof.encode()));
            }
            RelayFrame::Welcome { .. } if self.stage == Stage::Proven => {
                self.stage = Stage::Welcomed;
                out.push(MemberOutput::Send(ClientFrame::Serving.encode()));
                out.push(MemberOutput::Send(ClientFrame::Ping.encode()));
            }
            RelayFrame::Pong if self.stage == Stage::Welcomed => self.keyring_served(&mut out),
            // Before the keyring is checked no channel is taken; the app opens it again.
            RelayFrame::ChannelIncoming { channel, from, .. } if self.stage == Stage::Welcomed => {
                out.push(refuse(channel, ChannelReason::Limit));
                out.push(MemberOutput::ChannelRefused {
                    member: from,
                    reason: "starting",
                });
            }
            RelayFrame::Refused { reason } => {
                self.stage = Stage::Over;
                out.push(MemberOutput::Refused(reason));
            }
            RelayFrame::Keyring { entry } => self.on_keyring(&entry, &mut out),
            RelayFrame::Owner { name } => out.push(MemberOutput::Owner(name)),
            RelayFrame::ChannelIncoming {
                channel,
                from,
                handshake,
            } if self.stage == Stage::Admitted => {
                self.on_incoming(channel, from, &handshake, (now, entropy), &mut out);
            }
            RelayFrame::ChannelData { channel, bytes } => {
                if let Some(slot) = self.channels.get_mut(&channel) {
                    let events = slot.end.receive(&bytes, now);
                    self.on_events(channel, events, &mut out);
                }
            }
            RelayFrame::ChannelEnded { channel, .. } => {
                if let Some(slot) = self.channels.remove(&channel)
                    && slot.ready
                {
                    out.push(MemberOutput::ChannelEnded { channel });
                }
            }
            _ => {}
        }
        out
    }

    /// The relay's keyring is all here: it must hold every entry of `keyring.bin` (else a
    /// rollback ends the connection), then it takes effect.
    fn keyring_served(&mut self, out: &mut Vec<MemberOutput>) {
        self.ring.refresh();
        if !self.ring.root_is_pinned() {
            self.stage = Stage::Over;
            out.push(MemberOutput::Mismatch);
            return;
        }
        if !self.ring.extends_stored(&self.served) {
            self.stage = Stage::Over;
            out.push(MemberOutput::Rollback);
            return;
        }
        self.stage = Stage::Admitted;
        let before = std::mem::take(&mut self.members_at_start);
        let extension = self.ring.settle(&before);
        self.apply(extension, out);
        out.push(MemberOutput::Admitted);
    }

    /// The passing time: a ping when due, the dead link, the admission given up, and each
    /// channel's pace and handshake deadline.
    pub fn tick(&mut self, now: Millis) -> Vec<MemberOutput> {
        let mut out = Vec::new();
        if self.stage == Stage::Over {
            return out;
        }
        if now.since(self.last_heard) >= MEMBER_DEAD_MS {
            self.stage = Stage::Over;
            out.push(MemberOutput::Dead);
            return out;
        }
        if self.stage != Stage::Admitted && now.since(self.started) >= MEMBER_ADMISSION_MS {
            self.stage = Stage::Over;
            out.push(MemberOutput::NotAdmitted);
            return out;
        }
        if now.since(self.last_ping) >= MEMBER_PING_MS {
            self.last_ping = now;
            out.push(MemberOutput::Send(ClientFrame::Ping.encode()));
        }
        let numbers: Vec<u32> = self.channels.keys().copied().collect();
        for channel in numbers {
            if let Some(slot) = self.channels.get_mut(&channel) {
                let events = slot.end.tick(now);
                self.on_events(channel, events, &mut out);
            }
        }
        out
    }

    /// A frame for the app on `channel`; parts beyond the credit wait in the channel. Nothing
    /// when the channel is not ready.
    pub fn send(&mut self, channel: u32, text: &str) -> Vec<MemberOutput> {
        let mut out = Vec::new();
        let Some(slot) = self.channels.get_mut(&channel).filter(|c| c.ready) else {
            return out;
        };
        match slot.end.send(text) {
            Ok(messages) => out.extend(
                messages
                    .into_iter()
                    .map(|bytes| channel_msg(channel, bytes)),
            ),
            Err(_) => self.end_channel(channel, ChannelReason::TooLarge, &mut out),
        }
        out
    }

    /// Closes `channel` from this side (`ChannelClose{closed}`).
    pub fn close(&mut self, channel: u32) -> Vec<MemberOutput> {
        self.close_with(channel, ChannelReason::Closed)
    }

    /// Ends `channel` for `reason` (a priority record that is neither Stop nor Pause ends it
    /// `protocol`, adrs.md §d.2.3).
    pub fn close_with(&mut self, channel: u32, reason: ChannelReason) -> Vec<MemberOutput> {
        let mut out = Vec::new();
        self.end_channel(channel, reason, &mut out);
        out
    }

    fn on_keyring(&mut self, bytes: &[u8], out: &mut Vec<MemberOutput>) {
        let Ok(entry) = Entry::decode(bytes) else {
            return;
        };
        let Some(hash) = self.ring.served(entry) else {
            return;
        };
        self.served.insert(hash);
        if self.stage != Stage::Admitted {
            // Checked against `keyring.bin` at `Welcome`, before any of it takes effect.
            return;
        }
        let before = self.ring.members();
        let extension = self.ring.settle(&before);
        self.apply(extension, out);
    }

    /// An extension of the keyring takes effect: persisted first, then a removed member loses its
    /// channels at once, and so does a member whose role changed (review S3).
    fn apply(&mut self, extension: Extension, out: &mut Vec<MemberOutput>) {
        if !extension.persist.is_empty() {
            out.push(MemberOutput::Persist(extension.persist));
        }
        for member in extension.removed {
            if member != self.own_member() {
                out.push(MemberOutput::Removed(member));
            }
        }
        let gone: Vec<u32> = self
            .channels
            .iter()
            .filter(|(_, c)| match self.participant(&c.identity.member) {
                None => true,
                Some((_, role)) => c.ready && c.role != Some(role),
            })
            .map(|(n, _)| *n)
            .collect();
        for channel in gone {
            self.end_channel(channel, ChannelReason::Closed, out);
        }
    }

    /// The current participant `member` by the connector's own replay.
    fn participant(&self, member: &MemberId) -> Option<(Identity, Role)> {
        if *member == self.own_member() {
            return None;
        }
        self.ring.participant(member)
    }

    fn own_member(&self) -> MemberId {
        self.keys.identity().member
    }

    fn on_incoming(
        &mut self,
        channel: u32,
        from: MemberId,
        handshake: &[u8],
        (now, entropy): (Millis, [u8; 32]),
        out: &mut Vec<MemberOutput>,
    ) {
        if self.channels.contains_key(&channel) {
            self.end_channel(channel, ChannelReason::Protocol, out);
            return;
        }
        let Some((identity, _)) = self.participant(&from) else {
            out.push(refuse(channel, ChannelReason::Protocol));
            out.push(MemberOutput::ChannelRefused {
                member: from,
                reason: "not-a-member",
            });
            return;
        };
        let pending = self.channels.values().filter(|c| !c.ready).count();
        if pending >= CHANNELS_PENDING {
            out.push(refuse(channel, ChannelReason::Limit));
            out.push(MemberOutput::ChannelRefused {
                member: from,
                reason: "limit",
            });
            return;
        }
        let Ok((end, answer)) = ChannelEnd::accept(
            &self.keys,
            &identity,
            &self.prologue,
            entropy,
            handshake,
            now,
        ) else {
            out.push(refuse(channel, ChannelReason::Protocol));
            out.push(MemberOutput::ChannelRefused {
                member: from,
                reason: "handshake",
            });
            return;
        };
        self.channels.insert(
            channel,
            Channel {
                end,
                identity,
                ready: false,
                role: None,
            },
        );
        out.push(channel_msg(channel, answer));
    }

    fn on_events(&mut self, channel: u32, events: Vec<ChannelEvent>, out: &mut Vec<MemberOutput>) {
        for event in events {
            match event {
                ChannelEvent::Send(bytes) => out.push(channel_msg(channel, bytes)),
                ChannelEvent::Ready => self.on_ready(channel, out),
                ChannelEvent::Frame(text) => out.push(MemberOutput::Frame { channel, text }),
                ChannelEvent::Priority(text) => out.push(MemberOutput::Priority { channel, text }),
                ChannelEvent::Ended(failure) => {
                    let ready = self.channels.remove(&channel).is_some_and(|c| c.ready);
                    out.push(refuse(channel, failure.reason()));
                    if ready {
                        out.push(MemberOutput::ChannelEnded { channel });
                    }
                }
            }
            if !self.channels.contains_key(&channel) {
                return;
            }
        }
    }

    /// A channel's first transport message verified: it counts against [`CHANNELS_MAX`], whose
    /// last place only an admin takes.
    fn on_ready(&mut self, channel: u32, out: &mut Vec<MemberOutput>) {
        let Some(identity) = self.channels.get(&channel).map(|c| c.identity) else {
            return;
        };
        let Some((_, role)) = self.participant(&identity.member) else {
            self.end_channel(channel, ChannelReason::Protocol, out);
            return;
        };
        let ready = self.ready_channels();
        let full = ready >= CHANNELS_MAX || (ready + 1 == CHANNELS_MAX && role != Role::Admin);
        if full || (self.admins_only && role != Role::Admin) {
            self.channels.remove(&channel);
            out.push(refuse(channel, ChannelReason::Limit));
            out.push(MemberOutput::ChannelRefused {
                member: identity.member,
                reason: if full { "limit" } else { "rotation" },
            });
            return;
        }
        if let Some(slot) = self.channels.get_mut(&channel) {
            slot.ready = true;
            slot.role = Some(role);
        }
        out.push(MemberOutput::ChannelReady {
            channel,
            identity,
            role,
        });
    }

    fn end_channel(&mut self, channel: u32, reason: ChannelReason, out: &mut Vec<MemberOutput>) {
        let Some(slot) = self.channels.remove(&channel) else {
            return;
        };
        out.push(refuse(channel, reason));
        if slot.ready {
            out.push(MemberOutput::ChannelEnded { channel });
        }
    }
}

fn channel_msg(channel: u32, bytes: Vec<u8>) -> MemberOutput {
    MemberOutput::Send(ClientFrame::ChannelMsg { channel, bytes }.encode())
}

fn refuse(channel: u32, reason: ChannelReason) -> MemberOutput {
    MemberOutput::Send(ClientFrame::ChannelClose { channel, reason }.encode())
}
