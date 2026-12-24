//! The app's machine room, channel and enrolment against the sans-I/O relay and the connector's
//! own session (`specs/yccg-cloud` plan D3.1; criteria 67, 69, 71, 84, 93): one in-memory net,
//! delivering in order.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, VecDeque};

use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::Role;
use curvyo_sync_core::machine_member::{MachineMember, MemberOutput};
use curvyo_sync_core::{
    ClientFrame, ConnectionId, MemoryStore, Millis, PairEvent, PairOpener, PairOutput, PairSlots,
    Relay, RelayFrame, RelayOutput, RoomId,
};

use crate::machine_enrol::{EnrolEvent, FoundingEntropy, MachineEnrol};
use crate::machine_room::{ChannelEndWord, MachineRoom, RoomEvent, RoomPin};
use curvyo_crypto_core::keyring::EntryHash;

const URL: &str = "ws://127.0.0.1:8787";
const ROOM: [u8; 16] = [0xc0; 16];
const T0: Millis = Millis(1_800_000_000_000);

fn keys(n: u8) -> IdentityKeys {
    let mut entropy = [0; 64];
    for (i, byte) in entropy.iter_mut().enumerate() {
        *byte = n.wrapping_mul(31).wrapping_add(u8::try_from(i).unwrap());
    }
    IdentityKeys::from_entropy(&entropy)
}

fn entropy(n: u8) -> FoundingEntropy {
    FoundingEntropy {
        room: ROOM,
        epoch_key: [n; 32],
        wrap: [n ^ 0x11; 32],
        nonce: [n ^ 0x22; 24],
    }
}

enum Party {
    App(Box<MachineRoom>),
    Connector(Box<MachineMember>),
    Enrol(Box<MachineEnrol>),
    Opener(Box<PairOpener>),
}

/// The relay with its pairing slots, and the parties on their connections.
struct Net {
    relay: Relay,
    store: MemoryStore,
    slots: PairSlots,
    pairing: Vec<ConnectionId>,
    parties: BTreeMap<ConnectionId, Party>,
    to_relay: VecDeque<(ConnectionId, Vec<u8>)>,
    /// Bytes the relay sent each party that the harness holds back (a tampering cloud).
    tamper: Option<ConnectionId>,
    now: Millis,
    app_events: Vec<RoomEvent>,
    enrol_events: Vec<EnrolEvent>,
    connector_events: Vec<MemberOutput>,
    opener_events: Vec<PairEvent>,
    /// Every message the relay delivered, by connection (for a hostile relay's replay).
    delivered: Vec<(ConnectionId, Vec<u8>)>,
    /// Every message a party sent the relay, by connection.
    sent: Vec<(ConnectionId, Vec<u8>)>,
    /// The machine room's genesis hash as the connector's welcome named it.
    genesis: Option<EntryHash>,
}

impl Net {
    fn new() -> Self {
        Self {
            relay: Relay::new(),
            store: MemoryStore::new(),
            slots: PairSlots::new(),
            pairing: Vec::new(),
            parties: BTreeMap::new(),
            to_relay: VecDeque::new(),
            tamper: None,
            now: T0,
            app_events: Vec::new(),
            enrol_events: Vec::new(),
            connector_events: Vec::new(),
            opener_events: Vec::new(),
            delivered: Vec::new(),
            sent: Vec::new(),
            genesis: None,
        }
    }

    /// The pin a group device reads from the devices list: the enrolment's genesis.
    fn pin(&self) -> RoomPin {
        RoomPin {
            genesis: self.genesis,
            heads: Vec::new(),
        }
    }

    fn add(&mut self, party: Party, pairing: bool) -> ConnectionId {
        let connection = self.relay.connect();
        if pairing {
            self.pairing.push(connection);
        }
        self.parties.insert(connection, party);
        connection
    }

    fn app(&mut self, room: MachineRoom, out: Vec<RoomEvent>) -> ConnectionId {
        let c = self.add(Party::App(Box::new(room)), false);
        self.app_out(c, out);
        self.settle();
        c
    }

    fn connector(&mut self, n: u8) -> ConnectionId {
        let (member, out) = MachineMember::start(keys(n), RoomId(ROOM), URL, self.now);
        let c = self.add(Party::Connector(Box::new(member)), false);
        self.connector_out(c, out);
        self.settle();
        c
    }

    fn app_out(&mut self, c: ConnectionId, out: Vec<RoomEvent>) {
        for event in out {
            match event {
                RoomEvent::Send(bytes) => self.to_relay.push_back((c, bytes)),
                other => self.app_events.push(other),
            }
        }
    }

    fn connector_out(&mut self, c: ConnectionId, out: Vec<MemberOutput>) {
        for event in out {
            match event {
                MemberOutput::Send(bytes) => self.to_relay.push_back((c, bytes)),
                other => self.connector_events.push(other),
            }
        }
    }

