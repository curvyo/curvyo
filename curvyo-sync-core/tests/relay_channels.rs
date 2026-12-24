//! The relay's connector channels of protocol 6 (yccg-cloud adrs.md §d.2.1; criteria 70 server
//! side, 71, 94 pure part): opening to a member's newest connection, numbers per connection, one
//! `offline` answer for "not connected" and "not a member", the limits and rates per connection,
//! `gone` when a side's connection ends, nothing stored, and a machine room refusing a `Hello`
//! below 6 only after a valid proof.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::assert_is_empty)]

mod support;

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap};
use curvyo_crypto_core::{EpochKey, IdentityKeys, MemberId, wrap_epoch_key};
use curvyo_sync_core::{
    CHANNEL_MESSAGE_BURST, CHANNEL_OPENS_PER_MINUTE, CHANNELS_PER_CONNECTION, ChannelReason,
    ClientFrame, ConnectionId, MemoryStore, Millis, PROTOCOL_MACHINE, PROTOCOL_TAGS, RefusalReason,
    Relay, RelayFrame, RelayOutput, RoomId,
};
use support::{ROOM, device};

const NOW: Millis = Millis(1_800_000_000_000);
const OTHER_ROOM: RoomId = RoomId([0x0e; 16]);

fn key() -> EpochKey {
    EpochKey::from_bytes([0x41; 32])
}

/// The room with devices 1 (an app) and 2 (the connector) as its admins.
fn genesis(room: RoomId) -> Entry {
    let admins = vec![device(1).identity(), device(2).identity()];
    let epoch0_wraps = admins
        .iter()
        .map(|me| RecipientWrap {
            member: me.member,
            wrap: wrap_epoch_key(&key(), 0, room.document_id(), me, [7; 32]).unwrap(),
        })
        .collect();
    Entry::sign(
        Vec::new(),
        &device(1),
        Payload::Genesis {
            document_id: room.document_id(),
            admins,
            epoch0_wraps,
        },
    )
    .unwrap()
}

fn sends(out: &[RelayOutput], to: ConnectionId) -> Vec<RelayFrame> {
    out.iter()
        .filter_map(|o| match o {
            RelayOutput::Send { connection, frame } if *connection == to => Some(frame.clone()),
            _ => None,
        })
        .collect()
}

fn ended(out: &[RelayOutput], to: ConnectionId) -> Vec<(u32, ChannelReason)> {
    sends(out, to)
        .into_iter()
        .filter_map(|f| match f {
            RelayFrame::ChannelEnded { channel, reason } => Some((channel, reason)),
            _ => None,
        })
        .collect()
}

fn refused(out: &[RelayOutput], conn: ConnectionId) -> Option<RefusalReason> {
    sends(out, conn).iter().find_map(|f| match f {
        RelayFrame::Refused { reason } => Some(*reason),
        _ => None,
    })
}

fn stores_nothing(out: &[RelayOutput]) {
    assert!(
        !out.iter().any(|o| matches!(o, RelayOutput::Store(_))),
        "{out:?}"
    );
}

struct Rig {
    relay: Relay,
    store: MemoryStore,
}

impl Rig {
    /// `ROOM` and `OTHER_ROOM` founded, nobody connected.
    fn new() -> Self {
        let mut rig = Self {
            relay: Relay::new(),
            store: MemoryStore::new(),
        };
        for room in [ROOM, OTHER_ROOM] {
            let (conn, _) = rig.enter_room(&device(1), PROTOCOL_MACHINE, room, true);
            let entry = genesis(room).encode().unwrap();
            rig.send(conn, &ClientFrame::Keyring { entry }, NOW);
            rig.relay.disconnect(conn);
        }
        rig
    }

    fn send(&mut self, conn: ConnectionId, frame: &ClientFrame, now: Millis) -> Vec<RelayOutput> {
        let out = self.relay.receive(conn, &frame.encode(), now, [9; 32]);
        self.store.settle(out)
    }

