//! The channel layer inside Noise (yccg-cloud adrs.md §d.2.3; criteria 71, 72 and 88 for the
//! layer, the pure part of 94): handshake and readiness, reassembly, credit, priority records
//! without credit, the 10 s handshake, the receive queue's bounds and the pace of 50 frames per
//! second with bursts of 200; a hostile peer or relay (replay, reorder, drop, cut, flood, bad
//! records) ends the channel, nothing is delivered twice, nothing panics.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::assert_is_empty
)]

use curvyo_crypto_core::noise::{Initiator, Prologue, Transport};
use curvyo_crypto_core::{DocumentId, IdentityKeys};
use curvyo_sync_core::channel::{
    CHANNEL_FRAME_BURST, CHANNEL_FRAME_MAX, CHANNEL_HANDSHAKE_MS, CHANNEL_QUEUE_RECORDS,
    CHANNEL_RECORD_BODY_MAX, CHANNEL_WINDOW, ChannelEnd, ChannelError, ChannelEvent,
    ChannelFailure,
};
use curvyo_sync_core::{ChannelReason, Millis};

fn keys(n: u8) -> IdentityKeys {
    IdentityKeys::from_entropy(&[n; 64])
}

fn prologue() -> Prologue {
    Prologue::new(&DocumentId([0x6d; 16]), "wss://cloud.example.org")
}

fn sends(events: &[ChannelEvent]) -> Vec<Vec<u8>> {
    events
        .iter()
        .filter_map(|e| match e {
            ChannelEvent::Send(m) => Some(m.clone()),
            _ => None,
        })
        .collect()
}

fn frames(events: &[ChannelEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            ChannelEvent::Frame(f) => Some(f.clone()),
            _ => None,
        })
        .collect()
}

fn ended(events: &[ChannelEvent]) -> Option<ChannelFailure> {
    events.iter().find_map(|e| match e {
        ChannelEvent::Ended(f) => Some(*f),
        _ => None,
    })
}

/// An app and a connector with a finished handshake (both ready) at time 0.
fn open() -> (ChannelEnd, ChannelEnd) {
    let (mut app, first) = ChannelEnd::initiate(
        &keys(1),
        &keys(2).identity(),
        &prologue(),
        [3; 32],
        Millis(0),
    )
    .unwrap();
    let (mut connector, second) = ChannelEnd::accept(
        &keys(2),
        &keys(1).identity(),
        &prologue(),
        [4; 32],
        &first,
        Millis(0),
    )
    .unwrap();
    assert!(!connector.is_ready());
    let events = app.receive(&second, Millis(1));
    assert!(events.contains(&ChannelEvent::Ready));
    for message in sends(&events) {
        let events = connector.receive(&message, Millis(1));
        assert!(events.contains(&ChannelEvent::Ready));
    }
    assert!(app.is_ready() && connector.is_ready());
    (app, connector)
}

/// Carries every message both ways until nothing moves; returns the frames each end received.
fn pump(
    a: &mut ChannelEnd,
    b: &mut ChannelEnd,
    mut to_b: Vec<Vec<u8>>,
    now: Millis,
) -> (Vec<String>, Vec<String>) {
    let mut to_a: Vec<Vec<u8>> = Vec::new();
    let (mut at_a, mut at_b) = (Vec::new(), Vec::new());
    while !to_a.is_empty() || !to_b.is_empty() {
        for message in std::mem::take(&mut to_b) {
            let events = b.receive(&message, now);
            assert_eq!(ended(&events), None);
            at_b.extend(frames(&events));
            to_a.extend(sends(&events));
        }
        for message in std::mem::take(&mut to_a) {
            let events = a.receive(&message, now);
            assert_eq!(ended(&events), None);
            at_a.extend(frames(&events));
            to_b.extend(sends(&events));
        }
    }
    (at_a, at_b)
}

/// A dishonest initiator that seals raw records with no regard for credit, and the connector
/// end it opened (ready).
fn raw_open() -> (Transport, ChannelEnd) {
    let (initiator, first) =
        Initiator::start(&keys(1), &keys(2).identity(), &prologue(), [3; 32]).unwrap();
    let (mut connector, second) = ChannelEnd::accept(
        &keys(2),
        &keys(1).identity(),
        &prologue(),
        [4; 32],
        &first,
        Millis(0),
    )
    .unwrap();
    let mut transport = initiator.finish(&second).unwrap();
    let credit = transport.seal(&[0x03, 0, 0]).unwrap();
    assert!(
        connector
            .receive(&credit, Millis(0))
            .contains(&ChannelEvent::Ready)
    );
    (transport, connector)
}

fn record(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend_from_slice(body);
    out
}