    fn enrol_out(&mut self, c: ConnectionId, out: Vec<EnrolEvent>) {
        for event in out {
            match event {
                EnrolEvent::Send(bytes) => self.to_relay.push_back((c, bytes)),
                EnrolEvent::Close => {
                    self.settle_relay();
                    let out = self.slots.disconnect(c);
                    self.route(out);
                }
                other => self.enrol_events.push(other),
            }
        }
    }

    fn pair_out(&mut self, c: ConnectionId, out: Vec<PairOutput>) {
        for event in out {
            match event {
                PairOutput::Send(bytes) => self.to_relay.push_back((c, bytes)),
                PairOutput::Close => {}
                PairOutput::Event(event) => self.opener_events.push(event),
            }
        }
    }

    fn route(&mut self, out: Vec<RelayOutput>) {
        for output in self.store.settle(out) {
            if let RelayOutput::Send { connection, frame } = output {
                let mut bytes = frame.encode();
                if self.tamper == Some(connection)
                    && matches!(frame, RelayFrame::ChannelData { .. })
                {
                    let last = bytes.len() - 1;
                    bytes[last] ^= 1;
                }
                self.deliver(connection, &bytes);
            }
        }
    }

    fn deliver(&mut self, c: ConnectionId, bytes: &[u8]) {
        self.delivered.push((c, bytes.to_vec()));
        let now = self.now;
        let Some(party) = self.parties.get_mut(&c) else {
            return;
        };
        match party {
            Party::App(room) => {
                let out = room.receive(bytes, now);
                self.app_out(c, out);
            }
            Party::Connector(member) => {
                let out = member.receive(bytes, now, [0x77; 32]);
                self.connector_out(c, out);
            }
            Party::Enrol(enrol) => {
                let out = enrol.receive(bytes);
                self.enrol_out(c, out);
            }
            Party::Opener(opener) => {
                let out = opener.receive(bytes);
                self.pair_out(c, out);
            }
        }
    }

    fn settle_relay(&mut self) {
        while let Some((c, bytes)) = self.to_relay.pop_front() {
            self.sent.push((c, bytes.clone()));
            let out = if self.pairing.contains(&c) {
                self.slots.receive(c, &bytes, self.now, [0x31; 32])
            } else {
                self.relay.receive(c, &bytes, self.now, [9; 32])
            };
            self.route(out);
        }
    }

    fn settle(&mut self) {
        for _ in 0..64 {
            self.settle_relay();
            if self.to_relay.is_empty() {
                return;
            }
        }
    }

    fn room(&mut self, c: ConnectionId) -> &mut MachineRoom {
        match self.parties.get_mut(&c) {
            Some(Party::App(room)) => room,
            _ => panic!("not an app"),
        }
    }

    fn act(&mut self, c: ConnectionId, act: impl FnOnce(&mut MachineRoom) -> Vec<RoomEvent>) {
        let out = act(self.room(c));
        self.app_out(c, out);
        self.settle();
    }

    fn connector_send(&mut self, c: ConnectionId, channel: u32, text: &str) {
        let Some(Party::Connector(member)) = self.parties.get_mut(&c) else {
            panic!("not a connector");
        };
        let out = member.send(channel, text);
        self.connector_out(c, out);
        self.settle();
    }

    /// The relay's clock moves on and every party ticks.
    fn advance(&mut self, ms: u64) {
        self.now = self.now.plus(ms);
        let now = self.now;
        let ids: Vec<ConnectionId> = self.parties.keys().copied().collect();
        for c in ids {
            match self.parties.get_mut(&c) {
                Some(Party::App(room)) => {
                    let out = room.tick(now);
                    self.app_out(c, out);
                }
                Some(Party::Connector(member)) => {
                    let out = member.tick(now);
                    self.connector_out(c, out);
                }
                _ => {}
            }
        }
        self.settle();
    }
}

/// The connector's slot opened and the owner's app joined its code; returns the opener's and the
/// joiner's connections and the code.
fn joined(net: &mut Net) -> (ConnectionId, ConnectionId, String) {
    let mut opener =
        PairOpener::machine(URL, keys(2), "Laser PC", Some([0x5f; 32]), [2; 32]).unwrap();
    let out = opener.start().unwrap();
    let oc = net.add(Party::Opener(Box::new(opener)), true);
    net.pair_out(oc, out);
    net.settle();
    let code = net
        .opener_events
        .iter()
        .find_map(|e| match e {
            PairEvent::Code { code, .. } => Some(code.clone()),
            _ => None,
        })
        .expect("a code");
    let (enrol, out) = MachineEnrol::join(URL, &code, keys(1), "Marc's laptop", [3; 32]).unwrap();
    let ec = net.add(Party::Enrol(Box::new(enrol)), true);
    net.enrol_out(ec, out);
    net.settle();
    (oc, ec, code)
}