    fn enter_room(
        &mut self,
        who: &IdentityKeys,
        protocol: u16,
        room: RoomId,
        valid_proof: bool,
    ) -> (ConnectionId, Vec<RelayOutput>) {
        let conn = self.relay.connect();
        let hello = ClientFrame::Hello {
            protocol,
            room,
            since_seq: 0,
            identity: who.identity().member,
        };
        let out = self.send(conn, &hello, NOW);
        let Some(RelayFrame::Challenge { nonce }) = sends(&out, conn).first().cloned() else {
            panic!("a challenge: {out:?}");
        };
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&room.0);
        message.extend_from_slice(&nonce);
        let signer = if valid_proof { who.clone() } else { device(9) };
        let proof = ClientFrame::Proof {
            signature: signer.sign(&message),
        };
        let out = self.send(conn, &proof, NOW);
        (conn, out)
    }

    fn enter(&mut self, who: u8, protocol: u16) -> ConnectionId {
        let (conn, out) = self.enter_room(&device(who), protocol, ROOM, true);
        assert!(
            sends(&out, conn)
                .iter()
                .any(|f| matches!(f, RelayFrame::Welcome { .. })),
            "{out:?}"
        );
        conn
    }

    fn open(&mut self, from: ConnectionId, channel: u32, target: MemberId) -> Vec<RelayOutput> {
        self.send(
            from,
            &ClientFrame::ChannelOpen {
                channel,
                target,
                handshake: vec![0xa1; 49],
            },
            NOW,
        )
    }

    fn msg(
        &mut self,
        from: ConnectionId,
        channel: u32,
        bytes: Vec<u8>,
        now: Millis,
    ) -> Vec<RelayOutput> {
        self.send(from, &ClientFrame::ChannelMsg { channel, bytes }, now)
    }
}

fn member(n: u8) -> MemberId {
    device(n).identity().member
}

#[test]
fn a_channel_opens_routes_both_ways_under_each_sides_number_and_stores_nothing() {
    let mut rig = Rig::new();
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let app = rig.enter(1, PROTOCOL_MACHINE);
    let out = rig.open(app, 42, member(2));
    stores_nothing(&out);
    assert_eq!(
        sends(&out, connector),
        [RelayFrame::ChannelIncoming {
            channel: 1,
            from: member(1),
            handshake: vec![0xa1; 49],
        }]
    );
    assert!(sends(&out, app).is_empty());
    let out = rig.msg(connector, 1, vec![1, 2], NOW);
    stores_nothing(&out);
    assert_eq!(
        sends(&out, app),
        [RelayFrame::ChannelData {
            channel: 42,
            bytes: vec![1, 2],
        }]
    );
    let out = rig.msg(app, 42, vec![3], NOW);
    assert_eq!(
        sends(&out, connector),
        [RelayFrame::ChannelData {
            channel: 1,
            bytes: vec![3],
        }]
    );
    // A second channel of the app gets the connector's next number.
    let out = rig.open(app, 43, member(2));
    assert!(matches!(
        sends(&out, connector)[..],
        [RelayFrame::ChannelIncoming { channel: 2, .. }]
    ));
    assert_eq!(rig.relay.open_channels(), 2);
    // A close of any reason reaches the other side as `closed`.
    let out = rig.send(
        app,
        &ClientFrame::ChannelClose {
            channel: 42,
            reason: ChannelReason::Protocol,
        },
        NOW,
    );
    stores_nothing(&out);
    assert_eq!(ended(&out, connector), [(1, ChannelReason::Closed)]);
    assert!(sends(&out, app).is_empty());
    assert_eq!(rig.relay.open_channels(), 1);
}

#[test]
fn not_connected_and_not_a_member_get_the_same_offline_answer() {
    let mut rig = Rig::new();
    let app = rig.enter(1, PROTOCOL_MACHINE);
    let not_connected = rig.open(app, 5, member(2));
    let not_a_member = rig.open(app, 5, member(3));
    assert_eq!(not_connected, not_a_member);
    assert_eq!(ended(&not_connected, app), [(5, ChannelReason::Offline)]);
    // A target of protocol 5 cannot read a channel: offline too.
    let old = rig.enter(2, PROTOCOL_TAGS);
    let out = rig.open(app, 6, member(2));
    assert_eq!(ended(&out, app), [(6, ChannelReason::Offline)]);
    assert!(sends(&out, old).is_empty());
    // A member connected in another room is not reachable from this one.
    let (elsewhere, _) = rig.enter_room(&device(2), PROTOCOL_MACHINE, OTHER_ROOM, true);
    let out = rig.open(app, 7, member(2));
    assert_eq!(ended(&out, app), [(7, ChannelReason::Offline)]);
    assert!(sends(&out, elsewhere).is_empty());
    // Opening to oneself: offline.
    let out = rig.open(app, 8, member(1));
    assert_eq!(ended(&out, app), [(8, ChannelReason::Offline)]);
}

#[test]
fn the_newest_connection_of_the_target_gets_the_channel() {
    let mut rig = Rig::new();
    let first = rig.enter(2, PROTOCOL_MACHINE);
    let newest = rig.enter(2, PROTOCOL_MACHINE);
    let app = rig.enter(1, PROTOCOL_MACHINE);
    let out = rig.open(app, 1, member(2));
    assert!(sends(&out, first).is_empty());
    assert_eq!(sends(&out, newest).len(), 1);
}

