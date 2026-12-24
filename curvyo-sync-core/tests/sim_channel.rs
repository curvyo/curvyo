//! An app and a connector talk through the real relay state machine over Noise `KK` and the
//! channel layer (yccg-cloud criteria 71, 72 and the pure part of 94): what an honest relay
//! carries arrives once and in order; a hostile relay that swaps the opener's identity, replays,
//! reorders, drops, cuts or forges a channel message gets the channel ended, nothing delivered
//! twice and no panic. The relay sees only ciphertext.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap};
use curvyo_crypto_core::noise::Prologue;
use curvyo_crypto_core::{EpochKey, Identity, IdentityKeys, wrap_epoch_key};
use curvyo_sync_core::channel::{ChannelEnd, ChannelEvent, ChannelFailure};
use curvyo_sync_core::{
    ClientFrame, ConnectionId, MemoryStore, Millis, PROTOCOL_MACHINE, Relay, RelayFrame,
    RelayOutput,
};
use support::{ROOM, device};

const NOW: Millis = Millis(1_800_000_000_000);
const RELAY_URL: &str = "wss://cloud.example.org";
const APP_NUMBER: u32 = 77;

fn genesis() -> Entry {
    let key = EpochKey::from_bytes([0x41; 32]);
    let admins = vec![device(1).identity(), device(2).identity()];
    let epoch0_wraps = admins
        .iter()
        .map(|me| RecipientWrap {
            member: me.member,
            wrap: wrap_epoch_key(&key, 0, ROOM.document_id(), me, [7; 32]).unwrap(),
        })
        .collect();
    Entry::sign(
        Vec::new(),
        &device(1),
        Payload::Genesis {
            document_id: ROOM.document_id(),
            admins,
            epoch0_wraps,
        },
    )
    .unwrap()
}

fn prologue() -> Prologue {
    Prologue::new(&ROOM.document_id(), RELAY_URL)
}

/// The machine room's keyring as the connector replays it: member id to identity. A relay
/// frame never supplies a key; `ChannelIncoming.from` only selects one of these.
fn keyring_identity(member: &curvyo_crypto_core::MemberId) -> Option<Identity> {
    [device(1).identity(), device(2).identity()]
        .into_iter()
        .find(|identity| identity.member == *member)
}

struct Sim {
    relay: Relay,
    store: MemoryStore,
    app: ConnectionId,
    connector: ConnectionId,
    app_end: ChannelEnd,
    connector_end: Option<ChannelEnd>,
    connector_number: u32,
    /// Frames the app and the connector received, in order.
    at_app: Vec<ChannelEvent>,
    at_connector: Vec<ChannelEvent>,
    entropy: u8,
}

fn data_to(out: &[RelayOutput], to: ConnectionId) -> Vec<RelayFrame> {
    out.iter()
        .filter_map(|o| match o {
            RelayOutput::Send { connection, frame } if *connection == to => Some(frame.clone()),
            _ => None,
        })
        .collect()
}

