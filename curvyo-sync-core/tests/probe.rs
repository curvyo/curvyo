//! The room probe of "Change address..." against the real relay (ADR 7xv5 decision 4): a server
//! that holds the room says `SameCloud`; a server that does not, `NotHeld`, and the probe never
//! creates a room there. Relay protocol 3, no server change.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_crypto_core::keyring::{Entry, encode_log};
use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{
    ClientFrame, Millis, ProbeVerdict, Relay, RelayFrame, RelayOutput, RoomProbe,
};
use support::sim::{Net, shared};
use support::{OTHER_ROOM, ROOM, device};

/// What one probe run saw on the wire.
struct Run {
    verdict: Option<ProbeVerdict>,
    /// The kinds of the frames the probe sent.
    sent: Vec<&'static str>,
    /// Every frame the relay sent to the probe.
    received: Vec<RelayFrame>,
}

/// Runs `probe` against `relay` as one connection, with the relay's clock fixed.
fn run(relay: &mut Relay, probe: &mut RoomProbe) -> Run {
    let connection = relay.connect();
    let now = Millis(2_000_000);
    let mut outbox = vec![probe.first_frame()];
    let mut run = Run {
        verdict: None,
        sent: Vec::new(),
        received: Vec::new(),
    };
    for _ in 0..8 {
        let mut next = Vec::new();
        for bytes in outbox.drain(..) {
            run.sent.push(match ClientFrame::decode(&bytes).unwrap() {
                ClientFrame::Hello { .. } => "hello",
                ClientFrame::Proof { .. } => "proof",
                ClientFrame::Ping => "ping",
                other => panic!("the probe sent {other:?}"),
            });
            for output in relay.receive(connection, &bytes, now, [3; 32]) {
                match output {
                    RelayOutput::Send {
                        connection: to,
                        frame,
                    } if to == connection => {
                        next.extend(probe.receive(&frame.encode()));
                        run.received.push(frame);
                    }
                    RelayOutput::Close { connection: to } if to == connection => probe.closed(),
                    _ => {}
                }
            }
        }
        outbox = next;
        if probe.verdict().is_some() || outbox.is_empty() {
            break;
        }
    }
    run.verdict = probe.verdict();
    run
}

fn keyring_log(net: &Net, room: curvyo_sync_core::RoomId) -> Vec<u8> {
    let entries: Vec<Entry> = net.store.rooms[&room]
        .keyring
        .iter()
        .map(|bytes| Entry::decode(bytes).unwrap())
        .collect();
    encode_log(&entries).unwrap()
}

fn doc_with_rect() -> Document {
    let doc = Document::new(100);
    let _ = doc.create_rect(RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    });
    doc
}

/// Relay A holds the room (with records), relay B holds another room, relay C is empty.
#[test]
fn only_the_server_that_holds_the_room_is_the_same_cloud_and_no_room_is_created() {
    let (mut net_a, clients) = shared(1, ROOM, doc_with_rect(), &[]);
    // Edits after the share are records in the room's log.
    for x in [10.0, 20.0] {
        net_a.edit(clients[0], |doc| {
            let _ = doc.create_rect(RectBounds {
                origin: Point::new(x, 0.0),
                width: Length::from_mm(5.0),
                height: Length::from_mm(5.0),
            });
        });
        net_a.run(200);
    }
    let log = keyring_log(&net_a, ROOM);
    let device_1 = device(net_a.clients[clients[0]].device);
    let (mut net_b, _) = shared(2, OTHER_ROOM, doc_with_rect(), &[]);
    let mut relay_c = Relay::new();

    let relay_a = &mut net_a.relay;
    let rooms_a = relay_a.room_ids();
    let mut probe = RoomProbe::new(ROOM, device_1.clone(), &log).unwrap();
    let on_a = run(relay_a, &mut probe);
    assert_eq!(on_a.verdict, Some(ProbeVerdict::SameCloud));
    assert_eq!(on_a.sent, ["hello", "proof", "ping"], "nothing else, ever");
    assert_eq!(relay_a.room_ids(), rooms_a);
    // The cursor past every record: a Welcome that says the room has records, and none comes.
    assert!(matches!(
        on_a.received.iter().find(|f| matches!(f, RelayFrame::Welcome { .. })),
        Some(RelayFrame::Welcome { head_seq, .. }) if *head_seq > 0
    ));
    assert!(
        !on_a
            .received
            .iter()
            .any(|f| matches!(f, RelayFrame::Record { .. })),
        "no snapshot and no record for a cursor past the head"
    );

    for (name, relay) in [("B", &mut net_b.relay), ("C", &mut relay_c)] {
        let rooms_before = relay.room_ids();
        let mut probe = RoomProbe::new(ROOM, device_1.clone(), &log).unwrap();
        let found = run(relay, &mut probe);
        assert_eq!(found.verdict, Some(ProbeVerdict::NotHeld), "relay {name}");
        assert_eq!(found.sent, ["hello", "proof", "ping"], "relay {name}");
        assert_eq!(
            relay.room_ids(),
            rooms_before,
            "relay {name}: no room created"
        );
        assert!(relay.room(&ROOM).is_none(), "relay {name}");
    }
}

/// A device the room removed hears `Removed`, and the probe changes nothing on the relay.
#[test]
fn a_removed_device_hears_removed() {
    let (mut net, clients) = shared(3, ROOM, doc_with_rect(), &[2]);
    let (a, b) = (clients[0], clients[1]);
    let removed = device(net.clients[b].device);
    net.clients[a]
        .session
        .as_mut()
        .unwrap()
        .remove(support::member(2))
        .unwrap();
    net.pump(a);
    net.run(500);
    let log = keyring_log(&net, ROOM);
    let rooms = net.relay.room_ids();
    let mut probe = RoomProbe::new(ROOM, removed, &log).unwrap();
    let found = run(&mut net.relay, &mut probe);
    assert_eq!(found.verdict, Some(ProbeVerdict::Removed));
    assert_eq!(net.relay.room_ids(), rooms);
}

/// A host that sends nothing and closes is not a Curvyo relay.
#[test]
fn a_close_before_the_challenge_is_not_a_curvyo_server() {
    let (net, clients) = shared(4, ROOM, doc_with_rect(), &[]);
    let log = keyring_log(&net, ROOM);
    let mut probe = RoomProbe::new(ROOM, device(net.clients[clients[0]].device), &log).unwrap();
    probe.closed();
    assert_eq!(probe.verdict(), Some(ProbeVerdict::NotCurvyo));
}