/// The enrolment from the connector's code to the welcome; returns the net and the founding app's
/// connection.
fn enrolled() -> (Net, ConnectionId) {
    let mut net = Net::new();
    let (_, ec, _) = joined(&mut net);
    let compare = net
        .enrol_events
        .iter()
        .find_map(|e| match e {
            EnrolEvent::Compare {
                name,
                fingerprint,
                words,
            } => Some((name.clone(), fingerprint.clone(), *words)),
            _ => None,
        })
        .expect("a comparison");
    assert_eq!(compare.0, "Laser PC");
    assert_eq!(
        compare.1,
        keys(2).identity().fingerprint(),
        "criterion 67 c: the connector's identity in 0096's form"
    );
    let opener_words = net
        .opener_events
        .iter()
        .find_map(|e| match e {
            PairEvent::Compare { words, .. } => Some(*words),
            _ => None,
        })
        .unwrap();
    assert_eq!(compare.2, opener_words, "the same four words on both sides");

    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let founded = enrol.pair(&entropy(4)).expect("founded");
    assert_eq!(founded.record.lan_spki_sha256, Some([0x5f; 32]));
    assert_eq!(founded.record.connector, keys(2).identity());
    let (room, out) = MachineRoom::found(
        keys(1),
        founded.room,
        URL,
        "Marc's laptop",
        founded.founding,
        net.now,
    );
    let ac = net.app(room, out);
    assert!(net.room(ac).is_admitted());
    assert_eq!(net.room(ac).role(), Some(Role::Admin));
    assert!(
        net.app_events.contains(&RoomEvent::RecordStored),
        "the relay acknowledged the record before the welcome"
    );
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let out = enrol.welcome();
    net.enrol_out(ec, out);
    net.settle();
    assert!(net.enrol_events.contains(&EnrolEvent::Enrolled));
    let enrolled = net.opener_events.iter().find_map(|e| match e {
        PairEvent::Enrolled {
            room, genesis_hash, ..
        } => Some((*room, *genesis_hash)),
        _ => None,
    });
    let (room, genesis) = enrolled.expect("the connector got the welcome");
    assert_eq!(room, RoomId(ROOM).document_id());
    net.genesis = Some(EntryHash(genesis));
    (net, ac)
}

#[path = "machine_enrol_tests.rs"]
mod enrol_tests;
#[path = "machine_room_pin_tests.rs"]
mod pin_tests;

#[test]
fn d3_67_the_app_joins_the_code_compares_and_founds_the_machine_room() {
    let (net, _) = enrolled();
    assert!(
        !net.enrol_events
            .iter()
            .any(|e| matches!(e, EnrolEvent::Failed(_)))
    );
}