impl Sim {
    fn enter(relay: &mut Relay, store: &mut MemoryStore, who: &IdentityKeys) -> ConnectionId {
        let conn = relay.connect();
        let hello = ClientFrame::Hello {
            protocol: PROTOCOL_MACHINE,
            room: ROOM,
            since_seq: 0,
            identity: who.identity().member,
        };
        let out = store.settle(relay.receive(conn, &hello.encode(), NOW, [9; 32]));
        let Some(RelayFrame::Challenge { nonce }) = data_to(&out, conn).first().cloned() else {
            panic!("a challenge");
        };
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&ROOM.0);
        message.extend_from_slice(&nonce);
        let proof = ClientFrame::Proof {
            signature: who.sign(&message),
        };
        store.settle(relay.receive(conn, &proof.encode(), NOW, [9; 32]));
        conn
    }

    /// The room founded, the connector serving, the app's `ChannelOpen` delivered to the
    /// relay; the `ChannelIncoming` is handed to `incoming` (the honest relay passes it on).
    fn new(incoming: impl FnOnce(RelayFrame) -> RelayFrame) -> Self {
        let mut relay = Relay::new();
        let mut store = MemoryStore::new();
        let founder = Self::enter(&mut relay, &mut store, &device(1));
        let entry = genesis().encode().unwrap();
        store.settle(relay.receive(
            founder,
            &ClientFrame::Keyring { entry }.encode(),
            NOW,
            [9; 32],
        ));
        relay.disconnect(founder);
        let connector = Self::enter(&mut relay, &mut store, &device(2));
        store.settle(relay.receive(connector, &ClientFrame::Serving.encode(), NOW, [9; 32]));
        let app = Self::enter(&mut relay, &mut store, &device(1));
        let (app_end, first) = ChannelEnd::initiate(
            &device(1),
            &device(2).identity(),
            &prologue(),
            [0x31; 32],
            NOW,
        )
        .unwrap();
        let mut sim = Self {
            relay,
            store,
            app,
            connector,
            app_end,
            connector_end: None,
            connector_number: 0,
            at_app: Vec::new(),
            at_connector: Vec::new(),
            entropy: 0x40,
        };
        let open = ClientFrame::ChannelOpen {
            channel: APP_NUMBER,
            target: device(2).identity().member,
            handshake: first,
        };
        let out = sim.through(app, &open);
        let frames = data_to(&out, connector);
        let [frame] = &frames[..] else {
            panic!("one ChannelIncoming: {out:?}");
        };
        sim.connector_receives(incoming(frame.clone()));
        sim
    }

    fn through(&mut self, from: ConnectionId, frame: &ClientFrame) -> Vec<RelayOutput> {
        let out = self.relay.receive(from, &frame.encode(), NOW, [9; 32]);
        assert!(
            !out.iter().any(|o| matches!(o, RelayOutput::Store(_))),
            "a channel stores nothing"
        );
        self.store.settle(out)
    }

    /// The connector handles one relay frame as its link would (stage d2b).
    fn connector_receives(&mut self, frame: RelayFrame) {
        match frame {
            RelayFrame::ChannelIncoming {
                channel,
                from,
                handshake,
            } => {
                let Some(peer) = keyring_identity(&from) else {
                    return;
                };
                self.entropy += 1;
                match ChannelEnd::accept(
                    &device(2),
                    &peer,
                    &prologue(),
                    [self.entropy; 32],
                    &handshake,
                    NOW,
                ) {
                    Ok((end, second)) => {
                        self.connector_end = Some(end);
                        self.connector_number = channel;
                        self.connector_sends(vec![second]);
                    }
                    Err(failure) => self.at_connector.push(ChannelEvent::Ended(failure)),
                }
            }
            RelayFrame::ChannelData { bytes, .. } => {
                let Some(end) = self.connector_end.as_mut() else {
                    return;
                };
                let events = end.receive(&bytes, NOW);
                self.connector_handles(events);
            }
            _ => {}
        }
    }

    fn connector_handles(&mut self, events: Vec<ChannelEvent>) {
        let mut out = Vec::new();
        for event in events {
            match event {
                ChannelEvent::Send(message) => out.push(message),
                other => self.at_connector.push(other),
            }
        }
        self.connector_sends(out);
    }

    fn connector_sends(&mut self, messages: Vec<Vec<u8>>) {
        for bytes in messages {
            let frame = ClientFrame::ChannelMsg {
                channel: self.connector_number,
                bytes,
            };
            let out = self.through(self.connector, &frame);
            for frame in data_to(&out, self.app) {
                if let RelayFrame::ChannelData { channel, bytes } = frame {
                    assert_eq!(channel, APP_NUMBER);
                    let events = self.app_end.receive(&bytes, NOW);
                    self.app_handles(events);
                }
            }
        }
    }

    fn app_handles(&mut self, events: Vec<ChannelEvent>) {
        let mut out = Vec::new();
        for event in events {
            match event {
                ChannelEvent::Send(message) => out.push(message),
                other => self.at_app.push(other),
            }
        }
        for bytes in out {
            let frame = ClientFrame::ChannelMsg {
                channel: APP_NUMBER,
                bytes,
            };
            let out = self.through(self.app, &frame);
            for frame in data_to(&out, self.connector) {
                self.connector_receives(frame);
            }
        }
    }

    /// The app sends a frame; each relay output to the connector passes `hostile` first.
    fn app_sends(&mut self, json: &str) -> Vec<RelayFrame> {
        let messages = self.app_end.send(json).unwrap();
        let mut carried = Vec::new();
        for bytes in messages {
            let frame = ClientFrame::ChannelMsg {
                channel: APP_NUMBER,
                bytes,
            };
            let out = self.through(self.app, &frame);
            carried.extend(data_to(&out, self.connector));
        }
        carried
    }

    fn frames_at_connector(&self) -> Vec<String> {
        self.at_connector
            .iter()
            .filter_map(|e| match e {
                ChannelEvent::Frame(f) => Some(f.clone()),
                _ => None,
            })
            .collect()
    }

    fn connector_failure(&self) -> Option<ChannelFailure> {
        self.at_connector.iter().find_map(|e| match e {
            ChannelEvent::Ended(f) => Some(*f),
            _ => None,
        })
    }
}

#[test]
fn an_honest_relay_carries_the_channel_once_and_in_order() {
    let mut sim = Sim::new(|f| f);
    assert!(sim.app_end.is_ready());
    assert!(sim.at_connector.contains(&ChannelEvent::Ready));
    for n in 0..5 {
        for frame in sim.app_sends(&format!("{{\"n\":{n}}}")) {
            sim.connector_receives(frame);
        }
    }
    assert_eq!(
        sim.frames_at_connector(),
        (0..5).map(|n| format!("{{\"n\":{n}}}")).collect::<Vec<_>>()
    );
    assert_eq!(sim.connector_failure(), None);
}