#[test]
fn a_connection_ending_ends_its_channels_with_gone() {
    let mut rig = Rig::new();
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let app = rig.enter(1, PROTOCOL_MACHINE);
    let app2 = rig.enter(1, PROTOCOL_MACHINE);
    rig.open(app, 10, member(2));
    rig.open(app2, 20, member(2));
    let out = rig.relay.disconnect(connector);
    assert_eq!(ended(&out, app), [(10, ChannelReason::Gone)]);
    assert_eq!(ended(&out, app2), [(20, ChannelReason::Gone)]);
    assert_eq!(rig.relay.open_channels(), 0);
    // The app's number is free again; a message on it is out of place.
    let out = rig.msg(app, 10, vec![1], NOW);
    assert_eq!(ended(&out, app), [(10, ChannelReason::Protocol)]);
    assert_eq!(refused(&out, app), None);
}

#[test]
fn a_refused_connection_ends_its_channels_too() {
    let mut rig = Rig::new();
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let app = rig.enter(1, PROTOCOL_MACHINE);
    rig.open(app, 3, member(2));
    // A malformed frame refuses the app's connection; the connector hears `gone`.
    let out = rig.relay.receive(app, &[0xff], NOW, [9; 32]);
    assert_eq!(refused(&out, app), Some(RefusalReason::Protocol));
    assert_eq!(ended(&out, connector), [(1, ChannelReason::Gone)]);
}

#[test]
fn sixteen_channels_per_connection_and_thirty_opens_a_minute() {
    let mut rig = Rig::new();
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let app = rig.enter(1, PROTOCOL_MACHINE);
    for n in 0..u32::try_from(CHANNELS_PER_CONNECTION).unwrap() {
        let out = rig.open(app, n, member(2));
        assert_eq!(sends(&out, connector).len(), 1, "channel {n}");
    }
    let out = rig.open(app, 99, member(2));
    assert_eq!(ended(&out, app), [(99, ChannelReason::Limit)]);
    assert_eq!(refused(&out, app), None);
    // A second app that opens to the full connector is told `limit` too.
    let other = rig.enter(1, PROTOCOL_MACHINE);
    let out = rig.open(other, 1, member(2));
    assert_eq!(ended(&out, other), [(1, ChannelReason::Limit)]);

    let mut rig = Rig::new();
    let _connector = rig.enter(2, PROTOCOL_MACHINE);
    let app = rig.enter(1, PROTOCOL_MACHINE);
    for n in 0..u32::try_from(CHANNEL_OPENS_PER_MINUTE).unwrap() {
        rig.open(app, n, member(2));
        rig.send(
            app,
            &ClientFrame::ChannelClose {
                channel: n,
                reason: ChannelReason::Closed,
            },
            NOW,
        );
    }
    let out = rig.open(app, 100, member(2));
    assert_eq!(ended(&out, app), [(100, ChannelReason::Rate)]);
    let out = rig.send(
        app,
        &ClientFrame::ChannelOpen {
            channel: 101,
            target: member(2),
            handshake: vec![1],
        },
        NOW.plus(60_000),
    );
    assert!(ended(&out, app).is_empty(), "{out:?}");
}

#[test]
fn a_flood_past_the_message_rate_ends_the_channel_not_the_connection() {
    let mut rig = Rig::new();
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let app = rig.enter(1, PROTOCOL_MACHINE);
    rig.open(app, 1, member(2));
    for _ in 0..CHANNEL_MESSAGE_BURST {
        let out = rig.msg(app, 1, vec![0], NOW);
        assert_eq!(sends(&out, connector).len(), 1);
    }
    let out = rig.msg(app, 1, vec![0], NOW);
    assert_eq!(ended(&out, app), [(1, ChannelReason::Rate)]);
    assert_eq!(ended(&out, connector), [(1, ChannelReason::Rate)]);
    assert_eq!(refused(&out, app), None);
    // 400 a second come back.
    rig.open(app, 2, member(2));
    let later = NOW.plus(1000);
    for _ in 0..400 {
        let out = rig.msg(app, 2, vec![0], later);
        assert_eq!(sends(&out, connector).len(), 1);
    }
    let out = rig.msg(app, 2, vec![0], later);
    assert_eq!(ended(&out, app), [(2, ChannelReason::Rate)]);
}

#[test]
fn an_oversized_body_ends_that_channel_too_large() {
    let mut rig = Rig::new();
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let app = rig.enter(1, PROTOCOL_MACHINE);
    rig.open(app, 1, member(2));
    let out = rig.msg(app, 1, vec![0; 65_536], NOW);
    assert_eq!(ended(&out, app), [(1, ChannelReason::TooLarge)]);
    assert_eq!(ended(&out, connector), [(1, ChannelReason::TooLarge)]);
    let out = rig.send(
        app,
        &ClientFrame::ChannelOpen {
            channel: 2,
            target: member(2),
            handshake: vec![0; 65_536],
        },
        NOW,
    );
    assert_eq!(ended(&out, app), [(2, ChannelReason::TooLarge)]);
    assert!(sends(&out, connector).is_empty());
    let out = rig.msg(app, 3, vec![0; 65_535], NOW);
    assert_eq!(ended(&out, app), [(3, ChannelReason::Protocol)]);
}