#[test]
fn d3_69_a_second_device_reads_the_record_and_talks_to_the_connector_through_a_channel() {
    let (mut net, _) = enrolled();
    let kc = net.connector(2);
    assert!(
        net.connector_events.contains(&MemberOutput::Admitted),
        "{:?}",
        net.connector_events
    );
    // The same owner device on a fresh connection (a reload): it reads the record.
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        net.pin(),
        net.now,
    );
    let ac = net.app(room, out);
    let record = net.room(ac).record().cloned().expect("the record");
    assert_eq!(record.name, "Laser PC");
    assert!(net.room(ac).connector_in_room());
    net.act(ac, |r| r.open_channel(T0, [0x44; 32]));
    assert!(net.room(ac).channel_ready());
    let ready = net.connector_events.iter().find_map(|e| match e {
        MemberOutput::ChannelReady { channel, role, .. } => Some((*channel, *role)),
        _ => None,
    });
    let (channel, role) = ready.expect("the connector took the channel");
    assert_eq!(role, Role::Admin);
    let hello = net
        .connector_events
        .iter()
        .find_map(|e| match e {
            MemberOutput::Frame { text, .. } => Some(text.clone()),
            _ => None,
        })
        .expect("the app's Hello");
    assert!(
        hello.contains("\"client_name\":\"Marc's laptop\""),
        "criterion 93: {hello}"
    );
    net.app_events.clear();
    net.connector_send(kc, channel, r#"{"type":"Pong"}"#);
    assert!(
        net.app_events
            .contains(&RoomEvent::Message(r#"{"type":"Pong"}"#.into()))
    );
    // Stop as a priority record reaches the connector.
    net.act(ac, |r| r.send_message(r#"{"type":"Stop"}"#, true));
    assert!(
        net.connector_events.iter().any(
            |e| matches!(e, MemberOutput::Priority { text, .. } if text == r#"{"type":"Stop"}"#)
        )
    );
}

#[test]
fn d3_84_with_the_connector_not_connected_the_channel_ends_offline() {
    let (mut net, ac) = enrolled();
    net.app_events.clear();
    net.act(ac, |r| r.open_channel(T0, [0x45; 32]));
    assert!(
        net.app_events
            .contains(&RoomEvent::ChannelEnded(ChannelEndWord::Offline)),
        "{:?}",
        net.app_events
    );
}

#[test]
fn d3_71_a_changed_channel_message_ends_the_channel_not_verified() {
    let (mut net, _) = enrolled();
    net.connector(2);
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        net.pin(),
        net.now,
    );
    let ac = net.app(room, out);
    net.tamper = Some(ac);
    net.app_events.clear();
    net.act(ac, |r| r.open_channel(T0, [0x46; 32]));
    assert!(!net.room(ac).channel_ready());
    assert!(
        net.app_events
            .contains(&RoomEvent::ChannelEnded(ChannelEndWord::NotVerified)),
        "{:?}",
        net.app_events
    );
}

#[test]
fn d3_71_a_record_signed_by_a_member_is_not_the_machine_record() {
    // A member (not an admin) cannot name another connector: the app ignores its record.
    let (mut net, ac) = enrolled();
    let forged = curvyo_crypto_core::seal(
        &curvyo_crypto_core::Sealing {
            kind: curvyo_crypto_core::EnvelopeKind::Asset,
            epoch: 0,
            key: &curvyo_crypto_core::EpochKey::from_bytes([4; 32]),
            document_id: RoomId(ROOM).document_id(),
            sender_peer: 0,
            signer: Some(&keys(2)),
        },
        [1; 24],
        &curvyo_sync_core::machine_record::MachineRecord {
            name: "Laser PC".into(),
            connector: keys(9).identity(),
            lan_spki_sha256: None,
            workspaces: Vec::new(),
        }
        .encode()
        .unwrap(),
    )
    .unwrap();
    let frame = RelayFrame::Record {
        seq: 9,
        kind: curvyo_sync_core::RecordKind::Asset,
        envelope: forged,
    };
    let out = net.room(ac).receive(&frame.encode(), T0);
    assert_eq!(out, Vec::new());
    assert_eq!(net.room(ac).connector(), Some(keys(2).identity()));
}

#[test]
fn d3_the_app_pings_every_20_s_once_admitted() {
    let (mut net, ac) = enrolled();
    let before = net.relay.room(&RoomId(ROOM)).is_some();
    assert!(before);
    let out = net.room(ac).tick(T0.plus(20_000));
    assert_eq!(out, vec![RoomEvent::Send(ClientFrame::Ping.encode())]);
    net.advance(1);
}

#[test]
fn d3_80_the_owner_moves_the_room_to_the_rotated_identity_and_a_member_cannot() {
    let (mut net, ac) = enrolled();
    let rotated = keys(3).identity();
    // A member of the room (here the connector's own identity as an app) may not move it.
    let (member, out) =
        MachineRoom::start(keys(2), RoomId(ROOM), URL, "Laser PC", net.pin(), net.now);
    let member_app = net.app(member, out);
    assert!(net.room(member_app).is_admitted());
    assert_eq!(net.room(member_app).role(), Some(Role::Member));
    assert_eq!(
        net.room(member_app).move_connector(rotated, None, [7; 24]),
        Vec::new()
    );
    net.parties.remove(&member_app);
    net.connector(2);
    net.app_events.clear();
    net.act(ac, |r| r.move_connector(rotated, Some([0x6a; 32]), [8; 24]));
    assert!(
        net.app_events
            .iter()
            .any(|e| matches!(e, RoomEvent::Record(r) if r.connector == rotated)),
        "{:?}",
        net.app_events
    );
    // The old identity left the room, the rotated one is a participant, and a fresh device of the
    // group reads the record that names it.
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        net.pin(),
        net.now,
    );
    let fresh = net.app(room, out);
    let record = net.room(fresh).record().cloned().expect("the moved record");
    assert_eq!(record.connector, rotated);
    assert_eq!(record.lan_spki_sha256, Some([0x6a; 32]));
    assert_eq!(record.name, "Laser PC");
    assert!(net.room(fresh).connector_in_room());
    let kc = net.connector(3);
    assert!(
        matches!(net.parties.get(&kc), Some(Party::Connector(_))),
        "the rotated identity dials"
    );
    net.act(fresh, |r| r.open_channel(T0, [0x47; 32]));
    assert!(
        net.room(fresh).channel_ready(),
        "the channel opens to the rotated identity"
    );
    // A second move to the same identity writes nothing.
    assert_eq!(
        net.room(ac).move_connector(rotated, None, [9; 24]),
        Vec::new()
    );
}