#[test]
fn a_relay_that_names_another_opener_gets_no_channel() {
    // `from` swapped to the connector's own id: the connector checks message 1 against that
    // identity's key from its keyring and fails.
    let sim = Sim::new(|frame| match frame {
        RelayFrame::ChannelIncoming {
            channel, handshake, ..
        } => RelayFrame::ChannelIncoming {
            channel,
            from: device(2).identity().member,
            handshake,
        },
        other => other,
    });
    assert_eq!(sim.connector_failure(), Some(ChannelFailure::Unverified));
    assert!(sim.connector_end.is_none());
    assert!(!sim.app_end.is_ready());
    // A member the keyring does not know: nothing to verify against, no channel either.
    let sim = Sim::new(|frame| match frame {
        RelayFrame::ChannelIncoming {
            channel, handshake, ..
        } => RelayFrame::ChannelIncoming {
            channel,
            from: device(5).identity().member,
            handshake,
        },
        other => other,
    });
    assert!(sim.connector_end.is_none());
}

#[test]
fn a_relay_that_replays_reorders_drops_cuts_or_forges_ends_the_channel() {
    type Hostile = fn(Vec<RelayFrame>) -> Vec<RelayFrame>;
    let cases: [(&str, Hostile); 5] = [
        ("replay", |mut f| {
            let first = f[0].clone();
            f.push(first);
            f
        }),
        ("reorder", |mut f| {
            f.swap(0, 1);
            f
        }),
        ("drop", |mut f| {
            f.remove(0);
            f
        }),
        ("cut", |mut f| {
            if let RelayFrame::ChannelData { bytes, .. } = &mut f[0] {
                bytes.pop();
            }
            f
        }),
        ("forge", |mut f| {
            if let RelayFrame::ChannelData { bytes, .. } = &mut f[0] {
                bytes[0] ^= 0x01;
            }
            f
        }),
    ];
    for (name, hostile) in cases {
        let mut sim = Sim::new(|f| f);
        let mut carried = sim.app_sends("{\"type\":\"Start\",\"job\":\"a\"}");
        carried.extend(sim.app_sends("{\"type\":\"Status\"}"));
        let before = sim.frames_at_connector().len();
        for frame in hostile(carried) {
            sim.connector_receives(frame);
        }
        let seen = sim.frames_at_connector();
        assert_eq!(
            sim.connector_failure(),
            Some(ChannelFailure::Unverified),
            "{name}"
        );
        // Nothing twice and nothing out of order: what arrived is a prefix of what was sent,
        // cut where the attack began.
        let sent = [
            "{\"type\":\"Start\",\"job\":\"a\"}",
            "{\"type\":\"Status\"}",
        ];
        let arrived = &seen[before..];
        assert!(arrived.len() <= sent.len(), "{name}: {seen:?}");
        assert_eq!(arrived, &sent[..arrived.len()], "{name}");
        // After the end nothing more comes out of the channel.
        let late = sim.app_sends("{\"type\":\"Status\"}");
        let count = sim.frames_at_connector().len();
        for frame in late {
            sim.connector_receives(frame);
        }
        assert_eq!(sim.frames_at_connector().len(), count, "{name}");
    }
}

#[test]
fn a_whole_channel_replayed_on_a_new_channel_never_becomes_ready() {
    // The relay captures the app's ChannelOpen and replays it later as a new channel: the
    // connector answers with fresh entropy, the replayed transport messages do not open.
    let mut sim = Sim::new(|f| f);
    let captured = sim.app_sends("{\"type\":\"Start\",\"job\":\"b\"}");
    for frame in captured.clone() {
        sim.connector_receives(frame);
    }
    assert_eq!(sim.frames_at_connector().len(), 1);
    let (_, first) = ChannelEnd::initiate(
        &device(1),
        &device(2).identity(),
        &prologue(),
        [0x31; 32],
        NOW,
    )
    .unwrap();
    let mut replayed = sim.at_connector.len();
    let (mut end, _) = ChannelEnd::accept(
        &device(2),
        &device(1).identity(),
        &prologue(),
        [0x99; 32],
        &first,
        NOW,
    )
    .unwrap();
    for frame in captured {
        if let RelayFrame::ChannelData { bytes, .. } = frame {
            let events = end.receive(&bytes, NOW);
            assert!(!events.contains(&ChannelEvent::Ready));
            assert!(!events.iter().any(|e| matches!(e, ChannelEvent::Frame(_))));
            replayed += events.len();
        }
    }
    assert!(end.is_ended());
    assert!(replayed > sim.at_connector.len());
}