#[test]
fn the_constants_are_the_ones_of_the_security_document() {
    assert_eq!(CHANNEL_WINDOW, 4);
    assert_eq!(CHANNEL_HANDSHAKE_MS, 10_000);
    assert_eq!(CHANNEL_FRAME_MAX, 1_048_576);
    assert_eq!(CHANNEL_RECORD_BODY_MAX, 65_518);
    assert_eq!(CHANNEL_QUEUE_RECORDS, 1_024);
    assert_eq!(CHANNEL_FRAME_BURST, 200);
    assert_eq!(ChannelFailure::Unverified.reason(), ChannelReason::Protocol);
    assert_eq!(ChannelFailure::Rate.reason(), ChannelReason::Rate);
    assert_eq!(ChannelFailure::TooLarge.reason(), ChannelReason::TooLarge);
}

#[test]
fn frames_go_both_ways_in_order() {
    let (mut app, mut connector) = open();
    let mut out = app.send("{\"type\":\"Status\"}").unwrap();
    out.extend(app.send("{\"type\":\"List\"}").unwrap());
    let (_, at_connector) = pump(&mut app, &mut connector, out, Millis(2));
    assert_eq!(
        at_connector,
        ["{\"type\":\"Status\"}", "{\"type\":\"List\"}"]
    );
    let out = connector.send("{\"type\":\"Idle\"}").unwrap();
    let (_, at_app) = pump(&mut connector, &mut app, out, Millis(3));
    assert_eq!(at_app, ["{\"type\":\"Idle\"}"]);
}

#[test]
fn a_large_frame_is_reassembled_and_credit_bounds_the_records_in_flight() {
    let (mut app, mut connector) = open();
    // 5 records: 4 go out at once, the fifth waits for the connector's credit.
    let big = "x".repeat(CHANNEL_RECORD_BODY_MAX * 4 + 10);
    let out = app.send(&big).unwrap();
    assert_eq!(out.len(), usize::from(CHANNEL_WINDOW));
    // A second frame waits for credit too.
    assert!(app.send("{}").unwrap().is_empty());
    let (_, at_connector) = pump(&mut app, &mut connector, out, Millis(2));
    assert_eq!(at_connector, [big, "{}".to_owned()]);
}

#[test]
fn the_largest_frame_passes_and_one_byte_more_is_refused() {
    let (mut app, mut connector) = open();
    let largest = "y".repeat(CHANNEL_FRAME_MAX);
    let out = app.send(&largest).unwrap();
    let (_, at_connector) = pump(&mut app, &mut connector, out, Millis(2));
    assert_eq!(at_connector.len(), 1);
    assert_eq!(at_connector[0].len(), CHANNEL_FRAME_MAX);
    assert_eq!(
        app.send(&"y".repeat(CHANNEL_FRAME_MAX + 1)),
        Err(ChannelError::TooLarge)
    );
}

#[test]
fn a_priority_frame_needs_no_credit_and_passes_every_queued_frame() {
    let (mut app, _connector) = open();
    // The app's credit is used up by a large frame ...
    let _waiting = app.send(&"z".repeat(CHANNEL_RECORD_BODY_MAX * 6)).unwrap();
    assert!(app.send("{\"type\":\"Status\"}").unwrap().is_empty());
    // ... and Stop still goes out at once.
    assert_eq!(app.send_priority("{\"type\":\"Stop\"}").unwrap().len(), 1);

    // At a receiver whose queue holds a flood, the priority frame comes out first.
    let (mut flood, mut connector) = raw_open();
    for i in 0..(CHANNEL_FRAME_BURST + 300) {
        let message = flood
            .seal(&record(0x02, format!("{{\"n\":{i}}}").as_bytes()))
            .unwrap();
        let events = connector.receive(&message, Millis(0));
        assert_eq!(ended(&events), None);
    }
    let stop = flood.seal(&record(0x04, b"{\"type\":\"Stop\"}")).unwrap();
    let events = connector.receive(&stop, Millis(0));
    assert_eq!(
        events,
        [ChannelEvent::Priority("{\"type\":\"Stop\"}".to_owned())]
    );
}