#[test]
fn an_open_number_used_again_ends_both_channels() {
    let mut rig = Rig::new();
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let app = rig.enter(1, PROTOCOL_MACHINE);
    rig.open(app, 4, member(2));
    let out = rig.open(app, 4, member(2));
    assert_eq!(ended(&out, app), [(4, ChannelReason::Protocol)]);
    assert_eq!(ended(&out, connector), [(1, ChannelReason::Gone)]);
    assert!(
        !sends(&out, connector)
            .iter()
            .any(|f| matches!(f, RelayFrame::ChannelIncoming { .. }))
    );
}

#[test]
fn a_connection_below_protocol_6_sending_a_channel_frame_is_refused() {
    for frame in [
        ClientFrame::ChannelOpen {
            channel: 1,
            target: member(2),
            handshake: vec![1],
        },
        ClientFrame::ChannelMsg {
            channel: 1,
            bytes: vec![1],
        },
        ClientFrame::ChannelClose {
            channel: 1,
            reason: ChannelReason::Closed,
        },
        ClientFrame::Serving,
    ] {
        let mut rig = Rig::new();
        let old = rig.enter(1, PROTOCOL_TAGS);
        let out = rig.send(old, &frame, NOW);
        assert_eq!(
            refused(&out, old),
            Some(RefusalReason::Protocol),
            "{frame:?}"
        );
    }
}

#[test]
fn a_second_serving_is_malformed() {
    let mut rig = Rig::new();
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let out = rig.send(connector, &ClientFrame::Serving, NOW);
    assert!(out.is_empty(), "{out:?}");
    let out = rig.send(connector, &ClientFrame::Serving, NOW);
    assert_eq!(refused(&out, connector), Some(RefusalReason::Protocol));
}

/// Criterion 41 as built plus d.2.1: a machine room refuses a `Hello` below 6 only once the
/// proof verifies; a bad proof is refused as anywhere, and other rooms admit protocol 5.
#[test]
fn a_machine_room_refuses_below_protocol_6_only_after_a_valid_proof() {
    let mut rig = Rig::new();
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    rig.send(connector, &ClientFrame::Serving, NOW);
    for protocol in [1, 4, PROTOCOL_TAGS] {
        let (conn, out) = rig.enter_room(&device(1), protocol, ROOM, false);
        assert_eq!(
            refused(&out, conn),
            Some(RefusalReason::NotAMember),
            "{protocol}"
        );
        let (conn, out) = rig.enter_room(&device(1), protocol, ROOM, true);
        assert_eq!(
            refused(&out, conn),
            Some(RefusalReason::Protocol),
            "{protocol}"
        );
    }
    let app = rig.enter(1, PROTOCOL_MACHINE);
    assert_ne!(app, connector);
    // The mark is in memory, per room: the other room admits protocol 5.
    let (conn, out) = rig.enter_room(&device(1), PROTOCOL_TAGS, OTHER_ROOM, true);
    assert!(
        sends(&out, conn)
            .iter()
            .any(|f| matches!(f, RelayFrame::Welcome { .. }))
    );
    // A protocol 5 connection admitted before the mark stays.
    let mut rig = Rig::new();
    let early = rig.enter(1, PROTOCOL_TAGS);
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let out = rig.send(connector, &ClientFrame::Serving, NOW);
    assert!(!out.contains(&RelayOutput::Close { connection: early }));
}

/// Criterion 87 (adrs.md §d.2.13): the operator sees a connector's room as online since its
/// connection sent `Serving` and offline once it ends; any other room shows nothing.
#[test]
fn a_connectors_room_is_online_since_its_serving_and_offline_after() {
    use curvyo_sync_core::ConnectorPresence;
    let mut rig = Rig::new();
    assert_eq!(rig.relay.connector_presence(&ROOM), None);
    let connector = rig.enter(2, PROTOCOL_MACHINE);
    let at = Millis(NOW.0 + 5_000);
    rig.send(connector, &ClientFrame::Serving, at);
    assert_eq!(
        rig.relay.connector_presence(&ROOM),
        Some(ConnectorPresence::Online { since: at })
    );
    assert_eq!(rig.relay.connector_presence(&OTHER_ROOM), None);
    rig.relay.disconnect(connector);
    assert_eq!(
        rig.relay.connector_presence(&ROOM),
        Some(ConnectorPresence::Offline)
    );
}