#[test]
fn a_flood_of_1000_frames_is_read_at_200_then_50_a_second() {
    let (mut flood, mut connector) = raw_open();
    let mut handed = 0;
    for i in 0..1000 {
        let message = flood
            .seal(&record(0x02, format!("{{\"n\":{i}}}").as_bytes()))
            .unwrap();
        let events = connector.receive(&message, Millis(0));
        assert_eq!(ended(&events), None);
        handed += frames(&events).len();
    }
    assert_eq!(handed, 200);
    assert_eq!(connector.wake_at(), Some(Millis(20)));
    let events = connector.tick(Millis(1000));
    let seen = frames(&events);
    assert_eq!(seen.len(), 50);
    assert_eq!(seen[0], "{\"n\":200}");
    // One credit record grants what was handed on.
    assert_eq!(sends(&events).len(), 1);
    let mut total = handed + seen.len();
    let mut now = 1000;
    while total < 1000 {
        now += 1000;
        total += frames(&connector.tick(Millis(now))).len();
    }
    assert_eq!(total, 1000);
    assert_eq!(now, 16_000);
    assert_eq!(connector.wake_at(), None);
}

#[test]
fn a_flood_past_the_queue_ends_the_channel_rate() {
    let (mut flood, mut connector) = raw_open();
    let mut failure = None;
    let mut sent = 0;
    while failure.is_none() && sent < 2000 {
        let message = flood.seal(&record(0x02, b"{}")).unwrap();
        failure = ended(&connector.receive(&message, Millis(0)));
        sent += 1;
    }
    assert_eq!(failure, Some(ChannelFailure::Rate));
    assert_eq!(sent, 200 + CHANNEL_QUEUE_RECORDS + 1);
    assert!(connector.is_ended());
    let message = flood.seal(&record(0x02, b"{}")).unwrap();
    assert!(connector.receive(&message, Millis(0)).is_empty());
}

#[test]
fn reassembly_past_1_mib_ends_the_channel_too_large() {
    let (mut flood, mut connector) = raw_open();
    let part = record(0x01, &vec![b'a'; CHANNEL_RECORD_BODY_MAX]);
    let mut failure = None;
    for _ in 0..20 {
        let message = flood.seal(&part).unwrap();
        failure = ended(&connector.receive(&message, Millis(0)));
        if failure.is_some() {
            break;
        }
    }
    assert_eq!(failure, Some(ChannelFailure::TooLarge));
}

#[test]
fn bad_records_end_the_channel_protocol() {
    for bad in [
        vec![],
        vec![0x00],
        vec![0x05, b'{'],
        vec![0x03, 1],
        vec![0x04],
        record(0x02, &[0xff, 0xfe]),
        record(0x04, &[0xc3]),
    ] {
        let (mut flood, mut connector) = raw_open();
        let message = flood.seal(&bad).unwrap();
        let events = connector.receive(&message, Millis(0));
        assert_eq!(ended(&events), Some(ChannelFailure::Protocol), "{bad:?}");
        assert!(frames(&events).is_empty());
    }
}

#[test]
fn replay_reorder_drop_and_cut_end_the_channel_and_nothing_comes_twice() {
    // Replay.
    let (mut app, mut connector) = open();
    let m = app.send("{\"type\":\"Start\"}").unwrap().remove(0);
    assert_eq!(frames(&connector.receive(&m, Millis(2))).len(), 1);
    let events = connector.receive(&m, Millis(2));
    assert_eq!(ended(&events), Some(ChannelFailure::Unverified));
    assert!(frames(&events).is_empty());
    // Reorder.
    let (mut app, mut connector) = open();
    let m1 = app.send("{\"n\":1}").unwrap().remove(0);
    let m2 = app.send("{\"n\":2}").unwrap().remove(0);
    let events = connector.receive(&m2, Millis(2));
    assert_eq!(ended(&events), Some(ChannelFailure::Unverified));
    assert!(connector.receive(&m1, Millis(2)).is_empty());
    // Drop.
    let (mut app, mut connector) = open();
    let _dropped = app.send("{\"n\":1}").unwrap();
    let m2 = app.send("{\"n\":2}").unwrap().remove(0);
    assert_eq!(
        ended(&connector.receive(&m2, Millis(2))),
        Some(ChannelFailure::Unverified)
    );
    // Cut by one byte, and every length below the tag.
    for keep in [0, 1, 15, 16] {
        let (mut app, mut connector) = open();
        let m = app.send("{\"n\":1}").unwrap().remove(0);
        let cut = if keep == 16 {
            &m[..m.len() - 1]
        } else {
            &m[..keep]
        };
        assert_eq!(
            ended(&connector.receive(cut, Millis(2))),
            Some(ChannelFailure::Unverified)
        );
    }
}

#[test]
fn a_message_of_another_channel_does_not_open() {
    let (mut app, _) = open();
    let message = app.send("{}").unwrap().remove(0);
    // A connector end of a channel opened with other entropy.
    let (_, first) = ChannelEnd::initiate(
        &keys(1),
        &keys(2).identity(),
        &prologue(),
        [9; 32],
        Millis(0),
    )
    .unwrap();
    let (mut connector, _) = ChannelEnd::accept(
        &keys(2),
        &keys(1).identity(),
        &prologue(),
        [8; 32],
        &first,
        Millis(0),
    )
    .unwrap();
    let events = connector.receive(&message, Millis(1));
    assert_eq!(ended(&events), Some(ChannelFailure::Unverified));
    assert!(!events.contains(&ChannelEvent::Ready));
}

#[test]
fn a_handshake_that_does_not_finish_in_10_s_ends() {
    // A replayed first message: the connector answers and is never ready.
    let (_, first) = ChannelEnd::initiate(
        &keys(1),
        &keys(2).identity(),
        &prologue(),
        [3; 32],
        Millis(0),
    )
    .unwrap();
    let (mut connector, _) = ChannelEnd::accept(
        &keys(2),
        &keys(1).identity(),
        &prologue(),
        [4; 32],
        &first,
        Millis(5_000),
    )
    .unwrap();
    assert_eq!(connector.wake_at(), Some(Millis(15_000)));
    assert!(connector.tick(Millis(14_999)).is_empty());
    assert_eq!(
        connector.tick(Millis(15_000)),
        [ChannelEvent::Ended(ChannelFailure::HandshakeTimeout)]
    );
    // An app whose answer never comes.
    let (mut app, _) = ChannelEnd::initiate(
        &keys(1),
        &keys(2).identity(),
        &prologue(),
        [3; 32],
        Millis(0),
    )
    .unwrap();
    assert_eq!(
        ended(&app.tick(Millis(CHANNEL_HANDSHAKE_MS))),
        Some(ChannelFailure::HandshakeTimeout)
    );
    assert_eq!(app.send("{}"), Err(ChannelError::Ended));
}

#[test]
fn a_swapped_key_or_an_altered_answer_never_becomes_ready() {
    let (_, first) = ChannelEnd::initiate(
        &keys(1),
        &keys(9).identity(),
        &prologue(),
        [3; 32],
        Millis(0),
    )
    .unwrap();
    assert_eq!(
        ChannelEnd::accept(
            &keys(2),
            &keys(1).identity(),
            &prologue(),
            [4; 32],
            &first,
            Millis(0)
        )
        .err(),
        Some(ChannelFailure::Unverified)
    );
    let (mut app, first) = ChannelEnd::initiate(
        &keys(1),
        &keys(2).identity(),
        &prologue(),
        [3; 32],
        Millis(0),
    )
    .unwrap();
    let (_, mut second) = ChannelEnd::accept(
        &keys(2),
        &keys(1).identity(),
        &prologue(),
        [4; 32],
        &first,
        Millis(0),
    )
    .unwrap();
    second[0] ^= 1;
    assert_eq!(
        app.receive(&second, Millis(1)),
        [ChannelEvent::Ended(ChannelFailure::Unverified)]
    );
}

#[test]
fn a_stop_sent_before_the_answer_goes_out_first_after_it() {
    let (mut app, first) = ChannelEnd::initiate(
        &keys(1),
        &keys(2).identity(),
        &prologue(),
        [3; 32],
        Millis(0),
    )
    .unwrap();
    assert!(app.send("{\"type\":\"Status\"}").unwrap().is_empty());
    assert!(app.send_priority("{\"type\":\"Stop\"}").unwrap().is_empty());
    let (mut connector, second) = ChannelEnd::accept(
        &keys(2),
        &keys(1).identity(),
        &prologue(),
        [4; 32],
        &first,
        Millis(0),
    )
    .unwrap();
    let out = sends(&app.receive(&second, Millis(1)));
    assert_eq!(out.len(), 3);
    let mut seen = Vec::new();
    for message in out {
        seen.extend(connector.receive(&message, Millis(1)));
    }
    assert_eq!(
        seen.into_iter()
            .filter(|e| !matches!(e, ChannelEvent::Send(_)))
            .collect::<Vec<_>>(),
        [
            ChannelEvent::Ready,
            ChannelEvent::Priority("{\"type\":\"Stop\"}".to_owned()),
            ChannelEvent::Frame("{\"type\":\"Status\"}".to_owned()),
        ]
    );
}

#[test]
fn an_oversized_priority_frame_is_refused() {
    let (mut app, _) = open();
    assert_eq!(
        app.send_priority(&"p".repeat(CHANNEL_RECORD_BODY_MAX + 1)),
        Err(ChannelError::TooLarge)
    );
    assert_eq!(app.send_priority(""), Err(ChannelError::TooLarge));
    assert_eq!(
        app.send_priority(&"p".repeat(CHANNEL_RECORD_BODY_MAX))
            .unwrap()
            .len(),
        1
    );
}
